# -*- coding: utf-8 -*-
"""저절로 다듬기 (autotune, 2026-12-03 사용자 "카파시·클로드 코드 세팅 4번 오토리서치 적용").

점수를 재는 방법을 정해 두면, AI 가 한 번에 작은 수 하나씩 고치고 → 재고 → 좋아졌으면 남기고 나빠지면 되돌리기를
정한 횟수·시간 안에서 저절로 되풀이한다. 끝나면 처음 → 가장 좋은 점수와 바뀐 곳을 카드로 알리고, '넣기'를 누르면 원본에 넣는다.

안전하게
- 원본은 돌리는 동안 건드리지 않는다. runs/<번호>/work 사본에서만 고치고 잰다. 넣을 때 원본이 그사이 바뀌었으면 넣지 않고 고칠 거리로 남긴다.
- 앱 원본(projects/hub-ios)은 담당 스레드만 고친다: 넣기 대신 작업실/drafts/ 에 바뀐 곳(diff)을 적는다.
- 고칠 파일은 작업실 안, 비밀 파일·운영 서버 폴더(config blocked_dirs) 밖. 한 번에 하나만 돈다.
- 램: 차례마다 mac-cleanup 의 pressure.json 을 보고, 빠듯하면(warn·critical) 기다렸다가 10분 넘게 풀리지 않으면 멈춘다.
  재는 명령은 nice 로 낮춰 돌리고 시간 제한을 둔다. plop 을 멈춰 두면(paused) 다듬기도 기다린다.
- 사용량: 횟수(기본 8, 많아야 30)와 시간(기본 45분, 많아야 180분)을 넘지 않는다. AI 가 한도에 닿으면 멈춘다.

주문서(spec)
  {"title": "웹 물방울 끊김 줄이기", "goal": "무엇을 좋게 할지 한두 줄",
   "root": "projects/hub/web" (작업실 기준 폴더), "files": ["index.html"] (고쳐도 되는 파일, root 기준),
   "copy": ["..."] (재는 데만 필요한 다른 파일·폴더, root 기준, 없으면 files 만),
   "measure": "{node} {tools}/water_web.mjs {dir} 6" ({dir}=사본 폴더, {tools}=plop tools/tune, {node}·{python}), 마지막 숫자가 점수,
   "better": "lower" | "higher", "unit": "ms", "metric": "장면 하나에 든 일",
   "check": "고친 뒤 꼭 통과해야 할 명령(없어도 됨)", "rounds": 8, "minutes": 45, "repeat": 3, "margin": 0.03}
들어오는 길: POST /tune {preset} | {spec}, 또는 일하는 AI 가 작업실/tune/inbox/*.json 에 주문서를 두면 1분 안에 집어 간다.

주소
  GET  /tune            지금·지난 다듬기와 미리 정해 둔 것(presets)
  GET  /tune/page       화면(점수 그래프, 차례마다 무엇을 해 봤고 남겼는지)
  GET  /tune/<번호>     한 다듬기 자세히
  POST /tune            {"preset": "water-web"} 또는 {"spec": {...}} → 시작(돌고 있으면 줄 세움)
  POST /tune/<번호>/stop · /apply
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import difflib, hashlib, json, os, re, shutil, statistics, subprocess, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
PRESETS_DIR = os.path.join(HERE, "tune_presets")
TOOLS = os.path.join(HERE, "tools", "tune")
KIND = "다듬기"
DEF = {"rounds": 8, "max_rounds": 30, "minutes": 45, "max_minutes": 180, "repeat": 3, "margin": 0.03,
       "measure_timeout": 300, "ai_timeout": 420, "ram_wait_min": 10, "max_file_kb": 8000, "max_copy_mb": 60}
SECRET = re.compile(r"(^|/)\.(env|ssh|git|aws|gnupg)(/|$)|secret|token|credential|password|\.key$|\.pem$|\.p12$|id_rsa", re.I)
_lock = threading.RLock()
_wake = threading.Event()
_stop = set()
_cards = {}      # 카드 msg id → 다듬기 번호
STORE = WORKER = None


# ------------------------------------------------------------ 자리·설정
def _work_dir():
    try:
        import worker as W
        return W.WORK_DIR
    except Exception:
        return os.path.expanduser("~/Work")


def lab():
    import config
    return os.path.join(_work_dir(), config.workshop())   # vault-1210 작업실 이름은 설정에서


def tune_dir():
    return os.path.join(lab(), "tune")


def conf():
    out = dict(DEF)
    try:
        import config
        out.update({k: v for k, v in (config.get().get("tune") or {}).items() if k in DEF})
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


def _blocked():
    try:
        import config
        return [str(x) for x in (config.get().get("blocked_dirs") or [])]
    except Exception:
        return []


def _inside(path, base):
    p, b = os.path.realpath(path), os.path.realpath(base)
    return p == b or p.startswith(b + os.sep)


def pressure():
    """mac-cleanup 이 1분마다 쓰는 램 상태. 3분 넘게 오래됐거나 없으면 None(믿지 않음)."""
    p = os.environ.get("HUB_TUNE_PRESSURE") or os.path.join(lab(), "projects", "mac-cleanup", "data", "pressure.json")
    try:
        with open(p, encoding="utf-8") as f:
            d = json.load(f)
        if time.time() - float(d.get("ts") or 0) > 180:
            return None
        return d
    except (OSError, ValueError, TypeError):
        return None


def presets():
    out = {}
    try:
        names = sorted(os.listdir(PRESETS_DIR))
    except OSError:
        return out
    for fn in names:
        if fn.endswith(".json"):
            try:
                with open(os.path.join(PRESETS_DIR, fn), encoding="utf-8") as f:
                    out[fn[:-5]] = json.load(f)
            except (OSError, ValueError):
                pass
    return out


# ------------------------------------------------------------ 주문서 확인
def clean_spec(s):
    """→ (주문서, None) 또는 (None, 까닭)."""
    if not isinstance(s, dict):
        return None, "주문서가 JSON 객체가 아니에요."
    c = conf()
    L = lab()
    root_rel = str(s.get("root") or "").strip().strip("/")
    root = os.path.realpath(os.path.join(L, root_rel)) if root_rel else ""
    if not root_rel or not _inside(root, L) or not os.path.isdir(root):
        return None, "root 는 작업실 안의 있는 폴더여야 해요."
    if SECRET.search(root_rel) or any(b and b in root_rel.split("/") for b in _blocked()):
        return None, "그 폴더는 다룰 수 없어요."
    files = []
    for f in (s.get("files") or [])[:12]:
        f = str(f).strip().lstrip("/")
        p = os.path.realpath(os.path.join(root, f))
        if not f or not _inside(p, root) or not os.path.isfile(p) or SECRET.search(f):
            return None, "고칠 파일이 없거나 다룰 수 없어요: %s" % f[:80]
        if os.path.getsize(p) > c["max_file_kb"] * 1024:
            return None, "고칠 파일이 너무 커요(%dKB 까지): %s" % (c["max_file_kb"], f[:80])
        files.append(os.path.relpath(p, root))
    if not files:
        return None, "고칠 파일(files)이 없어요."
    copy = []
    for f in (s.get("copy") or [])[:40]:
        f = str(f).strip().lstrip("/")
        p = os.path.realpath(os.path.join(root, f))
        if f and _inside(p, root) and os.path.exists(p) and not SECRET.search(f):
            copy.append(os.path.relpath(p, root))
    measure = str(s.get("measure") or "").strip()
    if not measure or len(measure) > 600:
        return None, "점수를 재는 명령(measure)이 없어요."
    better = "higher" if str(s.get("better") or "").lower() in ("higher", "high", "up", "max", "높을수록") else "lower"

    def num(k, lo, hi, dflt, cast=int):
        try:
            return max(lo, min(hi, cast(s.get(k) if s.get(k) is not None else dflt)))
        except (TypeError, ValueError):
            return dflt
    out = {"title": str(s.get("title") or "저절로 다듬기")[:60], "goal": str(s.get("goal") or "")[:600],
           "root": os.path.relpath(root, L), "files": files, "copy": copy, "measure": measure,
           "check": str(s.get("check") or "").strip()[:600], "better": better,
           "unit": str(s.get("unit") or "")[:10], "metric": str(s.get("metric") or "점수")[:40],
           "rounds": num("rounds", 1, c["max_rounds"], c["rounds"]), "minutes": num("minutes", 2, c["max_minutes"], c["minutes"]),
           "repeat": num("repeat", 1, 7, c["repeat"]), "margin": num("margin", 0.0, 0.5, c["margin"], float),
           "app": "projects/hub-ios" in os.path.relpath(root, L).replace(os.sep, "/")}
    return out, None


# ------------------------------------------------------------ 기록(파일 하나에 한 다듬기)
def _rdir(rid):
    return os.path.join(tune_dir(), "runs", "%04d" % int(rid))


def _load(rid):
    try:
        with open(os.path.join(_rdir(rid), "state.json"), encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _save(st):
    d = _rdir(st["id"])
    os.makedirs(d, exist_ok=True)
    safefile.write_json(os.path.join(d, "state.json"), st, indent=1)
    try:
        if STORE:
            STORE.changed()
    except Exception as _oops_e:
        oops.note(_oops_e)


def all_runs():
    d = os.path.join(tune_dir(), "runs")
    try:
        ids = sorted((int(x) for x in os.listdir(d) if x.isdigit()), reverse=True)
    except OSError:
        return []
    return [r for r in (_load(i) for i in ids[:40]) if r]


def _next_id():
    d = os.path.join(tune_dir(), "runs")
    os.makedirs(d, exist_ok=True)
    ids = [int(x) for x in os.listdir(d) if x.isdigit()]
    return (max(ids) + 1) if ids else 1


def public(st, full=False):
    keys = ("id", "title", "goal", "state", "why", "metric", "unit", "better", "base", "best", "rounds", "round", "kept",
            "started", "ended", "applied", "src", "app", "note")
    out = {k: st.get(k) for k in keys}
    if st.get("base") is not None and st.get("best") is not None and st["base"]:
        out["gain_pct"] = round((st["base"] - st["best"]) / abs(st["base"]) * 100 * (1 if st["better"] == "lower" else -1), 1)
    out["tries"] = st.get("tries", []) if full else [{"n": t["n"], "score": t.get("score"), "kept": t.get("kept")} for t in st.get("tries", [])]
    if full:
        out["spec"] = st.get("spec")
        out["diff"] = st.get("diff", "")
    return out


# ------------------------------------------------------------ 시작·줄 세우기
def _key(s):
    """같은 다듬기인지: 같은 폴더·같은 파일·같은 재는 명령이면 같다(12-10 plopfix-538 '시작을 눌러도 무한정 시작')."""
    s = s or {}
    return json.dumps([s.get("root"), sorted(s.get("files") or []), s.get("measure")], ensure_ascii=False)


def _live(key, runs=None):
    """그 다듬기가 지금 돌거나 차례를 기다리면 그 기록, 없으면 None."""
    for r in (all_runs() if runs is None else runs):
        if r.get("state") in ("running", "queued") and _key(r.get("spec")) == key:
            return r
    return None


def start(spec, src="screen"):
    s, why = clean_spec(spec)
    if not s:
        return {"ok": False, "say": why}
    with _lock:
        same = _live(_key(s))
        if same:     # 연달아 눌러도 하나만: 이미 있는 것을 돌려준다
            return {"ok": True, "id": same["id"], "dup": True,
                    "say": "'%s' 는 이미 %s이에요." % (s["title"], "다듬는 중" if same["state"] == "running" else "차례를 기다리는 중")}
        rid = _next_id()
        st = {"id": rid, "title": s["title"], "goal": s["goal"], "state": "queued", "why": "", "metric": s["metric"], "unit": s["unit"],
              "better": s["better"], "base": None, "best": None, "rounds": s["rounds"], "round": 0, "kept": 0, "tries": [],
              "started": None, "ended": None, "queued": time.time(), "applied": None, "src": src, "app": s["app"], "spec": s}
        _save(st)
    _wake.set()
    busy = any(r["state"] == "running" for r in all_runs() if r["id"] != rid)
    return {"ok": True, "id": rid, "say": ("앞 다듬기가 끝나면 시작해요." if busy else "다듬기를 시작해요.") +
            " 많아야 %d번, %d분." % (s["rounds"], s["minutes"])}


def stop(rid):
    st = _load(rid)
    if not st:
        return {"ok": False, "say": "그 다듬기는 없어요."}
    if st["state"] == "queued":
        st["state"], st["why"], st["ended"] = "stopped", "시작 전에 멈췄어요.", time.time()
        _save(st)
    elif st["state"] == "running":
        _stop.add(int(rid))
    return {"ok": True, "say": "멈출게요. 지금 차례까지 재고 가장 좋은 것을 남겨요."}


def _inbox():
    """일하는 AI 가 작업실/tune/inbox/ 에 둔 주문서를 집어 간다(plop 주소로 보내지 않아도 되게)."""
    d = os.path.join(tune_dir(), "inbox")
    try:
        names = sorted(os.listdir(d))
    except OSError:
        return
    for fn in names:
        if not fn.endswith(".json"):
            continue
        p = os.path.join(d, fn)
        done = os.path.join(tune_dir(), "inbox-done")
        os.makedirs(done, exist_ok=True)
        try:
            with open(p, encoding="utf-8") as f:
                spec = json.load(f)
            out = start(spec, src="inbox")
        except (OSError, ValueError) as e:
            out = {"ok": False, "say": "주문서를 읽지 못했어요 (%s)" % type(e).__name__}
        try:
            shutil.move(p, os.path.join(done, "%s-%s" % (time.strftime("%Y%m%d-%H%M%S"), fn)))
        except OSError:
            pass
        if not out.get("ok") and STORE:
            STORE.msg_send("plop", "다듬기 주문서 '%s' 를 시작하지 못했어요. %s" % (fn[:40], out.get("say")), label="플롭", level=5, quiet=True)


# ------------------------------------------------------------ 재기
def _node():
    try:   # detect-1210 찾기는 하나로
        import detect
        return detect.find_bin(["node"]) or "node"
    except ImportError:
        pass
    for p in (shutil.which("node"), os.path.expanduser("~/.local/bin/node"), "/opt/homebrew/bin/node", "/usr/local/bin/node"):
        if p and os.path.exists(p):
            return p
    return "node"


def _subst(cmd, work):
    return (cmd.replace("{dir}", _q(work)).replace("{tools}", _q(TOOLS)).replace("{hub}", _q(HERE))
            .replace("{node}", _q(_node())).replace("{python}", _q(sys.executable)))


def _q(p):
    return "'" + str(p).replace("'", "'\\''") + "'"


def _run(cmd, work, timeout):
    env = dict(os.environ, TUNE_DIR=work)
    for k in ("HUB_DATA", "HUB_PORT"):
        env.pop(k, None)
    try:
        p = subprocess.run(["/bin/sh", "-c", "exec nice -n 10 /bin/sh -c " + _q(_subst(cmd, work))], cwd=work, env=env,
                           capture_output=True, text=True, timeout=timeout)
        return p.returncode, (p.stdout or "")[-4000:], (p.stderr or "")[-2000:]
    except subprocess.TimeoutExpired:
        return -9, "", "시간이 넘었어요"
    except OSError as e:
        return -1, "", type(e).__name__


NUM = re.compile(r"-?\d+(?:\.\d+)?(?:[eE][-+]?\d+)?")


def score_of(out):
    """재는 명령의 출력에서 점수: 'score: 1.2' 줄이 있으면 그것, 없으면 마지막 줄의 마지막 숫자."""
    for line in reversed([l for l in out.splitlines() if l.strip()]):
        m = re.search(r"score\s*[:=]\s*(" + NUM.pattern + ")", line, re.I)
        if m:
            return float(m.group(1))
    for line in reversed([l for l in out.splitlines() if l.strip()]):
        ns = NUM.findall(line)
        if ns:
            return float(ns[-1])
    return None


def measure(spec, work):
    """repeat 번 재서 가운데 값. 실패하면 (None, 까닭)."""
    vals, last = [], ""
    for _ in range(spec["repeat"]):
        code, out, err = _run(spec["measure"], work, conf()["measure_timeout"])
        v = score_of(out) if code == 0 else None
        if v is None:
            last = (err or out or "점수가 나오지 않았어요").strip().splitlines()[-1:] or [""]
            return None, ("재지 못했어요: " + last[0])[:200]
        vals.append(v)
    return statistics.median(vals), ""


def better(spec, new, old):
    """margin 만큼은 나아져야 좋아진 것으로 친다(재는 값이 흔들리므로)."""
    if new is None:
        return False
    if old is None:
        return True
    gap = abs(old) * spec["margin"]
    return new < old - gap if spec["better"] == "lower" else new > old + gap


# ------------------------------------------------------------ AI 에게 한 수 묻기
SYSTEM = ("너는 plop 의 '저절로 다듬기' 담당이다. 점수를 더 좋게 만들 작은 수 하나를 골라, 파일을 직접 고치지 말고 "
          "고칠 곳을 JSON 하나로만 답한다. 설명·코드 울타리 없이 JSON 만.")
PROMPT = """목표: {goal}
점수: {metric} ({unit}), {dir_word}. 처음 {base}, 지금까지 가장 좋은 것 {best}.
고쳐도 되는 파일(지금 폴더 기준): {files}
{history}
{body}
할 일
- 지금 가장 좋은 판에서 점수를 더 좋게 할 작은 수 하나를 고른다. 앞에서 되돌린 수와 같은 생각은 다시 하지 않는다.
- 동작·보이는 모습·글은 바꾸지 않는다(같은 결과를 더 가볍게). 점수만 맞추는 꼼수(재는 코드 피하기, 기능 끄기)는 안 된다.
- 고칠 곳은 많아야 6군데, 각 old 는 그 파일에 딱 한 번 나오는 글 그대로.

