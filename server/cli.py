# -*- coding: utf-8 -*-
"""터미널 명령 tools/plop 을 받치는 서버 몫 (cli-1211, 대조표 978·979·980·981·982·983·988·997·998·715·680·717·772·64).

명령은 이미 있는 주소를 감싼다(맡기기 POST /capture, 이어 말하기 POST /jobs/N/followup, 취소 POST /jobs/N/cancel,
줄 지우기 POST /threads/N/delete, 짝짓기 POST /internal/link/pair, 자리 GET /site·POST /site/N/drop).
여기서는 없던 것만 더한다.

  GET  /jobs/<N>?wait=초(최대 120)   기존 GET /jobs/N 과 같은 답. 끝남·실패·취소·내 답 필요가 될 때까지 붙잡았다 준다.
                                     wait 나 need=1 이 있으면 job.need 에 내 답이 필요한 까닭 {kind, id?, text} 를 싣는다.
  GET  /jobs/<N>/log?from=바이트&filter=글&wait=초   일 AI 의 출력 기록을 읽기 좋은 줄로. Mac 안에서만.
       읽기는 term 의 GET /term/job/N 과 같은 job_out 으로 넘긴다(wait 는 새 줄이 올 때까지 최대 25초). 답 {lines, next, exists, alive, exit, status, running}
                                     → {"lines": [..], "next": 다음 from, "running", "exists"}
  POST /config/reload                config.json 을 다시 읽고 검사. 잘못되면 400 과 까닭, 맞으면 {"ok", "restart_needed": [칸]}
  GET  /cli · POST /cli {"on"}       ~/.local/bin/plop 링크 켜기·끄기(sudo 없음). Mac 안에서만.
                                     → {"installed", "path", "target", "on_path", "hint"}
  GET  /cli/where?job=N | ?path=폴더  일의 줄·프로젝트, 또는 그 폴더로 일한 적 있는 줄·프로젝트 → {"found", "job", "thread", "project", "title"}
  (작업 자리 치우기는 worksite 의 GET /site/space·POST /site/clean 을 그대로 쓴다)
끄기: config "cli": {"off": true}
"""
from __future__ import annotations

import copy
import json
import os
import time

import config
import oops

WAIT_MAX = 120
END = ("done", "failed", "canceled")
RESTART_KEYS = ("work_dir", "link")   # 켤 때만 읽는 칸: 바뀌면 다시 켜야 함
LOG_CHUNK = 256 * 1024
HERE = os.path.dirname(os.path.abspath(__file__))
_BOOT = {}


# ---- 내 답이 필요한가
def need_of(store, jid):
    jid = int(jid)
    ids = [jid] + [k["id"] for k in (store.children(jid) or [])]
    now = time.time()
    rows = store.q("SELECT id, kind, title, blocking, expires FROM asks WHERE status='pending' AND job_id IN (%s) ORDER BY id"
                   % ",".join("?" * len(ids)), tuple(ids))
    for a in rows:
        if a["blocking"] or not a["expires"] or now < a["expires"]:
            return {"kind": "ask", "id": a["id"], "text": (a["title"] or a["kind"] or "확인이 필요해요")[:120]}
    try:
        import drafts
        rec = drafts.record(store, jid)
        if rec and rec.get("state") == "open" and rec.get("items"):
            return {"kind": "pick", "text": "시안 %d개 가운데 하나를 골라 주세요" % len(rec["items"])}
    except Exception as _oops_e:
        oops.note(_oops_e)
    return None


def _num(qs, name, hi):
    try:
        return max(0, min(hi, int(float((qs.get(name) or ["0"])[0]))))
    except ValueError:
        return 0


def wait_job(store, jid, seconds, sleep=1.0):
    """끝나거나 답이 필요해질 때까지 기다린다. 마지막으로 본 (상태, need)."""
    end = time.time() + seconds
    while True:
        j = store.job(int(jid))
        st = (j or {}).get("status")
        need = need_of(store, jid) if j else None
        if not j or st in END or need or time.time() >= end:
            return st, need
        time.sleep(sleep)


# ---- 출력 기록을 읽기 좋은 줄로
def _short(v, n=160):
    s = " ".join(str(v or "").split())
    return s if len(s) <= n else s[:n - 1] + "…"


def render(line):
    """out.jsonl 한 줄 → 사람이 읽을 줄 목록(Claude stream-json 은 풀고, 모르는 꼴은 글만)."""
    line = line.strip()
    if not line:
        return []
    try:
        o = json.loads(line)
    except ValueError:
        return [_short(line, 300)]
    if not isinstance(o, dict):
        return [_short(line, 300)]
    t = o.get("type")
    if t == "system":
        return ["시작 · %s" % o["model"]] if o.get("subtype") == "init" and o.get("model") else []
    if t == "assistant":
        out = []
        for c in ((o.get("message") or {}).get("content") or []):
            if not isinstance(c, dict):
                continue
            if c.get("type") == "text" and str(c.get("text") or "").strip():
                out.append("말 · " + _short(c["text"], 300))
            elif c.get("type") == "tool_use":
                inp = c.get("input") if isinstance(c.get("input"), dict) else {}
                what = next((inp[k] for k in ("command", "file_path", "path", "pattern", "url", "description") if inp.get(k)), "")
                out.append("도구 · %s %s" % (c.get("name") or "", _short(what, 140)))
        return out
    if t == "result":
        return ["끝 · " + _short(o.get("result") or o.get("subtype") or "", 300)]
    if t == "user":
        return []
    for k in ("text", "message", "content"):
        if isinstance(o.get(k), str) and o[k].strip():
            return [_short(o[k], 300)]
    return []


