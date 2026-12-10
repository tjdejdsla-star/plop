# -*- coding: utf-8 -*-
"""만져서 고치기 (playground, 2026-12-03 사용자 "카파시·클로드 코드 세팅 1번 적용").

말로 설명하기 어려운 화면 값(간격·크기·둥글기·색의 밝기·움직임)을 슬라이더로 직접 만지면,
바꾼 값만 모아 고칠 지시 한 덩어리로 바꿔 plop 에 맡긴다.

판(board) 하나 = JSON 하나.
  {"name": "plop-app", "title": "plop 아이폰 화면", "about": "한 줄 설명",
   "target": {"kind": "task" | "draft", "where": "고칠 파일(작업실 기준)", "project": "plop"},
   "preview": "plop-app"(안에 든 미리 보기) | {"html": "<div class=card>…</div>", "css": "…"}(var(--아이디) 를 씀),
   "controls": [{"id": "side", "label": "화면 옆 여백", "group": "자리", "type": "range" | "gray" | "select" | "toggle",
                 "min": 8, "max": 40, "step": 1, "value": 20, "unit": "pt", "options": [..],
                 "code": "K.side", "read": {"file": "작업실 기준 경로", "re": "정규식, 첫 묶음이 지금 값"}}]}
- read 가 있으면 판을 열 때마다 실제 파일에서 지금 값을 읽는다(코드가 바뀌면 판도 따라옴). 못 읽으면 value.
- target.kind=task: 지시를 plop 일로 맡긴다(worker.capture). draft: 앱 원본처럼 한 곳만 고치는 원본이면
  작업실/drafts/ 에 고칠 거리로 적고 알림만 한다(앱 원본은 담당 스레드만 고친다, projects/hub-ios/CLAUDE.md).
- 판은 세 곳에서 온다: 안에 든 판(BUILTIN), data/playground/*.json(AI 가 만든 판), 작업실/playground/*.json(일하는 AI 가 둔 판).

주소
  GET  /playground                 판 목록(JSON)
  GET  /playground/page            판 목록 화면 + "무엇을 만지고 싶은지" 적어 새 판 만들기
  GET  /playground/b/<name>        한 판 화면(슬라이더·미리 보기·지시)
  GET  /playground/b/<name>/json   한 판 JSON(지금 값 읽은 뒤)
  POST /playground/b/<name>/send   {"changes": {"id": 값}, "note": "덧붙일 말"} → 지시를 만들어 맡기거나 적어 둠
  POST /playground/make            {"about": "무엇을 만지고 싶은지"} → 뒤에서 AI 가 판을 만들고 카드로 알림
server.py 에는 install 한 줄만 붙인다(없거나 잘못돼도 plop 은 그대로 돈다).
"""
from __future__ import annotations
import html, json, os, re, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
NAME_RE = re.compile(r"^[a-z0-9][a-z0-9\-]{0,39}$")
MAX_CONTROLS = 40
MAX_HTML = 20000
_lock = threading.Lock()
_making = {}     # about → 시작 시각 (같은 부탁을 두 번 만들지 않게)


def _work_dir():
    try:
        import worker as W
        return W.WORK_DIR
    except Exception:
        return os.path.expanduser("~/Work")


def _lab():
    import config
    return os.path.join(_work_dir(), config.workshop())   # vault-1210 작업실 이름은 설정에서


def _data():
    return os.path.join(os.environ.get("HUB_DATA") or os.path.join(HERE, "data"), "playground")


# ------------------------------------------------------------ 안에 든 판: plop 아이폰 화면(PlopKit K.*)
KIT = "projects/hub-ios/AppShared/Native/Rebuild/PlopKit.swift"


def _num(sym, ty="CGFloat"):
    return {"file": KIT, "re": r"static let %s: %s = ([0-9.]+)" % (sym, ty)}


def _spring(sym, part):
    return {"file": KIT, "re": r"static let %s = Animation\.spring\(response: ([0-9.]+), dampingFraction: ([0-9.]+)\)" % sym,
            "group": 1 if part == "r" else 2}


def _gray(sym):
    return {"file": KIT, "re": r"static let %s = kc\(0x([0-9A-Fa-f]{6})," % sym, "hex": True}