답 모양
{{"idea": "무엇을 왜 바꾸는지 한 줄(한국어)", "edits": [{{"file": "파일", "old": "지금 글 그대로", "new": "바꿀 글"}}]}}
"""


def _history(st):
    rows = []
    for t in st.get("tries", [])[-14:]:
        rows.append("- %d번: %s → %s%s" % (t["n"], t.get("idea") or "?", "재지 못함" if t.get("score") is None else t["score"],
                                          " (남김)" if t.get("kept") else " (되돌림: %s)" % (t.get("why") or "나아지지 않음")))
    return ("앞에서 해 본 것\n" + "\n".join(rows) + "\n") if rows else ""


def _body(spec, work):
    parts, total = [], 0
    for f in spec["files"]:
        try:
            with open(os.path.join(work, f), encoding="utf-8", errors="replace") as fh:
                t = fh.read()
        except OSError:
            continue
        total += len(t)
        parts.append((f, t))
    if total <= 60000:
        return "\n".join("[파일 %s]\n%s\n[파일 끝]" % (f, t) for f, t in parts)
    return "파일이 길어 여기에 다 싣지 않았어요. 지금 폴더에서 직접 읽어 보고(읽기만) 고칠 곳을 고르세요."


def ask_ai(st, work):
    spec = st["spec"]
    prompt = PROMPT.format(goal=spec["goal"] or spec["title"], metric=spec["metric"], unit=spec["unit"] or "-",
                           dir_word="낮을수록 좋음" if spec["better"] == "lower" else "높을수록 좋음",
                           base=st.get("base"), best=st.get("best"), files=", ".join(spec["files"]),
                           history=_history(st), body=_body(spec, work))
    fake = os.environ.get("HUB_TUNE_FAKE")
    if fake:    # 시험용: 주문서를 받아 답을 내는 작은 프로그램
        p = subprocess.run([sys.executable, fake, work, str(st.get("round"))], input=prompt, capture_output=True, text=True, timeout=60)
        return p.stdout, "시험", None
    import route, usage
    import worker as W
    from engines.base import Req
    if WORKER is None:
        return None, None, "plop 일꾼이 없어요"
    req = route.request("코드를 읽고 성능을 다듬을 작은 수 하나 고르기", role="talk", need="code", uses=[])
    order, _, _ = WORKER._choose("talk", req=req)
    if not order:
        return None, None, "쓸 수 있는 AI 가 없어요"
    why = "답을 받지 못했어요"
    for eng, model in order[:2]:
        started = time.time()
        try:
            run = eng.start(Req("talk", prompt, system=SYSTEM, model=model, cwd=work, resume=None, tools="read",
                                stream=True, timeout=conf()["ai_timeout"], hub_url=WORKER.hub_url, data_dir=W.DATA, here=W.HERE))
            text, result = "", None
            for ev in run.events():
                if ev["t"] == "delta":
                    text += ev["text"]
                elif ev["t"] == "limit":
                    usage.note_rate_limit(STORE, ev["raw"])
                elif ev["t"] == "result":
                    result = ev
        except Exception as e:
            why = "%s 에서 문제가 생겼어요 (%s)" % (eng.label, type(e).__name__)
            continue
        result = result or {"ok": False, "fail": "other"}
        u = dict(result.get("usage") or {})
        u["ok"] = bool(result.get("ok"))
        try:
            STORE.add_run(None, "talk", started, u, engine=eng.name, model=model)
        except Exception as _oops_e:
            oops.note(_oops_e)
        if u["ok"]:
            return (result.get("text") or text), eng.label, None
        if result.get("fail") == "limit":
            WORKER._cool(eng)
            return None, None, "limit:%s 사용 한도에 닿았어요" % eng.label
        why = "%s 답하지 못했어요" % eng.label
    return None, None, why


def _json_in(text):
    s = str(text or "")
    a, z = s.find("{"), s.rfind("}")
    if a < 0 or z <= a:
        return None
    try:
        d = json.loads(s[a:z + 1])
        return d if isinstance(d, dict) else None
    except ValueError:
        return None


def apply_edits(spec, work, edits):
    """old 가 딱 한 번 나오는 것만, 고쳐도 되는 파일에만. → (바꾼 수, 까닭)"""
    if not isinstance(edits, list) or not edits:
        return 0, "고칠 곳이 없어요"
    texts = {}
    for e in edits[:6]:
        if not isinstance(e, dict):
            return 0, "고칠 곳 모양이 이상해요"
        f = os.path.normpath(str(e.get("file") or "")).lstrip("/")
        if f not in spec["files"]:
            return 0, "고쳐도 되는 파일이 아니에요: %s" % f[:60]
        old, new = str(e.get("old") or ""), str(e.get("new") or "")
        if not old or old == new:
            return 0, "old 가 비었거나 new 와 같아요"
        if f not in texts:
            with open(os.path.join(work, f), encoding="utf-8") as fh:
                texts[f] = fh.read()
        if texts[f].count(old) != 1:
            return 0, "고칠 글을 딱 한 곳에서 찾지 못했어요"
        texts[f] = texts[f].replace(old, new, 1)
    for f, t in texts.items():
        with open(os.path.join(work, f), "w", encoding="utf-8") as fh:
            fh.write(t)
    return len(edits[:6]), ""


# ------------------------------------------------------------ 한 다듬기 돌리기
def _md5(p):
    try:
        with open(p, "rb") as f:
            return hashlib.md5(f.read()).hexdigest()
    except OSError:
        return ""


def _copy_tree(spec, src_root, dst):
    cap = conf()["max_copy_mb"] * 1024 * 1024
    size = 0
    for rel in list(dict.fromkeys(spec["files"] + spec["copy"])):
        s = os.path.join(src_root, rel)
        d = os.path.join(dst, rel)
        if os.path.isdir(s):
            for base, dirs, fns in os.walk(s):
                dirs[:] = [x for x in dirs if not x.startswith(".") and x not in ("node_modules", "build", "DerivedData")]
                for fn in fns:
                    sp = os.path.join(base, fn)
                    if SECRET.search(os.path.relpath(sp, src_root)) or os.path.islink(sp):
                        continue
                    size += os.path.getsize(sp)
                    if size > cap:
                        raise ValueError("재는 데 쓸 파일이 너무 커요")
                    dp = os.path.join(dst, os.path.relpath(sp, src_root))
                    os.makedirs(os.path.dirname(dp), exist_ok=True)
                    shutil.copy2(sp, dp)
        elif os.path.isfile(s):
            size += os.path.getsize(s)
            if size > cap:
                raise ValueError("재는 데 쓸 파일이 너무 커요")
            os.makedirs(os.path.dirname(d), exist_ok=True)
            shutil.copy2(s, d)


def _snap(spec, frm, to):
    for f in spec["files"]:
        os.makedirs(os.path.dirname(os.path.join(to, f)), exist_ok=True)
        shutil.copy2(os.path.join(frm, f), os.path.join(to, f))


def _diff(spec, a_dir, b_dir):
    out = []
    for f in spec["files"]:
        try:
            a = open(os.path.join(a_dir, f), encoding="utf-8", errors="replace").read().splitlines(True)
            b = open(os.path.join(b_dir, f), encoding="utf-8", errors="replace").read().splitlines(True)
        except OSError:
            continue
        out.extend(difflib.unified_diff(a, b, "원본/" + f, "다듬은/" + f, n=2))
    return "".join(out)[:200000]


def _gate(st, deadline):
    """램이 빠듯하거나 plop 을 멈춰 두면 기다린다. 오래 안 풀리면 까닭을 돌려준다."""
    waited = 0
    limit = conf()["ram_wait_min"] * 60
    while True:
        if int(st["id"]) in _stop:
            return "멈춰 달라고 해서 멈췄어요."
        if time.time() > deadline:
            return "정한 시간이 다 됐어요."
        pr = pressure()
        paused = False
        try:
            paused = bool(STORE.get("paused")) if STORE else False
        except Exception as _oops_e:
            oops.note(_oops_e)
        tight = pr is not None and pr.get("level") in ("warn", "critical")
        if not tight and not paused:
            if st.get("note"):
                st["note"] = ""
                _save(st)
            return None
        if waited >= limit:
            return "램이 %d분 넘게 빠듯해서 멈췄어요." % (limit // 60) if tight else "plop 을 멈춰 둔 동안이라 멈췄어요."
        note = "램이 빠듯해 기다리는 중" if tight else "plop 이 멈춰 있어 기다리는 중"
        if st.get("note") != note:
            st["note"] = note
            _save(st)
        time.sleep(20)
        waited += 20


def run_one(st):
    spec = st["spec"]
    rd = _rdir(st["id"])
    src_root = os.path.join(lab(), spec["root"])
    work, orig, best = os.path.join(rd, "work"), os.path.join(rd, "orig"), os.path.join(rd, "best")
    st.update(state="running", started=time.time(), why="")
    _save(st)
    deadline = time.time() + spec["minutes"] * 60
    try:
        for d in (work, orig, best):
            shutil.rmtree(d, ignore_errors=True)
        _copy_tree(spec, src_root, work)
        _snap(spec, work, orig)
        _snap(spec, work, best)
        st["orig_md5"] = {f: _md5(os.path.join(src_root, f)) for f in spec["files"]}
        why = _gate(st, deadline)
        if why:
            return _end(st, "stopped", why)
        if spec["check"]:
            code, out, err = _run(spec["check"], work, conf()["measure_timeout"])
            if code != 0:
                return _end(st, "failed", "고치기 전부터 확인 명령이 통과하지 않아요: " + ((err or out).strip().splitlines() or [""])[-1][:160])
        base, why = measure(spec, work)
        if base is None:
            return _end(st, "failed", why)
        st["base"] = st["best"] = base
        _save(st)
        fails = 0
        for n in range(1, spec["rounds"] + 1):
            why = _gate(st, deadline)
            if why:
                return _end(st, "stopped" if "멈" in why else "done", why)
            st["round"] = n
            _save(st)
            text, who, err = ask_ai(st, work)
            t = {"n": n, "at": time.time(), "who": who}
            if err:
                t.update(idea=None, score=None, kept=False, why=err.split(":", 1)[-1])
                st["tries"].append(t)
                _save(st)
                if err.startswith("limit:"):
                    return _end(st, "done", err.split(":", 1)[1] + " 그때까지 가장 좋은 것을 남겨요.")
                fails += 1
                if fails >= 3:
                    return _end(st, "failed" if st["kept"] == 0 else "done", "AI 가 세 번 연달아 답하지 못했어요.")
                continue
            d = _json_in(text) or {}
            t["idea"] = str(d.get("idea") or "")[:200]
            changed, why = apply_edits(spec, work, d.get("edits"))
            if not changed:
                t.update(score=None, kept=False, why=why)
                st["tries"].append(t)
                _save(st)
                fails += 1
                if fails >= 3:
                    return _end(st, "failed" if st["kept"] == 0 else "done", "고칠 곳을 세 번 연달아 맞게 내지 못했어요.")
                continue
            fails = 0
            ok = True
            if spec["check"]:
                code, out, err = _run(spec["check"], work, conf()["measure_timeout"])
                if code != 0:
                    ok, t["why"] = False, "확인 명령이 통과하지 않음"
            sc, why = measure(spec, work) if ok else (None, t.get("why"))
            t["score"] = sc
            if ok and better(spec, sc, st["best"]):
                t["kept"] = True
                st["best"] = sc
                st["kept"] += 1
                _snap(spec, work, best)
            else:
                t["kept"] = False
                t.setdefault("why", why or "나아지지 않음")
                _snap(spec, best, work)      # 되돌리기
            st["tries"].append(t)
            _save(st)
        return _end(st, "done", "정한 횟수를 다 했어요.")
    except Exception as e:
        sys.stderr.write("[hub] tune run %s: %s\n" % (st["id"], type(e).__name__))
        return _end(st, "failed", "다듬다 문제가 생겼어요 (%s)" % type(e).__name__)
    finally:
        _stop.discard(int(st["id"]))


def _end(st, state, why):
    rd = _rdir(st["id"])
    st.update(state=state, why=why, ended=time.time(), note="")
    try:
        st["diff"] = _diff(st["spec"], os.path.join(rd, "orig"), os.path.join(rd, "best")) if st.get("kept") else ""
        if st["diff"]:
            with open(os.path.join(rd, "diff.patch"), "w", encoding="utf-8") as f:
                f.write(st["diff"])
    except Exception:
        st["diff"] = ""
    try:
        shutil.rmtree(os.path.join(rd, "work"), ignore_errors=True)   # 사본은 지우지 않고 끝나면 비움(다음에 다시 만듦)
    except Exception as _oops_e:
        oops.note(_oops_e)
    _save(st)
    _report(st)
    return st


def _fmt(v):
    if v is None:
        return "-"
    return ("%.3f" % v).rstrip("0").rstrip(".") if isinstance(v, float) else str(v)


def _report(st):
    if not STORE:
        return
    u = st.get("unit") or ""
    tried = len(st.get("tries", []))
    if st.get("kept") and st.get("diff"):
        pct = public(st).get("gain_pct")
        where = "앱 원본은 담당이 넣도록 고칠 거리로 남겨요" if st.get("app") else "원본은 아직 그대로예요"
        body = "'%s' 를 %d번 해 보고 %d번 남겼어요. %s %s%s → %s%s (%s%% 좋아짐). %s. 넣을까요?" % (
            st["title"], tried, st["kept"], st["metric"], _fmt(st["base"]), u, _fmt(st["best"]), u, pct, where)
        card = {"v": 1, "title": "저절로 다듬기가 끝났어요", "sub": st["title"][:60],
                "note": "%s %s → %s%s · %d번 중 %d번 남김" % (st["metric"], _fmt(st["base"]), _fmt(st["best"]), u, tried, st["kept"]),
                "open": {"label": "자세히", "path": "/tune/page#t%d" % st["id"]}}
        try:
            import card as C
            card = C.clean_card(card) or card
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:
            mid = STORE.msg_send("plop", body, kind="ask", options=["넣기", "그대로 두기"], wait=True, ttl=7 * 86400,
                                 label="플롭", card=card, open="/tune/page#t%d" % st["id"])
            _cards[int(mid)] = st["id"]
            st["card"] = int(mid)
            _save(st)
        except Exception as e:
            sys.stderr.write("[hub] tune card: %s\n" % type(e).__name__)
    else:
        body = "'%s' 다듬기: %s %s" % (st["title"], st.get("why") or "", "나아진 수를 찾지 못해 원본은 그대로예요." if st.get("base") is not None else "")
        try:
            STORE.msg_send("plop", body.strip(), label="플롭", level=5, quiet=True, open="/tune/page#t%d" % st["id"])
        except Exception as _oops_e:
            oops.note(_oops_e)


# ------------------------------------------------------------ 넣기
def apply(rid, via="screen"):
    st = _load(rid)
    if not st:
        return {"ok": False, "say": "그 다듬기는 없어요."}
    if st.get("applied"):
        return {"ok": True, "say": "이미 넣었어요.", "applied": st["applied"]}
    if not st.get("kept") or not st.get("diff"):
        return {"ok": False, "say": "넣을 바뀐 곳이 없어요."}
    spec, rd = st["spec"], _rdir(rid)
    src_root = os.path.join(lab(), spec["root"])
    moved = [f for f in spec["files"] if _md5(os.path.join(src_root, f)) != (st.get("orig_md5") or {}).get(f)]
    if st.get("app") or moved:
        d = os.path.join(lab(), "drafts")
        os.makedirs(d, exist_ok=True)
        fn = "저절로다듬기-%04d-%s.md" % (int(rid), time.strftime("%Y%m%d-%H%M"))
        why = "앱 원본은 담당이 한 곳에서만 고쳐요." if st.get("app") else "다듬는 사이 원본이 바뀌어(%s) 덮어쓰지 않았어요." % ", ".join(moved)[:120]
        with open(os.path.join(d, fn), "w", encoding="utf-8") as f:
            f.write("# 저절로 다듬기 %d: %s\n\n%s\n\n%s %s → %s%s, %d번 중 %d번 남김.\n고칠 곳: %s/%s\n\n```diff\n%s\n```\n" % (
                int(rid), st["title"], why, st["metric"], _fmt(st["base"]), _fmt(st["best"]), st.get("unit") or "",
                len(st.get("tries", [])), st["kept"], spec["root"], ", ".join(spec["files"]), st["diff"]))
        st["applied"] = {"at": time.time(), "via": via, "draft": "drafts/" + fn}
        _save(st)
        return {"ok": True, "say": why + " 바뀐 곳을 고칠 거리로 적어 두었어요.", "applied": st["applied"]}
    tag = "bak-tune-%04d" % int(rid)
    for f in spec["files"]:
        dst = os.path.join(src_root, f)
        shutil.copy2(dst, "%s.%s" % (dst, tag))
        shutil.copy2(os.path.join(rd, "best", f), dst)
    st["applied"] = {"at": time.time(), "via": via, "backup": tag}
    _save(st)
    return {"ok": True, "say": "넣었어요. 앞 판은 *.%s 로 남겨 두었어요." % tag, "applied": st["applied"]}


_YES = re.compile(r"^\s*(넣|적용|네|넵|예|응|그래|좋아|해\s*줘|ㅇㅇ|ok|yes)", re.I)


def on_reply(m):
    """확인 칸의 '넣기·그대로 두기' 답. 이 조각의 카드면 처리하고 True."""
    try:
        rid_msg = m["reply_to"]
    except (KeyError, IndexError, TypeError):
        rid_msg = None
    if not rid_msg:
        return False
    rid = _cards.get(int(rid_msg))
    if rid is None:
        for r in all_runs():
            if r.get("card") == int(rid_msg):
                rid = r["id"]
                break
    if rid is None:
        return False
    text = (m["text"] or "").strip()
    if _YES.match(text) and not text.startswith("그대로"):
        out = apply(rid, via="card")
        STORE.msg_send("plop", out["say"], label="플롭", level=5, quiet=True)
    else:
        STORE.msg_send("plop", "알겠어요. 원본은 그대로 두고, 다듬은 판은 자세히 화면에 남겨 둘게요.", label="플롭", level=5, quiet=True)
    return True


# ------------------------------------------------------------ 시계
def _merge_same():
    """예전에 겹쳐 쌓인 같은 다듬기: 돌고 있는 것(없으면 먼저 온 것) 하나만 두고 나머지 기다리는 것은 멈춤으로."""
    with _lock:
        runs = sorted(all_runs(), key=lambda r: (r["state"] != "running", r["id"]))
        seen = set()
        for r in runs:
            if r["state"] not in ("running", "queued"):
                continue
            k = _key(r.get("spec"))
            if k in seen and r["state"] == "queued":
                r.update(state="stopped", why="같은 다듬기가 이미 있어 하나로 합쳤어요.", ended=time.time())
                _save(r)
            seen.add(k)


def _loop():
    for st in all_runs():      # plop 을 다시 켜면 돌던 것은 끊긴 것으로
        if st["state"] == "running":
            st.update(state="stopped", why="plop 을 다시 켜는 사이 끊겼어요.", ended=time.time())
            _save(st)
    while True:
        _wake.wait(60)
        _wake.clear()
        try:
            _inbox()
            _merge_same()
            q = sorted((r for r in all_runs() if r["state"] == "queued"), key=lambda r: r["id"])
            if q and not any(r["state"] == "running" for r in all_runs()):
                run_one(q[0])
                _wake.set()
        except Exception as e:
            sys.stderr.write("[hub] tune loop: %s\n" % type(e).__name__)


# ------------------------------------------------------------ 화면
CSS = """
.run{background:var(--card);border-radius:18px;padding:16px 18px;margin-bottom:10px}
.run h2{font-size:16px;font-weight:620;display:flex;gap:8px;align-items:baseline}
.run h2 span{margin-left:auto;font-size:12px;color:var(--mute);font-weight:500}
.big{font-variant-numeric:tabular-nums;font-size:26px;font-weight:300;letter-spacing:-.02em;margin:6px 0 2px}
.big b{font-weight:600}
.meta{color:var(--mute);font-size:13px}
svg{width:100%;height:56px;margin:10px 0 4px;display:block}
.tries{margin-top:8px;border-top:1px solid var(--line)}
.t{display:grid;grid-template-columns:28px 1fr auto;gap:8px;font-size:13px;padding:7px 0;border-bottom:1px solid var(--line)}
.t:last-child{border-bottom:0}.t .n{color:var(--mute2);font-variant-numeric:tabular-nums}.t .s{font-variant-numeric:tabular-nums;color:var(--mute)}
.t.k .s{color:var(--ink);font-weight:600}.t .w{color:var(--mute);font-size:12px}
.acts{display:flex;gap:8px;margin-top:12px}
details{margin-top:10px}summary{color:var(--mute);font-size:13px;cursor:pointer}
pre{font:11.5px/1.5 ui-monospace,Menlo,monospace;white-space:pre-wrap;background:var(--bg);border-radius:10px;padding:10px;max-height:320px;overflow:auto;margin-top:6px}
.pre{display:flex;align-items:center;gap:12px;background:var(--card);border-radius:18px;padding:14px 18px;margin-bottom:8px}
.pre div{flex:1}.pre b{display:block;font-weight:600}.pre span{color:var(--mute);font-size:13px}
.cap{font-size:12px;color:var(--mute);font-weight:600;padding:20px 4px 8px}
.say{color:var(--mute);font-size:13px;min-height:18px;margin-top:6px}
"""

JS = r"""
var root=document.getElementById('root'),say=document.getElementById('say');
function E(t,c,x){var e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e}
function f(v){return v==null?'-':String(Math.round(v*1000)/1000)}
var ST={queued:'차례 기다림',running:'다듬는 중',done:'끝남',stopped:'멈춤',failed:'못 함'};
function post(p,b){return fetch(p,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(b||{})}).then(function(r){return r.json()})}
function spark(r){var xs=[r.base].concat(r.tries.map(function(t){return t.score})).filter(function(v){return v!=null});if(xs.length<2)return null;
 var lo=Math.min.apply(null,xs),hi=Math.max.apply(null,xs),W=300,H=56,pad=6,n=r.tries.length+1,best=r.base,pts=[],dots='';
 function y(v){return hi===lo?H/2:pad+(H-2*pad)*(r.better==='lower'?(v-lo)/(hi-lo):(hi-v)/(hi-lo))}
 var ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg');s.setAttribute('viewBox','0 0 '+W+' '+H);s.setAttribute('preserveAspectRatio','none');
 pts.push([0,y(r.base)]);r.tries.forEach(function(t,i){var x=(i+1)/(n-1)*W;if(t.kept&&t.score!=null)best=t.score;pts.push([x,y(best)]);
  if(t.score!=null){var c=document.createElementNS(ns,'circle');c.setAttribute('cx',x);c.setAttribute('cy',y(t.score));c.setAttribute('r',t.kept?3.2:2.2);c.setAttribute('fill',t.kept?'currentColor':'none');c.setAttribute('stroke','currentColor');c.setAttribute('stroke-opacity',t.kept?1:.45);s.appendChild(c)}});
 var p=document.createElementNS(ns,'polyline');p.setAttribute('points',pts.map(function(q){return q[0]+','+q[1]}).join(' '));p.setAttribute('fill','none');p.setAttribute('stroke','currentColor');p.setAttribute('stroke-width','1.5');p.setAttribute('vector-effect','non-scaling-stroke');s.insertBefore(p,s.firstChild);return s}