def read_log(data, jid, start=0, filt="", wait=0):
    """읽기는 term 조각의 job_out(GET /term/job/N 과 같은 곳) 하나로. term 이 없으면 파일을 바로 읽는다."""
    r = None
    try:
        import plugins
        if "term" in plugins.LOADED:
            import term
            r = term.job_out(int(jid), start, wait)
    except Exception as _oops_e:
        oops.note(_oops_e)
    if r is None:
        f = os.path.join(data, "run", "live", str(int(jid)), "out.jsonl")
        if not os.path.isfile(f):
            r = {"gone": True}
        else:
            with open(f, "rb") as fh:
                fh.seek(start)
                r = {"data": fh.read(LOG_CHUNK).decode("utf-8", "replace"), "alive": True, "exit": None}
    if r.get("gone"):
        return {"lines": [], "next": 0, "exists": False, "alive": False, "exit": None}
    raw = r["data"].encode("utf-8")
    cut = raw.rfind(b"\n") + 1   # 덜 쓴 마지막 줄은 다음에(끝난 일이면 다 보냄)
    if not r.get("alive") or (cut == 0 and len(raw) >= LOG_CHUNK):
        cut = len(raw)
    lines = []
    for ln in raw[:cut].decode("utf-8", "replace").splitlines():
        lines += render(ln)
    if filt:
        low = filt.lower()
        lines = [x for x in lines if low in x.lower()]
    return {"lines": lines, "next": start + cut, "exists": True, "alive": bool(r.get("alive")), "exit": r.get("exit")}


# ---- 설정 다시 읽기
def check_file(path=None):
    """설정 파일을 검사만 한다. 틀리면 ValueError(까닭)."""
    path = path or config.PATH
    try:
        with open(path, encoding="utf-8") as f:
            user = json.load(f)
    except FileNotFoundError:
        return {}
    except OSError as e:
        raise ValueError("파일을 열지 못했어요 (%s)" % type(e).__name__)
    except ValueError as e:
        raise ValueError("JSON 형식이 아니에요 (%s)" % str(e)[:120])
    if not isinstance(user, dict):
        raise ValueError("맨 바깥이 { } 가 아니에요")
    config._check(config._merge(config._defaults(), copy.deepcopy(user)))
    return user


def reload_config():
    check_file()
    now = config.reload()
    return {"ok": True, "restart_needed": [k for k in RESTART_KEYS if _BOOT.get(k) != now.get(k)]}


# ---- ~/.local/bin/plop 링크
def link_path():
    return os.path.join(os.path.expanduser("~"), ".local", "bin", "plop")


def target():
    return os.path.join(HERE, "tools", "plop")


def _on_path(d):
    if d in [os.path.expanduser(p) for p in (os.environ.get("PATH") or "").split(":")]:
        return True
    home = os.path.expanduser("~")
    for rc in (".zshrc", ".zprofile", ".bash_profile", ".bashrc", ".profile"):
        try:
            with open(os.path.join(home, rc), encoding="utf-8", errors="replace") as f:
                text = f.read()
        except OSError:
            continue
        if ".local/bin" in text:
            return True
    return False


def cli_state():
    p, t = link_path(), target()
    mine = os.path.islink(p) and os.path.realpath(p) == os.path.realpath(t)
    on_path = _on_path(os.path.dirname(p))
    out = {"installed": mine, "path": p, "target": t, "on_path": on_path, "hint": ""}
    if os.path.lexists(p) and not mine:
        out["hint"] = "%s 에 다른 파일이 있어 건드리지 않았어요." % p
    elif mine and not on_path:
        out["hint"] = "터미널에서 plop 이 안 잡히면 ~/.zshrc 에 export PATH=\"$HOME/.local/bin:$PATH\" 한 줄을 더해 주세요."
    elif mine:
        out["hint"] = "새 터미널에서 plop 을 쓸 수 있어요."
    return out


def set_cli(on):
    p, t = link_path(), target()
    mine = os.path.islink(p) and os.path.realpath(p) == os.path.realpath(t)
    if on and not mine:
        if os.path.lexists(p):
            raise FileExistsError(p)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        os.symlink(t, p)
    elif not on and mine:
        os.unlink(p)
    return cli_state()