BUILTIN = {
    "plop-app": {
        "name": "plop-app", "title": "plop 아이폰 화면", "about": "판·줄·여백·움직임을 만져 보고 앱에 맡겨요.",
        "target": {"kind": "draft", "where": KIT, "project": "plop"},
        "preview": "plop-app",
        "controls": [
            {"id": "side", "label": "화면 옆 여백", "group": "자리", "type": "range", "min": 8, "max": 40, "step": 1, "value": 20, "unit": "pt", "code": "K.side", "read": _num("side")},
            {"id": "gap", "label": "묶음 사이", "group": "자리", "type": "range", "min": 8, "max": 56, "step": 1, "value": 28, "unit": "pt", "code": "K.gap", "read": _num("gap")},
            {"id": "pad", "label": "판 안쪽 여백", "group": "자리", "type": "range", "min": 8, "max": 32, "step": 1, "value": 18, "unit": "pt", "code": "K.pad", "read": _num("pad")},
            {"id": "radius", "label": "판 둥글기", "group": "자리", "type": "range", "min": 0, "max": 40, "step": 1, "value": 24, "unit": "pt", "code": "K.radius", "read": _num("radius")},
            {"id": "rowH", "label": "줄 높이", "group": "자리", "type": "range", "min": 40, "max": 80, "step": 1, "value": 60, "unit": "pt", "code": "K.rowH", "read": _num("rowH")},
            {"id": "head", "label": "머리줄 높이", "group": "자리", "type": "range", "min": 40, "max": 72, "step": 1, "value": 52, "unit": "pt", "code": "K.head", "read": _num("head")},
            {"id": "bg", "label": "바탕 밝기", "group": "먹과 종이", "type": "gray", "value": "F4F4F4", "code": "K.bg (밝은 화면)", "read": _gray("bg")},
            {"id": "card", "label": "판 밝기", "group": "먹과 종이", "type": "gray", "value": "FFFFFF", "code": "K.card (밝은 화면)", "read": _gray("card")},
            {"id": "ink", "label": "글자 먹", "group": "먹과 종이", "type": "gray", "value": "0B0B0B", "code": "K.ink (밝은 화면)", "read": _gray("ink")},
            {"id": "mute", "label": "흐린 글자", "group": "먹과 종이", "type": "gray", "value": "6B6B6B", "code": "K.mute (밝은 화면)", "read": _gray("mute")},
            {"id": "line", "label": "줄 사이 선", "group": "먹과 종이", "type": "gray", "value": "E6E6E6", "code": "K.line (밝은 화면)", "read": _gray("line")},
            {"id": "springR", "label": "기본 움직임 빠르기", "group": "움직임", "type": "range", "min": 0.15, "max": 0.9, "step": 0.01, "value": 0.38, "unit": "초", "code": "K.spring response", "read": _spring("spring", "r")},
            {"id": "springD", "label": "기본 움직임 출렁임 줄이기", "group": "움직임", "type": "range", "min": 0.3, "max": 1.0, "step": 0.01, "value": 0.74, "unit": "", "code": "K.spring dampingFraction", "read": _spring("spring", "d")},
            {"id": "bounceR", "label": "누를 때 되튐 빠르기", "group": "움직임", "type": "range", "min": 0.15, "max": 0.9, "step": 0.01, "value": 0.34, "unit": "초", "code": "K.bounce response", "read": _spring("bounce", "r")},
            {"id": "bounceD", "label": "누를 때 되튐 출렁임 줄이기", "group": "움직임", "type": "range", "min": 0.3, "max": 1.0, "step": 0.01, "value": 0.52, "unit": "", "code": "K.bounce dampingFraction", "read": _spring("bounce", "d")},
            {"id": "riseR", "label": "나타날 때 빠르기", "group": "움직임", "type": "range", "min": 0.15, "max": 1.2, "step": 0.01, "value": 0.55, "unit": "초", "code": "K.rise response", "read": _spring("rise", "r")},
            {"id": "riseD", "label": "나타날 때 출렁임 줄이기", "group": "움직임", "type": "range", "min": 0.3, "max": 1.0, "step": 0.01, "value": 0.8, "unit": "", "code": "K.rise dampingFraction", "read": _spring("rise", "d")},
        ],
    },
}


# ------------------------------------------------------------ 판 고르기·다듬기
def _slug(s):
    s = re.sub(r"[^a-z0-9]+", "-", str(s or "").lower()).strip("-")[:40]
    return s or "board-%d" % int(time.time())


def _inside(path, base):
    p, b = os.path.realpath(path), os.path.realpath(base)
    return p == b or p.startswith(b + os.sep)


def clean_board(b, name=None):
    """밖에서 온 판(AI 가 만든 것 포함)을 믿을 수 있는 모양으로. 잘못된 칸은 버리고, 쓸 칸이 없으면 None."""
    if not isinstance(b, dict):
        return None
    name = name or _slug(b.get("name") or b.get("title"))
    if not NAME_RE.match(name):
        return None
    t = b.get("target") if isinstance(b.get("target"), dict) else {}
    where = str(t.get("where") or "")[:300]
    kind = t.get("kind") if t.get("kind") in ("task", "draft") else "task"
    if "projects/hub-ios" in where:      # 앱 원본은 한 스레드만 고친다
        kind = "draft"
    out = {"name": name, "title": str(b.get("title") or name)[:60], "about": str(b.get("about") or "")[:200],
           "target": {"kind": kind, "where": where, "project": str(t.get("project") or "")[:40]}, "controls": []}
    pv = b.get("preview")
    if isinstance(pv, str) and pv in PREVIEWS:
        out["preview"] = pv
    elif isinstance(pv, dict):
        out["preview"] = {"html": str(pv.get("html") or "")[:MAX_HTML], "css": str(pv.get("css") or "")[:MAX_HTML]}
    else:
        out["preview"] = {"html": "", "css": ""}
    seen = set()
    for c in (b.get("controls") or [])[:MAX_CONTROLS]:
        if not isinstance(c, dict):
            continue
        cid = str(c.get("id") or "")
        if not re.match(r"^[A-Za-z][A-Za-z0-9_]{0,29}$", cid):   # CSS 변수 이름이 되므로 모양이 다르면 버린다
            continue
        ty = c.get("type") if c.get("type") in ("range", "gray", "select", "toggle") else None
        if not cid or cid in seen or not ty:
            continue
        seen.add(cid)
        x = {"id": cid, "label": str(c.get("label") or cid)[:40], "group": str(c.get("group") or "")[:20], "type": ty,
             "code": str(c.get("code") or "")[:80], "unit": str(c.get("unit") or "")[:8]}
        try:
            if ty == "range":
                x["min"], x["max"] = float(c.get("min", 0)), float(c.get("max", 100))
                x["step"] = float(c.get("step") or 1)
                if not (x["max"] > x["min"] and x["step"] > 0):
                    continue
                x["value"] = min(x["max"], max(x["min"], float(c.get("value", x["min"]))))
            elif ty == "gray":
                v = re.sub(r"[^0-9A-Fa-f]", "", str(c.get("value") or "808080"))
                x["value"] = (v * 3)[:6].upper() if len(v) == 2 else (v[:6].upper() if len(v) >= 6 else "808080")
            elif ty == "select":
                opts = [str(o)[:30] for o in (c.get("options") or [])][:12]
                if len(opts) < 2:
                    continue
                x["options"] = opts
                x["value"] = str(c.get("value")) if str(c.get("value")) in opts else opts[0]
            else:
                x["value"] = bool(c.get("value"))
        except (TypeError, ValueError):
            continue
        rd = c.get("read")
        if isinstance(rd, dict) and rd.get("file") and rd.get("re"):
            x["read"] = {"file": str(rd["file"])[:300], "re": str(rd["re"])[:300], "group": int(rd.get("group") or 1), "hex": bool(rd.get("hex"))}
        out["controls"].append(x)
    return out if out["controls"] else None