function card(r){var d=E('div','run');d.id='t'+r.id;var h=E('h2',null,r.title);h.appendChild(E('span',null,(ST[r.state]||r.state)+(r.state==='running'?' · '+r.round+'/'+r.rounds:'')));d.appendChild(h);
 if(r.base!=null){var b=E('div','big');b.appendChild(document.createTextNode(f(r.base)+' → '));b.appendChild(E('b',null,f(r.best)));b.appendChild(document.createTextNode(' '+(r.unit||'')));d.appendChild(b)}
 d.appendChild(E('div','meta',[r.metric,r.better==='lower'?'낮을수록 좋음':'높을수록 좋음',r.gain_pct!=null?r.gain_pct+'% 좋아짐':'',r.kept?r.tries.length+'번 중 '+r.kept+'번 남김':''].concat(r.note?[r.note]:[]).filter(Boolean).join(' · ')));
 var sp=spark(r);if(sp)d.appendChild(sp);
 if(r.why&&r.state!=='running')d.appendChild(E('div','meta',r.why));
 if(r.tries.length){var ts=E('div','tries');r.tries.slice().reverse().forEach(function(t){var row=E('div','t'+(t.kept?' k':''));row.appendChild(E('span','n',t.n));var mid=E('div');mid.appendChild(E('div',null,t.idea||'(고칠 곳을 내지 못함)'));if(!t.kept&&t.why)mid.appendChild(E('div','w','되돌림 · '+t.why));row.appendChild(mid);row.appendChild(E('span','s',t.score==null?'-':f(t.score)));ts.appendChild(row)});d.appendChild(ts)}
 var a=E('div','acts');
 if(r.state==='running'||r.state==='queued'){var s=E('button','btn','멈추기');s.onclick=function(){post('/tune/'+r.id+'/stop').then(function(x){say.textContent=x.say;load()})};a.appendChild(s)}
 if(r.state!=='running'&&r.kept&&!r.applied){var p=E('button','btn ink',r.app?'고칠 거리로 넘기기':'원본에 넣기');p.onclick=function(){p.disabled=true;post('/tune/'+r.id+'/apply').then(function(x){say.textContent=x.say;load()})};a.appendChild(p)}
 if(r.applied)a.appendChild(E('span','meta',r.applied.draft?'고칠 거리로 넘김':'원본에 넣음'));
 if(a.children.length)d.appendChild(a);
 if(r.kept&&r.state!=='running'){var dt=E('details');dt.appendChild(E('summary',null,'바뀐 곳 보기'));var pr=E('pre');dt.appendChild(pr);dt.ontoggle=function(){if(dt.open&&!pr.textContent)fetch('/tune/'+r.id).then(function(x){return x.json()}).then(function(x){pr.textContent=x.diff||'(없음)'})};d.appendChild(dt)}
 return d}