# ---- 일·폴더 → 줄·프로젝트
def _thread_row(store, tid):
    try:
        r = store.q("SELECT id, project, title, state FROM threads WHERE id=?", (int(tid),))
    except Exception:
        return None
    return dict(r[0]) if r and r[0]["state"] != "hidden" else None


def where_job(store, jid):
    try:
        r = store.q("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (int(jid),))
    except Exception:
        r = []
    t = _thread_row(store, r[0]["thread"]) if r else None
    if not t:
        return {"found": False, "job": int(jid)}
    return {"found": True, "job": int(jid), "thread": t["id"], "project": t["project"] or "", "title": t["title"] or ""}


def where_path(store, data, path):
    path = os.path.realpath(os.path.expanduser(path)).rstrip("/")
    best = None   # (때, 일)
    sd = os.path.join(data, "site")
    try:
        names = [x for x in os.listdir(sd) if x.endswith(".json") and x[:-5].isdigit()]
    except OSError:
        names = []
    for x in names:
        try:
            with open(os.path.join(sd, x), encoding="utf-8") as f:
                rec = json.load(f)
        except (OSError, ValueError):
            continue
        for s in rec.get("sites") or []:
            o = os.path.realpath(str(s.get("origin") or "")).rstrip("/")
            if o and (path == o or path.startswith(o + "/")):
                at = float(s.get("opened") or 0)
                if not best or at > best[0]:
                    best = (at, int(x[:-5]))
    jids = [best[1]] if best else []
    like = path.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_")
    try:
        jids += [r["id"] for r in store.q("SELECT id FROM jobs WHERE raw LIKE ? ESCAPE '\\' ORDER BY id DESC LIMIT 5", ("%" + like + "%",))]
    except Exception as _oops_e:
        oops.note(_oops_e)
    for jid in jids:
        w = where_job(store, jid)
        if w["found"]:
            return dict(w, path=path)
    return {"found": False, "path": path}


def _local(h, Bad):
    if h.via_tunnel() or h.client_address[0] not in ("127.0.0.1", "::1"):
        raise Bad(403, "이 주소는 Mac 안에서만 쓸 수 있어요.")


def install(srv):
    if config.section("cli").get("off"):
        return False
    Bad, store = srv.Bad, srv.STORE
    cfg = config.get()
    _BOOT.update({k: copy.deepcopy(cfg.get(k)) for k in RESTART_KEYS})

    # GET /jobs/N 을 감싼다(답 꼴 그대로, wait·need 만 더함)
    for i, (pat, m, f) in enumerate(srv.ROUTES):
        if pat == r"/jobs/(\d+)" and m == "GET":
            orig = f

            def r_job(h, qs, jid, _orig=orig):
                w = _num(qs, "wait", WAIT_MAX)
                need = None
                if w:
                    h._job(jid)   # 없는 일이면 여기서 404
                    _, need = wait_job(store, jid, w)
                out = _orig(h, qs, jid)
                if (w or (qs.get("need") or [""])[0] in ("1", "true")) and isinstance(out, dict) and isinstance(out.get("job"), dict):
                    need = need if w else need_of(store, jid)
                    if need and out["job"].get("status") not in END:
                        out["job"]["need"] = need
                return out

            srv.ROUTES[i] = (pat, m, r_job)
            break

    def r_log(h, qs, jid):
        _local(h, Bad)
        out = read_log(srv.DATA, jid, _num(qs, "from", 1 << 40), (qs.get("filter") or [""])[0][:200], _num(qs, "wait", 25))
        j = store.job(int(jid))
        out["status"] = (j or {}).get("status")
        out["running"] = out["status"] in ("planning", "queued", "running")
        return out

    def r_reload(h, qs):
        h.body()
        try:
            return reload_config()
        except ValueError as e:
            raise Bad(400, "설정 파일이 잘못돼서 적용하지 않았어요: %s" % str(e)[:200])

    def r_cli(h, qs):
        _local(h, Bad)
        return cli_state()

    def r_cli_set(h, qs):
        _local(h, Bad)
        d = h.body()
        if not isinstance(d.get("on"), bool):
            raise Bad(400, "on 은 true 또는 false 여야 해요.")
        try:
            return set_cli(d["on"])
        except FileExistsError:
            raise Bad(409, "%s 에 다른 파일이 있어 건드리지 않았어요." % link_path())
        except OSError as e:
            raise Bad(500, "링크를 바꾸지 못했어요 (%s)." % type(e).__name__)

    def r_where(h, qs):
        job = (qs.get("job") or [""])[0]
        if job.isdigit():
            return where_job(store, int(job))
        path = (qs.get("path") or [""])[0]
        if not path:
            raise Bad(400, "job 이나 path 를 주세요.")
        return where_path(store, srv.DATA, path)

    srv.ROUTES += [(r"/jobs/(\d+)/log", "GET", r_log), (r"/config/reload", "POST", r_reload),
                   (r"/cli", "GET", r_cli), (r"/cli", "POST", r_cli_set), (r"/cli/where", "GET", r_where)]
    return True