def _read_now(board):
    """read 가 있는 칸은 실제 파일에서 지금 값을 읽는다. 작업실 밖·비밀 파일은 읽지 않는다."""
    lab = _lab()
    cache = {}
    for c in board["controls"]:
        rd = c.get("read")
        if not rd:
            continue
        p = os.path.join(lab, rd["file"])
        if not _inside(p, lab) or re.search(r"(^|/)\.(env|ssh|git)(/|$)|secret|token|\.key$|\.pem$", rd["file"], re.I):
            continue
        try:
            if p not in cache:
                with open(p, encoding="utf-8", errors="replace") as f:
                    cache[p] = f.read(800000)
            m = re.search(rd["re"], cache[p])
            if not m:
                continue
            v = m.group(rd.get("group") or 1)
            if c["type"] == "gray" or rd.get("hex"):
                c["value"] = v.upper()[:6]
            elif c["type"] == "range":
                c["value"] = float(v)
            else:
                c["value"] = v
            c["now"] = True
        except (OSError, re.error, IndexError, ValueError):
            continue
    return board


def boards():
    """이름 → 판. 안에 든 판, AI 가 만든 판(data), 일하는 AI 가 둔 판(작업실/playground) 차례로."""
    out = {k: json.loads(json.dumps(v)) for k, v in BUILTIN.items()}
    for d in (_data(), os.path.join(_lab(), "playground")):
        try:
            names = sorted(os.listdir(d))
        except OSError:
            continue
        for fn in names:
            if not fn.endswith(".json"):
                continue
            try:
                with open(os.path.join(d, fn), encoding="utf-8") as f:
                    b = clean_board(json.load(f), _slug(fn[:-5]))
            except (OSError, ValueError):
                continue
            if b and b["name"] not in BUILTIN:
                out[b["name"]] = b
    return out


def board(name):
    b = boards().get(name)
    return _read_now(b) if b else None


def save_board(b):
    os.makedirs(_data(), exist_ok=True)
    p = os.path.join(_data(), b["name"] + ".json")
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(b, f, ensure_ascii=False, indent=1)
    os.replace(tmp, p)


# ------------------------------------------------------------ 지시 만들기
def _fmt(c, v):
    if c["type"] == "range":
        step = c.get("step") or 1
        nd = 0 if float(step).is_integer() else min(3, len(str(step).split(".")[1]))
        return ("%." + str(nd) + "f") % float(v) + (c.get("unit") and (" " + c["unit"]) or "")
    if c["type"] == "gray":
        return "#" + str(v).upper()
    if c["type"] == "toggle":
        return "켬" if v else "끔"
    return str(v)


def changes_of(b, raw):
    """화면이 보낸 {id: 값} 에서 실제로 바뀐 것만, 판의 범위 안으로 맞춰서."""
    out = []
    if not isinstance(raw, dict):
        return out
    for c in b["controls"]:
        if c["id"] not in raw:
            continue
        v = raw[c["id"]]
        try:
            if c["type"] == "range":
                v = min(c["max"], max(c["min"], float(v)))
                if abs(v - float(c["value"])) < (c.get("step") or 1) / 2:
                    continue
            elif c["type"] == "gray":
                v = re.sub(r"[^0-9A-Fa-f]", "", str(v))[:6].upper()
                if len(v) != 6 or v == str(c["value"]).upper():
                    continue
            elif c["type"] == "select":
                v = str(v)
                if v not in c["options"] or v == c["value"]:
                    continue
            else:
                v = bool(v)
                if v == bool(c["value"]):
                    continue
        except (TypeError, ValueError):
            continue
        out.append((c, c["value"], v))
    return out


def _nm(t):
    """이름 뒤에 조사를 붙일 때: 끝이 영문·숫자면 한 칸 띄움(앱 kName 과 같음)."""
    t = str(t or "")
    return t + " " if t[-1:].isascii() and t[-1:].isalnum() else t


def instruction(b, ch, note="", one_line=False):
    """one_line: plop 일로 맡길 때. 빠른 나누기(rules.split)가 줄마다 일을 가르므로 한 문장으로 쓴다."""
    t = b["target"]
    items = ["%s%s %s → %s" % (c["label"], " (%s)" % c["code"] if c.get("code") else "", _fmt(c, old), _fmt(c, new)) for c, old, new in ch]
    if one_line:
        s = "[만져서 고치기] %s의 값을 직접 만져 정했으니 이대로 바꿔 줘: %s" % (_nm(b["title"]), " · ".join(items) or "값은 그대로")
        if note:
            s += " (덧붙인 말: %s)" % note
        if t.get("where"):
            s += " (고칠 곳: %s)" % t["where"]
        return s + " 적은 값만 바꾸고 다른 것은 그대로 둔 채 실제 화면에서 겹치거나 잘리는 곳이 없는지도 확인해 줘."
    lines = ["[만져서 고치기] %s의 값을 직접 만져서 정했어요. 아래 값으로 바꿔 줘." % _nm(b["title"])]
    lines += ["- " + x for x in items]
    if note:
        lines.append("덧붙인 말: " + note)
    if t.get("where"):
        lines.append("고칠 곳: " + t["where"])
    lines.append("적은 값만 바꾸고 다른 것은 그대로 둬. 바꾼 뒤 실제 화면에서 겹치거나 잘리는 곳이 없는지 확인해.")
    return "\n".join(lines)