var timer=0;
function load(){fetch('/tune').then(function(r){return r.json()}).then(function(D){root.textContent='';
 if(D.runs.length){D.runs.forEach(function(r){root.appendChild(card(r))})}
 var ps=D.presets.filter(function(p){return !p.live});   // 도는 동안은 시작 카드를 숨긴다(12-10 plopfix-538)
 if(ps.length)root.appendChild(E('div','cap','정해 둔 다듬기'));
 ps.forEach(function(p){var d=E('div','pre'),m=E('div');m.appendChild(E('b',null,p.title));m.appendChild(E('span',null,p.goal));d.appendChild(m);var b=E('button','btn','시작');b.onclick=function(){b.disabled=true;post('/tune',{preset:p.name}).then(function(x){say.textContent=x.say;load()})};d.appendChild(b);root.appendChild(d)});
 if(location.hash&&!load.j){load.j=1;var t=document.querySelector(location.hash);if(t)t.scrollIntoView()}
 clearTimeout(timer);if(D.busy)timer=setTimeout(load,4000)}).catch(function(){say.textContent='불러오지 못했어요.'})}
load();
"""


def page():
    import playground as P
    body = "<h1>저절로 다듬기</h1><p class=sub>점수를 재며 고치고, 나빠지면 되돌리기를 저절로 되풀이해요.</p><div id=root></div><p class=say id=say></p>"
    return P._page("저절로 다듬기", body, CSS, JS)


GUIDE = """

