# -*- coding: utf-8 -*-
"""verify-1203 검토 AI 가 직접 써 보고 판정한다 (하네스 추천 3번, Anthropic 하네스 글의 '평가하는 AI' 방식).

예전: 검토 AI 는 읽기 도구만 받아 결과 파일과 요약을 읽고 "괜찮아 보인다"로 판정했다(큰 일에만).
이제: 독립 검토가 필요한 일은
  1) 계획 때 통과 기준(checks)을 1~4개 정한다. 별도 계획 검토가 붙으면 그 AI 가 기준을 살펴 확정한다 (data/verify/<번호>.json)
  2) 일 AI 는 그 기준을 받아 끝내기 전에 스스로 확인하고 근거에 적는다
  3) 일이 끝나면 새 대화의 AI 가 macOS 샌드박스 안에서 관련 근거를 직접 확인해 기준마다 통과/안 됨/확인 못 함을 가른다
     (코드는 고치지 못한다: 자기 상자와 화면 사진 자리에만 쓸 수 있음. Claude 는 제 샌드박스로, Gemini·Codex 는 jobsbox.cage 로 통째로 가둔다)
  4) 안 됨이 있으면 결과를 만든 AI 의 같은 대화로 한 번 돌려보내 고치게 하고, 다시 직접 돌려 본다
  5) 판정은 일 기록·결과 글('검토 확인:' 줄)·요약 끝(' · 직접 돌려 본 검토 통과')에 남는다
  큰 일(프로젝트)의 '다른 AI 의 검토'도 가둘 수 있는 AI 가 맡으면 같은 방식으로 돈다(가둘 수 없는 AI 면 읽기만).
  last-1217 가벼운 모델(Haiku·Flash·mini 등, 능력 카드 등급 3 이하)이 한 일은 쉬운 일·기준 없는 일·가벼운 부탁이어도
  무언가 바꿨거나 코드 일이면 센 모델(Claude 는 Opus)이 마지막에 원래 부탁대로 됐는지·다른 곳이 망가지지 않았는지 직접 확인한다.

설정 data/config.json "verify": {
  "off": false,
  "who": "code",       # code: 바뀐 코드와 시작 전 기준이 있는 일 · all: 쉬운 코드도 포함 · off
  "model": "",         # Claude 가 검토할 때의 모델. 비우면 분배표대로
  "effort": "high",
  "rounds": 1,         # 고치게 하고 다시 돌려 보는 횟수
  "timeout": 900       # 한 번 돌려 보는 데 쓰는 시간(초)
}
끄기: "verify": {"off": true}  또는 환경 변수 PLOP_VERIFY=0
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210
import json
import os
import re
import time
import config

HOME = os.path.expanduser("~")
RESULTS = ("통과", "안 됨", "확인 못 함")


def conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("verify")


def on(c=None):
    c = conf() if c is None else c
    if c.get("off") or str(c.get("who") or "code") == "off" or os.environ.get("PLOP_VERIFY") == "0":
        return False
    return True


def _one(s):
    return " ".join(str(s or "").split()).strip()


# ───────────────────────── 1. 통과 기준 (계획 때)

def clean(items):
    """나누기 AI 가 적은 통과 기준 → 글 목록(최대 4개, 한 줄씩)."""
    out = []
    for x in items if isinstance(items, list) else []:
        if isinstance(x, dict):
            x = x.get("check") or x.get("text") or x.get("criterion") or ""
        x = _one(x)[:180]
        if len(x) >= 4 and x not in out:
            out.append(x)
    return out[:4]


def path(data_dir, jid):
    return os.path.join(data_dir, "verify", "%d.json" % int(jid))


@oops.give(dict, OSError, ValueError, TypeError)
def load(data_dir, jid):
    with open(path(data_dir, jid), encoding="utf-8") as f:
        d = json.load(f)
    return d if isinstance(d, dict) else {}


@oops.give(None)
def record(data_dir, jid, **kw):
    """data/verify/<번호>.json 에 덧붙여 적는다."""
    d = load(data_dir, jid)
    d.update(kw)
    os.makedirs(os.path.join(data_dir, "verify"), exist_ok=True)
    safefile.write_json(path(data_dir, jid), d, indent=1)
    return d


def save_plan(data_dir, jid, it):
    """일 종류와 관계없이 계획 단계 통과 기준을 남긴다."""
    it = it or {}
    checks = clean(it.get("checks"))
    if not checks:
        return []
    record(data_dir, jid, checks=checks, by="plan", at=time.time())
    return checks


def checks_for(store, data_dir, j):
    """이 일(또는 미션이면 프로젝트)의 통과 기준."""
    j = j or {}
    got = load(data_dir, j.get("id") or 0).get("checks") if j.get("id") else None
    if not got and j.get("parent"):
        got = load(data_dir, j["parent"]).get("checks")
    return clean(got)


# ───────────────────────── 2. 맡을지

def changed(text):
    """일 AI 가 무언가 바꿨다고 했는가 ('바뀐 것:' 줄 가운데 '없음'이 아닌 것)."""
    for m in re.findall(r"^\s*바뀐\s*것\s*[:：]\s*(.+)$", text or "", re.M):
        if not re.match(r"^(없음|없어요|없습니다|-|none)\s*$", m.strip(), re.I):
            return True
    return False


def calibration_note():
    """평가자 판정 흔들림을 줄이는 비식별 보정 사례. 실제 결과나 개인 자료는 넣지 않는다."""
    return ("\n\n[판정 보정 사례]\n"
            "- 실행으로 기준 미달이 드러난 뒤 '사소하다'고 낮춰 승인한 경우: 기준 미달로 판정한다.\n"
            "- 핵심 흐름만 확인하고 주요 가장자리 조건을 확인하지 않은 경우: 전체 통과로 추정하지 않고 확인 못 함으로 남긴다.\n"
            "- 기준은 충족했는데 취향이나 요청 밖의 개선만 남은 경우: 고칠 것으로 올리지 않는다.")


def wants(j, text, store=None, data_dir=None, c=None, light=False):
    """끝난 일을 직접 돌려 보는 검토에 넘길까. light: 가벼운 모델이 한 일. → (넘길까, 까닭)"""
    c = conf() if c is None else c
    j = j or {}
    if not on(c):
        return False, "꺼 둠"
    if j.get("kind") in ("review", "project") or (j.get("kind") == "quick" and not light):
        return False, "검토·가벼운 일"
    if str(j.get("followup") or "").lstrip().startswith("[올리기 허락]"):
        return False, "올리기 차례"   # polish-1210 검토를 마친 것을 올리기만 하는 차례: 다시 검토·고치기를 돌리지 않는다
    has = bool(checks_for(store, data_dir, j)) if data_dir else False
    if j.get("need") != "code" and not has and not (light and changed(text)):
        return False, "코드 일이 아님"
    if j.get("parent") and store is not None:   # 미션은 마지막 것(사용자에게 줄 결과물을 모으는 것)만
        with oops.quiet():
            kids = [k for k in store.children(j["parent"]) if k.get("kind") != "review" and k.get("status") != "canceled"]
            if kids and kids[-1]["id"] != j.get("id"):
                return False, "앞 미션"
    if light:   # last-1217 가벼운 모델이 한 일은 쉬운 일·바뀐 것 없다는 말이어도 마지막에 확인한다
        if not changed(text) and re.search(r"^\s*못 한 것\s*[:：]", text or "", re.M):
            return False, "바꾼 것 없이 못 했다고 적음"   # 실제로 돌려 보니 확인할 결과가 없어 Opus 를 두 번 헛돌렸다(12-17)
        return True, ""
    who = str(c.get("who") or "code")
    if who != "all":
        if j.get("need") == "code" and not changed(text):
            return False, "바뀐 것이 없음"
        if j.get("need") == "code" and j.get("lvl") == "easy" and not has:
            return False, "쉬운 일"
    return True, ""


def project_mode(j, store, data_dir, eng, c=None):
    """독립 검토를 직접 돌려 볼까 (가둘 수 있는 AI 가 맡고, 코드 일이거나 통과 기준이 있을 때)."""
    c = conf() if c is None else c
    if not on(c) or not getattr(eng, "isolated_verify", False) or not j or j.get("kind") != "review":
        return False
    p = store.job(j["parent"]) if (store is not None and j.get("parent")) else None
    if not p:
        return False
    if p.get("need") == "code" or load(data_dir, p["id"]).get("checks"):
        return True
    kids = [k for k in store.children(p["id"]) if k.get("kind") != "review" and k.get("status") == "done"]
    return any(k.get("need") == "code" for k in kids)


def model_for(j, c=None):
    c = conf() if c is None else c
    if c.get("model"):
        return str(c["model"])
    return "opus" if (j or {}).get("lvl") == "hard" else "sonnet"


def strong(model):
    """last-1217 가벼운 모델이 한 일을 확인할 모델: Opus (설정한 검토 모델이 Opus·Fable 이면 그대로)."""
    m = str(model or "")
    return m if re.search(r"opus|fable", m, re.I) else "opus"


def effort(c=None):
    c = conf() if c is None else c
    e = str(c.get("effort") or "high")
    return e if e in ("low", "medium", "high", "xhigh", "max") else "high"


def rounds(c=None):
    c = conf() if c is None else c
    try:
        return max(0, min(3, int(c.get("rounds", 1))))
    except (TypeError, ValueError):
        return 1


def timeout(c=None):
    c = conf() if c is None else c
    try:
        return max(120, min(3600, int(c.get("timeout", 900))))
    except (TypeError, ValueError):
        return 900


# ───────────────────────── 3. 일 AI 에게

def work_note(checks):
    if not checks:
        return ""
    return ("\n\n[통과 기준] 계획 때 정한 기준이다. 끝내기 전에 기준마다 직접 확인하고(시험·빌드·화면 찍기·명령 결과) '근거:' 에 무엇을 돌려 무엇을 봤는지 적는다. "
            "일이 끝나면 다른 AI 가 이 기준으로 직접 돌려 보고 판정한다. 기준이 원문과 어긋나면 원문을 따르고 그렇게 했다고 적는다.\n"
            + "\n".join("%d. %s" % (n + 1, x) for n, x in enumerate(checks)))


FIX = ("다른 AI(%s)가 네 결과를 직접 돌려 보고(시험·빌드·화면) 아래를 찾았다. 하나씩 직접 확인해서 맞는 것은 고치고, 틀린 지적은 고치지 않고 까닭을 적는다. "
       "고친 뒤 같은 것을 다시 돌려 통과를 확인한다. 끝맺는 형식(요약: / 바뀐 것: / 근거: / 파일:)은 그대로 지키고, 요약에는 최종 결과와 함께 무엇을 고쳤는지 한마디 적는다.\n\n"
       "[직접 돌려 본 검토에서 나온 것]\n%s")


# ───────────────────────── 4. 검토 AI 에게

def prompt(j, checks, result_text, author, ws=None, parent=None, kids=None, work_dir=None, light="", block=""):
    """검토 AI 에게 줄 말. j 는 일(바로 검토) 또는 프로젝트(큰 일의 검토). light: 일을 한 가벼운 모델 이름.
    block 이 있으면(완주) 기준과 할 일은 그 글이 말하고, 일 AI 가 한 말은 보이지 않는다."""
    p = parent or j or {}
    out = "[검토 맡은 일] %s\n다른 AI(%s)가 아래 부탁을 처리했다. 고친 결과를 직접 돌려 보고 판정한다.\n\n[사용자가 쓴 원문]\n%s" % (
        p.get("title") or "", author or "다른 AI", p.get("raw") or "")
    if work_dir:
        out += ("\n\n[자리] 일 AI 는 %s 에서 일했다. 원문과 결과 글의 상대 경로(예: projects/…)는 이 폴더에서부터다. "
                "너의 작업 폴더는 검토 상자라 그곳에서 찾지 않는다." % work_dir)
    body = (p.get("body") or "").strip()
    if body and " ".join(body.split()) != " ".join(str(p.get("raw") or "").split()):
        out += "\n\n[plop 이 정리한 지시 - 참고용]\n" + body[:3000]
    if ws:
        ws = ("\n\n[고친 자리] 이 일은 사본 %s 에서 고쳤고 아직 원본에 합치기 전이다. 시험·빌드는 이 사본에서 돌린다"
              "(예: cd %s && PLOP_RAM_GATE=0 python3 tests/…). 시험 서버를 켤 때는 PLOP_DATA 를 임시 폴더로 준다." % (ws.replace(HOME, "~"), ws))
    if block:
        return out + (ws or "") + "\n\n" + block
    if checks:
        out += "\n\n[시작 전 통과 기준] (각 기준의 문구를 그대로 criterion에 옮기고, 빠짐없이 근거와 함께 판정한다)\n" + "\n".join("%d. %s" % (n + 1, x) for n, x in enumerate(checks))
    else:
        out += ("\n\n[시작 전 통과 기준] 이 예전 일에는 기준이 전달되지 않았다. 결과를 본 뒤 새 요구를 통과 조건으로 만들지 말고, "
                "사용자가 시킨 내용과 직접 확인 가능한 증거만으로 판정한다. 확인할 근거가 없으면 통과로 추정하지 않는다.")
    if light:
        out += ("\n\n[마지막 확인] 이 일은 가벼운 모델(%s)이 했다. 사용자가 원문에서 바란 것이 실제로 그렇게 됐는지, "
                "고치면서 다른 곳이 망가지거나 빠뜨린 것이 없는지 직접 돌려 보고 판정한다. 일 AI 가 '됐다'고 적은 말은 근거로 치지 않는다." % light)
    out += calibration_note()
    if kids and len(kids) > 1:
        out += "\n\n[이 일은 미션으로 나눠 처리했다]"
        for k in kids:
            out += "\n- %s: %s (파일: %s)" % (k.get("title"), k.get("summary") or "끝남", k.get("path") or "없음")
    out += ws or ""
    out += "\n\n[일 AI 가 남긴 결과의 끝부분]\n" + str(result_text or "")[-5000:]
    return out


def shots_dir(work_dir, drafts, jid, tag=""):
    return os.path.join(work_dir, drafts, "플롭-%d-검토%s" % (int(jid), tag))


def sandbox(jid, j, work_dir, drafts, trash, live, data_dir, c=None, tag=""):
    """검토 AI 를 돌릴 샌드박스 (jobsbox 와 같은 꼴). 쓸 수 있는 곳: 이 검토의 상자, 화면 사진 자리, 프로그램 캐시, (앱 일) 빌드 중간 파일.
    결과를 만든 사본·원본은 쓰지 못한다(읽기만). Edit·Write·NotebookEdit 은 모든 곳에서 막는다. tag: 함께 보는 AI 마다 따로인 이름."""
    import jobsbox
    box = os.path.join(data_dir, "verify", "box-%d%s" % (int(jid), tag.replace("-", "/")))   # 허용 규칙(super_look)은 box-<번호> 안을 검토의 자리로 안다
    shots = shots_dir(work_dir, drafts, jid, tag)
    for d in (box, shots):
        os.makedirs(d, exist_ok=True)
    info = {k: (j or {}).get(k) for k in ("title", "raw", "cat", "need")}
    app = jobsbox.is_app(info)
    roots = [os.path.realpath(box), os.path.realpath(shots), os.path.join(HOME, ".cache"), os.path.join(HOME, "Library", "Caches"),
             os.path.join(HOME, ".npm")]
    if app:
        roots.append(os.path.join(HOME, "Library", "Developer"))
    sc = jobsbox.conf()
    s = jobsbox.settings(roots, live, work_dir, sc, box=None)
    # ~/Work 의 허락 규칙 Edit(_AI작업실/**)·Write(...) 가 샌드박스 쓰기 허용으로도 옮겨져 _AI작업실 전체가 열린다(12-03 시험으로 확인).
    # 검토는 고치지 않으니 쓰기 허락 규칙은 모두 뺀다(웹 찾기 같은 나머지 허락은 둔다).
    s["permissions"]["allow"] = [a for a in (s["permissions"].get("allow") or []) if not str(a).startswith(("Edit", "Write", "MultiEdit", "NotebookEdit"))]
    deny = s["permissions"].setdefault("deny", [])
    for rule in ("Edit", "Write", "NotebookEdit", "MultiEdit"):
        if rule not in deny:
            deny.append(rule)
    # 상대 경로면 검토 AI 가 자기 상자에 같은 이름 파일을 만들어 샌드박스 밖에서 돌릴 수 있었다: 진짜 앱 폴더의 절대 경로만(12-17 점검 중간)
    ios = os.path.join(os.path.dirname(os.path.realpath(live)), "plop-ios") if live else ""
    extra = []
    if ios:   # 없는 폴더여도 그 절대 경로에는 검토 AI 가 쓸 수 없다
        vis, water = os.path.join(ios, "tools", "vischeck", "vischeck.sh"), os.path.join(ios, "tools", "water-parity", "run.sh")
        extra = ["bash %s" % vis, "bash %s *" % vis, "bash %s" % water]
    s["sandbox"]["excludedCommands"] = list(s["sandbox"].get("excludedCommands") or []) + extra
    return {"cwd": box, "ws": box, "roots": roots, "settings": s, "note": "", "app": app, "shots": shots, "verify": True}


def system(text, box, shots):
    return (text or "").replace("{box}", box.replace(HOME, "~")).replace("{shots}", shots.replace(HOME, "~"))


# ───────────────────────── 5. 결과 틀과 판정

def _s(desc):
    return {"type": "string", "description": desc}


SCHEMA = {
    "type": "object",
    "properties": {
        "checks": {"type": "array", "minItems": 1, "maxItems": 6, "description": "시작 전 기준 문구를 그대로 옮긴 항목마다 확인 결과와 근거",
                   "items": {"type": "object", "properties": {
                       "criterion": _s("기준 한 줄"),
                       "result": {"type": "string", "enum": list(RESULTS), "description": "통과 · 안 됨 · 확인 못 함"},
                       "how": _s("무엇을 돌려 무엇을 봤는지 한 줄(명령·화면·시험 이름과 결과). 확인 못 함이면 까닭")},
                       "required": ["criterion", "result", "how"]}},
        "verdict": {"type": "string", "enum": ["통과", "고칠 것 있음", "확인 못 함"], "description": "안 됨은 고칠 것 있음, 누락·근거 부족·미확인은 확인 못 함, 모두 근거와 함께 통과해야 통과"},
        "fixes": {"type": "array", "maxItems": 5, "items": {"type": "string"},
                  "description": "고칠 것: 어디서 무엇을 돌렸더니 무엇이 나왔는지 + 어떻게 고치면 되는지, 한두 문장씩. 통과면 []"},
        "summary": _s("요약: 검토 결과 한 문장, 쉬운 해요체"),
        "shot": _s("직접 찍은 화면 사진 하나의 절대 경로. 없으면 빈 글자"),
    },
    "required": ["checks", "verdict", "fixes", "summary", "shot"],
}


def schema(most=0):
    """most: 기준이 이만큼까지인 검토(완주). 기준 밖에서 더 나아질 것도 따로 받는다."""
    if not most:
        return json.dumps(SCHEMA, ensure_ascii=False)
    props = dict(SCHEMA["properties"], checks=dict(SCHEMA["properties"]["checks"], maxItems=most),
                 better={"type": "array", "maxItems": 3, "items": {"type": "string"},
                         "description": "기준은 통과했지만 고치면 누가 써도 분명히 나아질 것. 취향과 새 기능은 적지 않는다. 없으면 []"})
    return json.dumps(dict(SCHEMA, properties=props), ensure_ascii=False)


def form_note():
    return ("\n\n[결과 틀] 검토를 마치면 마지막에 StructuredOutput 도구로 결과 틀을 채운다(checks=기준마다 돌려 본 결과, verdict=판정, fixes=고칠 것, "
            "summary=요약, shot=찍은 화면 사진). 틀을 채웠으면 '확인:/판정:/고칠 것:/요약:/파일:' 줄은 글에 다시 쓰지 않는다.")


def lines(d):
    """틀 → 끝맺는 줄 (worker._verdict 가 판정·고칠 것을 그대로 읽는다)."""
    d = d if isinstance(d, dict) else {}
    out, bad = [], []
    checked = assess({"ok": True, "checks": d.get("checks") or []})
    for c in checked["checks"]:
        r = c["result"]
        out.append("확인: %s | %s | %s" % (r, _one(c.get("criterion")), _one(c.get("how")) or "-"))
        if r == "안 됨":
            bad.append("%s (%s)" % (_one(c.get("criterion")), _one(c.get("how")) or "직접 돌려 보니 안 됨"))
    fixes = [_one(x) for x in (d.get("fixes") or []) if _one(x)]
    if bad and not fixes:
        fixes = ["기준을 넘지 못했어요: " + b for b in bad]
    out += ["더 좋게: " + _one(x) for x in d.get("better") or [] if _one(x)]
    v = "고칠 것 있음" if (fixes or bad or d.get("verdict") == "고칠 것 있음") else (
        "통과" if checked["ok"] and d.get("verdict") == "통과" else "확인 못 함")
    out.append("판정: " + v)
    if fixes:
        out.append("고칠 것:")
        out += ["%d. %s" % (i + 1, f) for i, f in enumerate(fixes[:5])]
    summary = _one(d.get("summary"))
    if v != "통과" and d.get("verdict") == "통과":
        summary = "확인하지 못한 기준이 남아 있어요." if v == "확인 못 함" else "직접 돌려 보니 고칠 것이 있어요."
    out.append("요약: " + (summary or {"통과": "직접 돌려 봤고 통과했어요.", "고칠 것 있음": "직접 돌려 보니 고칠 것이 있어요.", "확인 못 함": "확인하지 못한 기준이 남아 있어요."}[v]))
    shot = _one(d.get("shot")).strip("`'\"<> ")
    out.append("파일: " + (shot if shot and not re.match(r"^(없음|none|null|-)$", shot, re.I) else "없음"))
    return out


def rebuild(said, data):
    """AI 의 마지막 글 + 틀 → plop 이 읽는 검토 글."""
    t = str(said or "")
    m = re.search(r"^\s*(?:확인|판정)\s*[:：]", t, re.M)
    if m:
        t = t[:m.start()]
    t = re.sub(r"^\s*(?:요약|파일)\s*[:：].*$", "", t, flags=re.M)
    t = re.sub(r"\n{3,}", "\n\n", t).strip()
    tail = "\n".join(lines(data))
    return (t + "\n\n" + tail) if t else tail


def assess(v, expected=None):
    """필수 기준과 근거를 대조한다. 미확인은 오류와 구분해 자동 고치기를 반복하지 않는다."""
    if not v:
        return v
    v = dict(v)
    required = clean(expected if expected is not None else v.get("required_checks"))
    checks = []
    for row in v.get("checks") or []:
        row = row if isinstance(row, dict) else {}
        c = {k: _one(row.get(k)) for k in ("criterion", "result", "how")}
        if c["result"] not in RESULTS:
            c["result"] = "확인 못 함"
        if not c["criterion"]:
            c.update(criterion="기준이 적히지 않음", result="확인 못 함")
        if c["how"].casefold() in ("", "-", "—", "없음", "none", "null", "n/a"):
            c["how"] = "확인 근거가 비어 있어요."
            if c["result"] == "통과":
                c["result"] = "확인 못 함"
        checks.append(c)
    for criterion in required:
        found = [c for c in checks if c["criterion"] == criterion]
        if not found:
            checks.append({"criterion": criterion, "result": "확인 못 함", "how": "필수 기준의 확인 결과가 빠졌어요."})
        elif len(found) > 1:
            for c in found:
                if c["result"] == "통과":
                    c.update(result="확인 못 함", how="같은 필수 기준이 중복되어 판정을 확정하지 못했어요.")
    v.update(checks=checks, required_checks=required)
    if any(c["result"] == "안 됨" for c in checks):
        v["ok"] = False
    elif (not checks or any(c["result"] != "통과" for c in checks)) and v.get("ok") is True:
        v["ok"] = None
    return v


def parse(text, expected=None):
    """검토 글 → {"ok": True/False/None, "notes", "checks": [{result, criterion, how}], "summary", "shot"}."""
    text = text or ""
    checks = []
    for m in re.finditer(r"^\s*확인\s*[:：]\s*(.+)$", text, re.M):
        parts = [x.strip() for x in m.group(1).split("|")]
        r = parts[0] if parts and parts[0] in RESULTS else "확인 못 함"
        checks.append({"result": r, "criterion": parts[1] if len(parts) > 1 else "", "how": " | ".join(parts[2:]) if len(parts) > 2 else ""})
    vs = re.findall(r"^\s*판정\s*[:：]\s*(.+)$", text, re.M)
    ok = None
    if vs:
        verdict = vs[-1].strip()
        ok = True if verdict == "통과" else (False if re.search(r"고칠|불통과|아님|통과하지 못", verdict) else None)
    if any(c["result"] == "안 됨" for c in checks):
        ok = False
    notes = ""
    for m in re.finditer(r"^\s*고칠 것\s*[:：][ \t]*(.*?)(?=^\s*(?:요약|파일|판정|확인)\s*[:：]|\Z)", text, re.M | re.S):
        notes = m.group(1).strip()
    if re.match(r"^(없음|없어요|없습니다)", notes):
        notes = ""
    if ok is False and not notes:
        notes = "\n".join("- %s: %s" % (c["criterion"], c["how"]) for c in checks if c["result"] == "안 됨")
    sm = re.findall(r"^\s*요약\s*[:：]\s*(.+)$", text, re.M)
    sh = re.findall(r"^\s*파일\s*[:：]\s*(.+)$", text, re.M)
    shot = sh[-1].strip() if sh and not re.match(r"^(없음|none|-)$", sh[-1].strip(), re.I) else ""
    return assess({"ok": ok, "notes": notes, "checks": checks, "summary": sm[-1].strip() if sm else "", "shot": shot}, expected)


def finalize(text, expected=None):
    """검토 일 자체의 저장 글도 필수 조건을 대조한 판정으로 맞춘다."""
    v = parse(text, expected)
    verdict = "통과" if v["ok"] else ("고칠 것 있음" if v["ok"] is False else "확인 못 함")
    summary = v["summary"] if v["ok"] is True else (
        "확인하지 못한 기준이 남아 있어요." if v["ok"] is None else "검토에서 고칠 것을 찾았어요.")
    return rebuild(text, dict(checks=v["checks"], verdict=verdict, summary=summary, shot=v["shot"],
                              fixes=[v["notes"]] if v["notes"] else [])), summary


def count(v):
    cs = (v or {}).get("checks") or []
    return sum(1 for c in cs if c["result"] == "통과"), sum(1 for c in cs if c["result"] == "안 됨"), sum(1 for c in cs if c["result"] == "확인 못 함")


def tail(v, who, fixed=0):
    """일의 결과 글 끝에 붙일 줄 (요약:/파일: 같은 끝맺는 줄은 쓰지 않는다)."""
    if not v:
        return ""
    v = assess(v)
    p, b, u = count(v)
    head = "검토: %s 직접 돌려 봄 · %s" % (who, "통과" if v.get("ok") else ("고칠 것 남음" if v.get("ok") is False else "확인 못 함"))
    if v.get("checks"):
        head += " (기준 %d개 중 통과 %d%s%s)" % (len(v["checks"]), p, (", 안 됨 %d" % b) if b else "", (", 확인 못 함 %d" % u) if u else "")
    if fixed:
        head += " · 고친 뒤 다시 돌려 봄"
    # 결과 글은 사람이 읽는 말로(파일 주소·표 기호 없이, 2026-12-03 사용자 결과 보여 주기 기준). 찍은 사진 경로는 data/verify 에만 둔다
    out = [head] + ["검토 확인: %s · %s%s" % (c["result"], c["criterion"], (" (%s)" % c["how"]) if c.get("how") else "") for c in v.get("checks") or []]
    if v.get("ok") and v.get("extra"):
        first = _one(v["extra"].splitlines()[0] if v["extra"].splitlines() else v["extra"])
        out.append("더 알아둘 것: 검토가 기준 밖에서 짚은 것 - " + re.sub(r"^\d+\.\s*", "", first)[:120])
    if v.get("ok") is False and v.get("notes"):
        first = _one(v["notes"].splitlines()[0] if v["notes"].splitlines() else v["notes"])
        out.append("못 한 것: 직접 돌려 본 검토에서 아직 안 되는 것이 있어요 - " + re.sub(r"^\d+\.\s*", "", first)[:120])
    return "\n" + "\n".join(out)


def settle(v):
    # polish-1210 기준이 있고 모두 통과했으면 통과로 본다. 기준 밖에서 짚은 것은 고치러 돌려보내지 않고 '더 알아둘 것'으로 남긴다.
    # (예전: 기준 3개 모두 통과인데 분석 글 숫자 하나로 '고칠 것 남음' -> 고치기 되풀이, '못 한 것', 합치지 않음)
    v = assess(v)
    if v and v.get("ok") is False and v.get("checks") and all(c.get("result") == "통과" for c in v["checks"]):
        return dict(v, ok=True, extra=v.get("notes") or "", notes="")
    return v


def stamp(v, fixed=0):
    """요약 끝에 붙일 말."""
    v = assess(v)
    if not v or v.get("ok") is None:
        return ""
    if v.get("ok"):
        return " · 직접 돌려 본 검토 %s" % ("반영함" if fixed else "통과")
    return ""