def send(store, worker, name, raw, note=""):
    b = board(name)
    if not b:
        return {"ok": False, "say": "그 판은 없어요."}
    note = " ".join(str(note or "").split())[:300]
    ch = changes_of(b, raw)
    if not ch and not note:
        return {"ok": False, "say": "바꾼 값이 없어요."}
    text = instruction(b, ch, note)
    if b["target"]["kind"] == "draft":
        d = os.path.join(_lab(), "drafts")
        os.makedirs(d, exist_ok=True)
        fn = "만져서고치기-%s-%s.md" % (time.strftime("%Y%m%d-%H%M%S"), b["name"])
        with open(os.path.join(d, fn), "w", encoding="utf-8") as f:
            f.write(text + "\n")
        say = "앱 원본은 담당이 한 곳에서만 고쳐서, 고칠 거리로 적어 두었어요(%d곳). 다음 판에 들어가요." % len(ch)
        try:
            store.msg_send("plop", "%s\n\n%s" % (say, text), label="플롭", level=5, quiet=True)
        except Exception:
            pass
        return {"ok": True, "say": say, "text": text, "draft": "drafts/" + fn, "n": len(ch)}
    jobs = []
    text = instruction(b, ch, note, one_line=True)
    try:
        out = worker.capture(text, "hub", "task")
        if isinstance(out, dict):
            jobs = [p["id"] for p in out.get("parts") or [] if isinstance(p, dict) and isinstance(p.get("id"), int)]
    except Exception as e:
        sys.stderr.write("[hub] playground send: %s\n" % type(e).__name__)
        return {"ok": False, "say": "맡기지 못했어요. 잠시 뒤 다시 눌러 주세요.", "text": text}
    return {"ok": True, "say": "맡겼어요. 바꾼 값 %d곳." % len(ch), "text": text, "jobs": jobs, "n": len(ch)}


# ------------------------------------------------------------ AI 가 판 만들기
MAKE_SYSTEM = ("너는 plop 의 '만져서 고치기' 판을 만든다. 사람이 말로 설명하기 어려운 화면 값을 슬라이더로 만질 수 있게, "
               "실제 파일을 읽고 지금 값과 그 값이 있는 자리를 찾아 JSON 하나만 쓴다. 설명·코드 울타리 없이 JSON 만.")
MAKE_PROMPT = """사람이 만지고 싶어 하는 것: {about}

할 일
1. ~/plop/작업실 안에서 그 화면·기능의 실제 파일을 찾아 읽는다(읽기만).
2. 사람이 보며 정하고 싶을 값을 4~16개 고른다: 간격·크기·둥글기·글자 크기·굵기·밝기(무채색)·움직임 길이·출렁임 같은 것.
3. 아래 모양 JSON 하나로 답한다.

{{"title": "판 이름(짧게)", "about": "한 줄",
  "target": {{"kind": "task", "where": "고칠 파일 경로(작업실 기준)", "project": "프로젝트 이름"}},
  "preview": {{"html": "그 화면을 닮은 작은 HTML(스크립트 없이)", "css": "var(--아이디) 로 값을 쓰는 CSS"}},
  "controls": [{{"id": "영문아이디", "label": "한국어 이름", "group": "묶음", "type": "range", "min": 0, "max": 40, "step": 1,
                 "value": 지금값, "unit": "px", "code": "코드 속 이름",
                 "read": {{"file": "작업실 기준 경로", "re": "지금 값을 첫 묶음으로 잡는 정규식"}}}}]}}

지킬 것
- type 은 range(숫자), gray(무채색 밝기, value 는 "F4F4F4" 같은 6자리), select(options 목록), toggle(켬·끔) 넷뿐.
- value 는 파일에 지금 들어 있는 값. read.re 는 그 파일에서 딱 그 값을 잡아야 한다(확인하고 쓸 것).
- 미리 보기 CSS 에서 range 값은 calc(var(--아이디) * 1px) 처럼 단위를 붙여 쓴다(변수에는 숫자만 들어감). gray 는 var(--아이디) 가 #F4F4F4 꼴.
- 색은 무채색만, 이모지 금지, 스크립트 금지.
- projects/hub-ios(앱 원본)의 값이면 target.kind 는 "draft".
"""


def _ask_ai(worker, store, prompt):
    fake = os.environ.get("HUB_PLAYGROUND_FAKE")
    if fake:
        with open(fake, encoding="utf-8") as f:
            return f.read(), "시험"
    import suggest
    return suggest._ask(worker, store, prompt, system=MAKE_SYSTEM)


def _json_in(text):
    s = str(text or "")
    a, z = s.find("{"), s.rfind("}")
    if a < 0 or z <= a:
        return None
    try:
        return json.loads(s[a:z + 1])
    except ValueError:
        return None


def make(store, worker, about):
    about = " ".join(str(about or "").split())[:300]
    if len(about) < 2:
        return {"ok": False, "say": "무엇을 만지고 싶은지 적어 주세요."}
    with _lock:
        if about in _making and time.time() - _making[about] < 900:
            return {"ok": True, "busy": True, "say": "만드는 중이에요."}
        _making[about] = time.time()

    def run():
        try:
            text, who = _ask_ai(worker, store, MAKE_PROMPT.format(about=about))
            b = clean_board(_json_in(text)) if text else None
            if not b:
                store.msg_send("plop", "'%s' 판을 만들지 못했어요. %s" % (about[:40], who if not text else "값을 찾지 못했어요."),
                               label="플롭", level=5, quiet=True)
                return
            base, i = b["name"], 2
            while b["name"] in BUILTIN or os.path.exists(os.path.join(_data(), b["name"] + ".json")):
                b["name"] = "%s-%d" % (base[:36], i)
                i += 1
            b["about"] = b["about"] or about
            save_board(b)
            card = {"v": 1, "title": "만져서 고치기 판을 만들었어요", "sub": b["title"][:60],
                    "note": "%d가지 값을 만질 수 있어요." % len(b["controls"]),
                    "open": {"label": "판 열기", "path": "/playground/b/" + b["name"]}}
            try:
                import card as C
                card = C.clean_card(card) or card
            except Exception:
                pass
            store.msg_send("plop", "'%s' 판을 만들었어요. 값을 만진 뒤 '맡기기'를 누르면 그대로 고쳐요." % b["title"],
                           label="플롭", card=card, open="/playground/b/" + b["name"])
        except Exception as e:
            sys.stderr.write("[hub] playground make: %s\n" % type(e).__name__)
        finally:
            with _lock:
                _making.pop(about, None)

    threading.Thread(target=run, daemon=True).start()
    return {"ok": True, "busy": True, "say": "판을 만들고 있어요. 다 되면 알려 드려요."}