[저절로 다듬기]
- 재면서 여러 번 고쳐 더 좋게 만들어 달라는 일이고 점수를 재는 명령을 만들 수 있으면, 작업실/tune/inbox/<이름>.json 에 다듬기 주문서를 둔다. plop 이 사본에서 고치고 재고 되돌리기를 저절로 되풀이하고 결과를 카드로 알린다. 주문서 모양은 projects/hub/autotune.py 맨 위 설명대로. 점수를 잴 수 없으면 쓰지 않는다.
"""


def install(store, worker, routes, bad, loop=True):
    global STORE, WORKER
    STORE, WORKER = store, worker
    try:   # 일하는 AI 가 두 기능을 쓸 수 있게 일 지시문 끝에 짧게 알린다
        import worker as worker_mod
        def read_prompt(base, name):
            # 12-10 plopfix-539: 만져서 고치기 안내는 뺐다(사용자 "만져서는 의미없어보이고", 일주일 동안 쓴 적 없음). 기능 자체(/playground)는 남겨 둠.
            return base + GUIDE if name == "work.md" and "[저절로 다듬기]" not in base else base
        hooks.post(worker_mod, "read_prompt", read_prompt, by="autotune")
    except Exception as e:
        sys.stderr.write("[hub] tune 안내를 못 붙임: %s\n" % type(e).__name__)
    try:   # 확인 칸 답 받기: 예약 조각의 답 고리에 끼운다(없으면 답이 새 부탁으로 샘)
        import schedule
        raw = schedule.Scheduler._reply_hook

        def _reply_hook(self, m):
            try:
                if on_reply(m):
                    return True
            except Exception as e:
                sys.stderr.write("[hub] tune reply: %s\n" % type(e).__name__)
            return raw(self, m)
        schedule.Scheduler._reply_hook = _reply_hook
    except Exception as e:
        sys.stderr.write("[hub] tune 답 고리를 못 붙임: %s\n" % type(e).__name__)

    def r_list(h, qs):
        _merge_same()
        runs = all_runs()
        pre = []
        for k, v in presets().items():
            s, _ = clean_spec(v)
            live = _live(_key(s), runs) if s else None
            pre.append({"name": k, "title": v.get("title") or k, "goal": v.get("goal") or "", "live": live["id"] if live else None})
        return {"runs": [public(r) for r in runs], "busy": any(r["state"] in ("running", "queued") for r in runs),
                "presets": pre,
                "ram": (pressure() or {}).get("level")}

    def r_page(h, qs):
        import playground as P
        P._send_html(h, page())

    def r_one(h, qs, rid):
        st = _load(rid)
        if not st:
            raise bad(404, "그 다듬기는 없어요.")
        return public(st, full=True)

    def r_start(h, qs):
        d = h.body()
        if d.get("preset"):
            p = presets().get(str(d["preset"]))
            if not p:
                raise bad(404, "그런 정해 둔 다듬기는 없어요.")
            spec = dict(p)
            for k in ("rounds", "minutes"):
                if d.get(k):
                    spec[k] = d[k]
        else:
            spec = d.get("spec")
        out = start(spec, src="screen")
        if not out.get("ok"):
            raise bad(400, out.get("say"))
        return out

    def r_stop(h, qs, rid):
        h.body()
        return stop(rid)

    def r_apply(h, qs, rid):
        h.body()
        return apply(rid)

    routes.append((r"/tune", "GET", r_list))
    routes.append((r"/tune/page", "GET", r_page))
    routes.append((r"/tune/(\d{1,5})", "GET", r_one))
    routes.append((r"/tune", "POST", r_start))
    routes.append((r"/tune/(\d{1,5})/stop", "POST", r_stop))
    routes.append((r"/tune/(\d{1,5})/apply", "POST", r_apply))

    def extra():
        try:
            r = next((x for x in all_runs()[:5] if x["state"] in ("running", "queued")), None)
        except Exception:
            r = None
        return {"tune": {"id": r["id"], "title": r["title"], "state": r["state"], "round": r["round"], "rounds": r["rounds"]} if r else None}
    if hasattr(store, "state_fns"):
        store.state_fns.append(extra)
    else:
        def state_plus(out):
            try:
                out.update(extra())
            except Exception as _oops_e:
                oops.note(_oops_e)
        hooks.post(store, "state", state_plus, by="autotune")
    if loop:
        threading.Thread(target=_loop, daemon=True).start()