# ------------------------------------------------------------ 화면
CSP = ("default-src 'none'; style-src 'unsafe-inline' https://cdn.jsdelivr.net; font-src data: https://cdn.jsdelivr.net; "
       "script-src 'unsafe-inline'; connect-src 'self'; img-src data:; frame-src 'self' data: about:; child-src 'self' data: about:; "
       "base-uri 'none'; form-action 'none'; frame-ancestors 'self'")
FONT = "https://cdn.jsdelivr.net/gh/orioncactus/pretendard/dist/web/variable/pretendardvariable-dynamic-subset.min.css"

BASE_CSS = """
:root{--bg:#F4F4F4;--card:#FFF;--ink:#0B0B0B;--ink2:#3A3A3A;--mute:#6B6B6B;--mute2:#A6A6A6;--line:#E6E6E6;--fill:#EBEBEB}
@media (prefers-color-scheme:dark){:root{--bg:#000;--card:#141414;--ink:#F2F2F2;--ink2:#D0D0D0;--mute:#9C9C9C;--mute2:#5C5C5C;--line:#222;--fill:#1F1F1F}}
*{box-sizing:border-box;margin:0}
html{-webkit-text-size-adjust:100%}
body{background:var(--bg);color:var(--ink);font:15px/1.5 "Pretendard Variable",-apple-system,system-ui,sans-serif;letter-spacing:-.01em;padding:0 16px 120px;max-width:1080px;margin:0 auto}
h1{font-size:22px;font-weight:650;letter-spacing:-.02em;padding:22px 0 4px}
.sub{color:var(--mute);font-size:13px;margin-bottom:18px}
button{font:inherit;color:inherit;border:0;background:none;cursor:pointer}
.btn{height:40px;padding:0 16px;border-radius:20px;background:var(--fill);font-weight:550;font-size:14px;transition:transform .18s cubic-bezier(.32,.72,0,1),opacity .2s}
.btn:active{transform:scale(.96)}
.btn.ink{background:var(--ink);color:var(--bg)}
.btn[disabled]{opacity:.35;pointer-events:none}
input[type=text],textarea{font:inherit;color:var(--ink);background:var(--card);border:1px solid var(--line);border-radius:14px;padding:10px 14px;width:100%;outline:none}
textarea{resize:none;min-height:44px}
"""


def _page(title, body, extra_css="", script=""):
    e = html.escape
    return ("<!doctype html><html lang=ko><head><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1,viewport-fit=cover'>"
            "<meta name=color-scheme content='light dark'><title>%s</title><link rel=stylesheet href='%s'><style>%s%s</style></head>"
            "<body>%s<script>%s</script></body></html>") % (e(title), FONT, BASE_CSS, extra_css, body, script)


LIST_CSS = """
.row{display:flex;align-items:center;gap:12px;background:var(--card);border-radius:18px;padding:16px 18px;margin-bottom:8px;text-decoration:none;color:inherit;transition:transform .18s cubic-bezier(.32,.72,0,1)}
.row:active{transform:scale(.985)}
.row b{font-weight:600;display:block}.row span{color:var(--mute);font-size:13px}
.row i{margin-left:auto;color:var(--mute2);font-style:normal}
.make{display:flex;gap:8px;margin:22px 0 6px}.make input{flex:1}
.say{color:var(--mute);font-size:13px;min-height:20px}
"""


def list_page():
    e = html.escape
    rows = "".join("<a class=row href='/playground/b/%s'><div><b>%s</b><span>%s</span></div><i>›</i></a>"
                   % (e(b["name"]), e(b["title"]), e(b.get("about") or "%d가지 값" % len(b["controls"])))
                   for b in boards().values())
    body = ("<h1>만져서 고치기</h1><p class=sub>값을 직접 만지면 바꾼 것만 모아 고칠 지시로 맡겨요.</p>%s"
            "<div class=make><input id=about type=text placeholder='무엇을 만지고 싶은지 한 줄로' maxlength=300>"
            "<button class='btn ink' id=go>판 만들기</button></div><p class=say id=say></p>") % rows
    script = """
var go=document.getElementById('go'),ab=document.getElementById('about'),say=document.getElementById('say');
function make(){var t=ab.value.trim();if(t.length<2){ab.focus();return}go.disabled=true;
 fetch('/playground/make',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({about:t})})
 .then(function(r){return r.json()}).then(function(d){say.textContent=d.say||d.error||'';if(d.ok)ab.value=''})
 .catch(function(){say.textContent='보내지 못했어요.'}).then(function(){go.disabled=false})}
go.onclick=make;ab.onkeydown=function(e){if(e.key==='Enter'&&!e.isComposing)make()};
"""
    return _page("만져서 고치기", body, LIST_CSS, script)


BOARD_CSS = """
.wrap{display:grid;grid-template-columns:minmax(0,1fr) 380px;gap:20px;align-items:start}
@media (max-width:820px){.wrap{grid-template-columns:1fr}}
.pv{position:sticky;top:12px;display:flex;justify-content:center}
@media (max-width:820px){.pv{position:relative;top:0}}
.ctl{background:var(--card);border-radius:20px;padding:6px 18px 14px}
.grp{font-size:12px;color:var(--mute);font-weight:600;letter-spacing:.02em;padding:16px 0 4px}
.c{padding:9px 0;border-bottom:1px solid var(--line)}.c:last-child{border-bottom:0}
.c .t{display:flex;justify-content:space-between;align-items:baseline;gap:8px;font-size:14px}
.c .v{font-variant-numeric:tabular-nums;color:var(--ink2);font-size:13px;white-space:nowrap}
.c .v.ch{color:var(--ink);font-weight:650}
.c .v button{color:var(--mute);font-size:12px;margin-left:6px;text-decoration:underline;text-underline-offset:2px}
.c .k{color:var(--mute2);font-size:11px}
input[type=range]{-webkit-appearance:none;appearance:none;width:100%;height:28px;background:none;margin:2px 0 0}
input[type=range]::-webkit-slider-runnable-track{height:4px;border-radius:2px;background:var(--line)}
input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:22px;height:22px;border-radius:50%;background:#fff;margin-top:-9px;box-shadow:0 0 0 1px rgba(0,0,0,.08),0 2px 6px rgba(0,0,0,.18)}
input[type=range]::-moz-range-track{height:4px;border-radius:2px;background:var(--line)}
input[type=range]::-moz-range-thumb{width:22px;height:22px;border-radius:50%;background:#fff;border:0;box-shadow:0 0 0 1px rgba(0,0,0,.08),0 2px 6px rgba(0,0,0,.18)}
input.gray::-webkit-slider-runnable-track{background:linear-gradient(90deg,#000,#fff);box-shadow:inset 0 0 0 1px var(--line)}
select{font:inherit;color:var(--ink);background:var(--fill);border:0;border-radius:10px;padding:6px 10px;margin-top:4px}
.seg{display:inline-flex;background:var(--fill);border-radius:10px;padding:2px;margin-top:4px}.seg button{padding:4px 12px;border-radius:8px;font-size:13px}.seg button.on{background:var(--card);font-weight:600}
.out{position:fixed;left:0;right:0;bottom:0;background:var(--bg);border-top:1px solid var(--line);padding:10px 16px calc(10px + env(safe-area-inset-bottom))}
.out .in{max-width:1080px;margin:0 auto;display:flex;flex-direction:column;gap:8px}
.out pre{font:12px/1.55 ui-monospace,SFMono-Regular,Menlo,monospace;color:var(--ink2);white-space:pre-wrap;max-height:30vh;overflow:auto;display:none;background:var(--card);border-radius:12px;padding:10px 12px}
.out pre.on{display:block}
.n.tap{cursor:pointer;text-decoration:underline;text-underline-offset:3px}
@media (max-width:520px){.out pre.on{display:none}.out pre.on.open{display:block;max-height:40vh}}
.bar{display:flex;gap:8px;align-items:center}.bar textarea{flex:1}
.bar .n{font-size:13px;color:var(--mute);white-space:nowrap}
@media (max-width:520px){.phone{width:min(320px,100%)}.bar .n{font-size:12px}}
.say{font-size:13px;color:var(--mute);min-height:18px}
.phone{width:320px;height:640px;border-radius:44px;background:var(--pbg);overflow:hidden;position:relative;box-shadow:0 0 0 1px rgba(0,0,0,.06),0 12px 40px rgba(0,0,0,.12);color:var(--pink)}
iframe.pvf{width:100%;max-width:420px;height:560px;border:0;border-radius:20px;background:var(--card);box-shadow:0 0 0 1px var(--line)}
.motion{display:flex;gap:6px;justify-content:center;margin-top:10px}
.pvcol{display:flex;flex-direction:column;align-items:center}
"""

# 안에 든 미리 보기: plop 아이폰 화면을 닮은 한 장(4판 "먹과 종이"). 값은 --아이디 로 들어온다.
PREVIEW_PLOP = """
<div class=pvcol><div class=phone id=phone>
 <div style="height:calc(var(--head)*1px + 44px);display:flex;align-items:flex-end;padding:0 calc(var(--side)*1px) 10px;font-weight:650;font-size:17px">
  <span style="font-size:20px;letter-spacing:-.02em">오늘</span><span style="margin-left:auto;width:30px;height:30px;border-radius:50%;background:var(--pfill)"></span></div>
 <div style="padding:0 calc(var(--side)*1px)">
  <div style="font-size:12px;color:var(--pmute);font-weight:600;padding:calc(var(--gap)*1px - 18px) 4px 8px">하는 중</div>
  <div class=slab id=s1 style="background:var(--pcard);border-radius:calc(var(--radius)*1px);padding:0 calc(var(--pad)*1px)">
   <div class=r style="height:calc(var(--rowH)*1px);display:flex;align-items:center;gap:10px;border-bottom:1px solid var(--pline)"><i class=dot></i><span>수행평가 채점 기준 고치기</span><span style="margin-left:auto;color:var(--pmute);font-size:13px">2분</span></div>
   <div class=r style="height:calc(var(--rowH)*1px);display:flex;align-items:center;gap:10px"><i class=dot style="opacity:.35"></i><span>전시회 포스터 문구</span><span style="margin-left:auto;color:var(--pmute);font-size:13px">차례</span></div>
  </div>
  <div style="font-size:12px;color:var(--pmute);font-weight:600;padding:calc(var(--gap)*1px) 4px 8px">끝낸 일</div>
  <div class=slab id=s2 style="background:var(--pcard);border-radius:calc(var(--radius)*1px);padding:calc(var(--pad)*1px)">
   <div style="font-weight:600;margin-bottom:4px">학부모 상담 일정표</div>
   <div style="color:var(--pmute);font-size:13px;line-height:1.45">상담 신청 14명을 요일별로 나눠 표로 만들었어요.</div>
  </div>
 </div>
 <div style="position:absolute;left:calc(var(--side)*1px);right:calc(var(--side)*1px);bottom:22px;height:48px;border-radius:24px;background:var(--pcard);box-shadow:0 0 0 1px var(--pline);display:flex;align-items:center;padding:0 16px;color:var(--pmute);font-size:14px">plop 에게 맡기기</div>
</div>
<div class=motion><button class=btn id=mPress>누르기</button><button class=btn id=mRise>나타나기</button><button class=btn id=mOpen>창 밀려오기</button></div></div>
<style>.dot{width:8px;height:8px;border-radius:50%;background:var(--pink);display:inline-block}</style>
"""
PREVIEWS = {"plop-app": PREVIEW_PLOP}

BOARD_JS = r"""
var B=JSON.parse(document.getElementById('board').textContent), V={}, O={};
B.controls.forEach(function(c){V[c.id]=c.value;O[c.id]=c.value});
var ctl=document.getElementById('ctl'), pre=document.getElementById('pre'), cnt=document.getElementById('cnt'), send=document.getElementById('send'), say=document.getElementById('say'), note=document.getElementById('note');
function hx(n){n=Math.max(0,Math.min(255,Math.round(n)));return('0'+n.toString(16)).slice(-2).toUpperCase()}
function g2l(h){return Math.round(parseInt(String(h).slice(0,2),16)/2.55)}
function l2g(l){var x=hx(l*2.55);return x+x+x}
function dec(c){var s=String(c.step||1);return s.indexOf('.')<0?0:Math.min(3,s.split('.')[1].length)}
function fmt(c,v){if(c.type==='range')return Number(v).toFixed(dec(c))+(c.unit?' '+c.unit:'');if(c.type==='gray')return'#'+v;if(c.type==='toggle')return v?'켬':'끔';return String(v)}
function changed(c){var a=V[c.id],b=O[c.id];if(c.type==='range')return Math.abs(a-b)>=(c.step||1)/2;return String(a)!==String(b)}
var lastG='';
B.controls.forEach(function(c){
 if(c.group!==lastG){lastG=c.group;if(c.group){var g=document.createElement('div');g.className='grp';g.textContent=c.group;ctl.appendChild(g)}}
 var d=document.createElement('div');d.className='c';
 var t=document.createElement('div');t.className='t';var l=document.createElement('span');l.textContent=c.label;var v=document.createElement('span');v.className='v';t.appendChild(l);t.appendChild(v);d.appendChild(t);
 var inp;
 if(c.type==='range'||c.type==='gray'){inp=document.createElement('input');inp.type='range';
  if(c.type==='range'){inp.min=c.min;inp.max=c.max;inp.step=c.step;inp.value=c.value}else{inp.min=0;inp.max=100;inp.step=1;inp.value=g2l(c.value);inp.className='gray'}
  inp.oninput=function(){V[c.id]=c.type==='range'?Number(inp.value):l2g(Number(inp.value));upd()};d.appendChild(inp)}
 else if(c.type==='select'){inp=document.createElement('select');c.options.forEach(function(o){var op=document.createElement('option');op.textContent=o;op.value=o;inp.appendChild(op)});inp.value=c.value;inp.onchange=function(){V[c.id]=inp.value;upd()};d.appendChild(inp)}
 else{inp=document.createElement('div');inp.className='seg';['끔','켬'].forEach(function(n,i){var b=document.createElement('button');b.textContent=n;b.onclick=function(){V[c.id]=!!i;upd()};inp.appendChild(b)});d.appendChild(inp)}
 if(c.code){var k=document.createElement('div');k.className='k';k.textContent=c.code;d.appendChild(k)}
 c._v=v;c._i=inp;ctl.appendChild(d)});
function reset(c){V[c.id]=O[c.id];if(c.type==='range')c._i.value=O[c.id];else if(c.type==='gray')c._i.value=g2l(O[c.id]);else if(c.type==='select')c._i.value=O[c.id];upd()}
function lines(){var out=[];B.controls.forEach(function(c){if(changed(c))out.push('- '+c.label+(c.code?' ('+c.code+')':'')+': '+fmt(c,O[c.id])+' → '+fmt(c,V[c.id]))});return out}
var raf=0, open=false;
cnt.onclick=function(){open=!open;upd()};
function upd(){var ls=lines(), n=ls.length;
 B.controls.forEach(function(c){var ch=changed(c);c._v.className='v'+(ch?' ch':'');c._v.textContent=(ch?fmt(c,O[c.id])+' → ':'')+fmt(c,V[c.id]);
  if(ch){var r=document.createElement('button');r.textContent='되돌리기';r.onclick=function(){reset(c)};c._v.appendChild(r)}
  if(c.type==='toggle')[].forEach.call(c._i.children,function(b,i){b.className=(!!i===!!V[c.id])?'on':''})});
 var nt=note.value.trim();
 pre.textContent=n||nt?['[만져서 고치기] '+B.title+'의 값을 직접 만져서 정했어요. 아래 값으로 바꿔 줘.'].concat(ls,nt?['덧붙인 말: '+nt]:[],B.target.where?['고칠 곳: '+B.target.where]:[]).join('\n'):'';
 pre.className=(n||nt?'on':'')+(open?' open':'');cnt.textContent=n?'바꾼 값 '+n+'곳':(nt?'지시 보기':'값을 만져 보세요');cnt.className='n'+(n||nt?' tap':'');send.disabled=!(n||nt);
 if(!raf)raf=requestAnimationFrame(function(){raf=0;paint()})}
function cssVars(){var s='';B.controls.forEach(function(c){var v=V[c.id];s+='--'+c.id+':'+(c.type==='gray'?'#'+v:c.type==='toggle'?(v?1:0):c.type==='select'?JSON.stringify(String(v)):v)+';'});return s}
var frame=document.getElementById('pvf');
function paint(){
 if(B.preview==='plop-app'){var ph=document.getElementById('phone');if(!ph)return;
  ph.style.cssText=cssVars()+'--pbg:#'+V.bg+';--pcard:#'+V.card+';--pink:#'+V.ink+';--pmute:#'+V.mute+';--pline:#'+V.line+';--pfill:#'+V.line;return}
 if(frame){var p=B.preview||{};frame.srcdoc='<!doctype html><meta charset=utf-8><style>:root{'+cssVars()+'}body{margin:0;font:15px/1.5 -apple-system,system-ui,sans-serif}'+(p.css||'').replace(/<\/style/gi,'')+'</style>'+(p.html||'<p style="padding:20px;color:#888">미리 보기가 없는 판이에요.</p>')}}
note.oninput=upd;
send.onclick=function(){send.disabled=true;say.textContent='보내는 중…';
 var ch={};B.controls.forEach(function(c){if(changed(c))ch[c.id]=V[c.id]});
 fetch('/playground/b/'+B.name+'/send',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({changes:ch,note:note.value.trim()})})
 .then(function(r){return r.json()}).then(function(d){say.textContent=d.say||d.error||'';if(d.ok){B.controls.forEach(function(c){O[c.id]=V[c.id]});note.value='';upd()}else send.disabled=false})
 .catch(function(){say.textContent='보내지 못했어요.';send.disabled=false})};
// 움직임 미리 보기: SwiftUI spring(response, dampingFraction) 을 그대로 흉내(ω=2π/response, ζ=dampingFraction)
function spring(el,from,to,R,D,prop){var w=2*Math.PI/R,z=D,t0=performance.now(),x0=from-to;
 (function f(now){var t=(now-t0)/1000,x;if(z<1){var wd=w*Math.sqrt(1-z*z);x=Math.exp(-z*w*t)*(x0*Math.cos(wd*t)+(z*w*x0/wd)*Math.sin(wd*t))}else{x=(x0+w*x0*t)*Math.exp(-w*t)}
  prop(to+x);if(t<R*4)requestAnimationFrame(f);else prop(to)})(t0)}
function wire(){var s1=document.getElementById('s1'),s2=document.getElementById('s2'),ph=document.getElementById('phone');if(!s1)return;
 document.getElementById('mPress').onclick=function(){spring(s1,0.94,1,V.bounceR,V.bounceD,function(v){s1.style.transform='scale('+v+')'})};
 document.getElementById('mRise').onclick=function(){spring(s2,40,0,V.riseR,V.riseD,function(v){s2.style.transform='translateY('+v+'px)';s2.style.opacity=Math.max(0,Math.min(1,1-v/40))})};
 document.getElementById('mOpen').onclick=function(){var sh=document.createElement('div');sh.style.cssText='position:absolute;inset:0;background:#'+V.bg+';box-shadow:-8px 0 30px rgba(0,0,0,.12)';ph.appendChild(sh);
  spring(sh,320,0,V.springR,V.springD,function(v){sh.style.transform='translateX('+v+'px)'});setTimeout(function(){spring(sh,0,320,V.springR,1,function(v){sh.style.transform='translateX('+v+'px)'});setTimeout(function(){sh.remove()},V.springR*1500)},900)}}
wire();upd();paint();
"""


def board_page(b):
    e = html.escape
    pv = b.get("preview")
    if isinstance(pv, str) and pv in PREVIEWS:
        pv_html = PREVIEWS[pv]
    else:
        pv_html = "<iframe class=pvf id=pvf sandbox title='미리 보기'></iframe>"
    pub = {k: v for k, v in b.items()}
    pub["controls"] = [{k: v for k, v in c.items() if k != "read"} for c in b["controls"]]
    data = json.dumps(pub, ensure_ascii=False).replace("<", "\\u003c")
    kind = "앱 원본 담당에게 고칠 거리로 넘겨요." if b["target"]["kind"] == "draft" else "plop 이 바로 고쳐요."
    body = ("<h1>%s</h1><p class=sub>%s %s</p><div class=wrap><div class=pv>%s</div><div class=ctl id=ctl></div></div>"
            "<div class=out><div class=in><pre id=pre></pre><div class=bar><textarea id=note rows=1 maxlength=300 placeholder='덧붙일 말(없어도 돼요)'></textarea>"
            "<span class=n id=cnt role=button></span><button class='btn ink' id=send disabled>맡기기</button></div><p class=say id=say></p></div></div>"
            "<script type=application/json id=board>%s</script>") % (e(b["title"]), e(b.get("about") or ""), e(kind), pv_html, data)
    return _page(b["title"], body, BOARD_CSS, BOARD_JS)


# ------------------------------------------------------------ 붙이기
def _send_html(h, text):
    raw = text.encode("utf-8")
    h.send_response(200)
    h.send_header("Content-Type", "text/html; charset=utf-8")
    h.send_header("Content-Length", str(len(raw)))
    h.send_header("Cache-Control", "no-store")
    h.send_header("Content-Security-Policy", CSP)
    h.send_header("X-Content-Type-Options", "nosniff")
    h.send_header("Referrer-Policy", "no-referrer")
    h.end_headers()
    h.wfile.write(raw)


def install(store, worker, routes, bad):
    def r_list(h, qs):
        return {"boards": [{"name": b["name"], "title": b["title"], "about": b.get("about") or "", "n": len(b["controls"]),
                            "kind": b["target"]["kind"], "path": "/playground/b/" + b["name"]} for b in boards().values()],
                "busy": bool(_making)}

    def r_page(h, qs):
        _send_html(h, list_page())

    def r_board(h, qs, name):
        b = board(name)
        if not b:
            raise bad(404, "그 판은 없어요.")
        _send_html(h, board_page(b))

    def r_board_json(h, qs, name):
        b = board(name)
        if not b:
            raise bad(404, "그 판은 없어요.")
        return b

    def r_send(h, qs, name):
        d = h.body()
        out = send(store, worker, name, d.get("changes") or {}, d.get("note") or "")
        if not out.get("ok") and out.get("say") == "그 판은 없어요.":
            raise bad(404, out["say"])
        return out

    def r_make(h, qs):
        d = h.body()
        return make(store, worker, d.get("about"))

    routes.append((r"/playground", "GET", r_list))
    routes.append((r"/playground/page", "GET", r_page))
    routes.append((r"/playground/b/([a-z0-9][a-z0-9\-]{0,39})", "GET", r_board))
    routes.append((r"/playground/b/([a-z0-9][a-z0-9\-]{0,39})/json", "GET", r_board_json))
    routes.append((r"/playground/b/([a-z0-9][a-z0-9\-]{0,39})/send", "POST", r_send))
    routes.append((r"/playground/make", "POST", r_make))
