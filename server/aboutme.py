# -*- coding: utf-8 -*-
"""나를 기억하기: 한 번 말해 준 기준·사정·답하는 방식을 적어 두고, 답하고 일할 때 AI 에게 함께 건넨다.

- 넣기: "기억해 줘: 날씨는 서울 기준" 은 AI 를 거치지 않고 바로 적는다(0초). "앞으로 답은 짧게 해 줘"처럼 말하거나 대화에서 계속 쓰일 사정을 알려 주면
        답하는 AI 가 답 끝에 `[기억] 한 문장` 을 적고, 플롭이 그 줄을 떼어 적어 둔다.
- 빼기: "방금 거 잊어 줘", "기억한 거 다 지워 줘"는 바로, "…는 잊어 줘"는 답하는 AI 가 `[기억 3] 지우기` 로. 지운 것은 7일 동안 되돌릴 수 있다("기억 되돌려 줘").
  쓸 AI 가 모두 쉬고 있으면 넣기도 빼기도 낱말만 보고 한다(command).
- 보기: "뭘 기억하고 있어?" 또는 GET /me (설정 화면).
- 쓰기: 바로 답하기의 지시문과 일 처리의 주문에 `[기억해 둔 것]` 덩어리로 들어간다(context()).
- 적지 않는 것: 비밀번호·열쇠·주민번호·카드번호처럼 보이는 것, 학번. 설정 `me.block` 에 정규식을 더 적을 수 있다.

저장은 plop 의 작은 값 자리(store.get/set 의 "me")에 한다. 특정 사람의 이름이나 폴더는 코드에 없다.
설정(`data/config.json` 의 "me"): {"on": true, "learn": "auto"|"ask"|"off", "max": 60}
  learn  auto: AI 가 알아챈 것도 바로 적고 답 끝에 알린다(기본) · ask: 적을지 먼저 물어본다 · off: 직접 말한 것만
"""
from __future__ import annotations
import oops  # c1-1210
import re, threading, time

import config
import plain
import sys

KEY = "me"
KINDS = {"base": "기준", "tone": "답하는 방식", "place": "자리", "me": "나에 대해", "etc": "그 밖"}
SRCS = {"said": "직접 말함", "noticed": "대화에서 알아챔", "screen": "설정에서 적음", "sheet": "한 장에서 고침"}
MAX_TEXT = 200
TRASH_KEEP = 7 * 86400
MARK = "[기억"   # 답하는 AI 가 적는 표시: `[기억] 문장` 또는 `[기억 3] 문장`(3번을 바꿈)
_lock = threading.RLock()


def settings():
    m = config.get().get("me")
    m = m if isinstance(m, dict) else {}
    try:
        mx = max(5, min(200, int(m.get("max") or 60)))
    except (TypeError, ValueError):
        mx = 60
    return {"on": m.get("on") is not False, "learn": m.get("learn") if m.get("learn") in ("auto", "ask", "off") else "auto", "max": mx}


# ------------------------------------------------------------ 저장
def _load(store):
    d = store.get(KEY) or {}
    d.setdefault("seq", 0)
    for k in ("items", "trash", "maybe"):
        if not isinstance(d.get(k), list):
            d[k] = []
    now = time.time()
    d["trash"] = [t for t in d["trash"] if now - (t.get("gone") or 0) < TRASH_KEEP]
    try:   # memsheet-1210 원본은 data/memory/나.md. 사람이 고쳤으면 받아들이고, 없으면 만든다
        import memsheet
        memsheet.sync_me(store, d)
    except Exception as e:
        sys.stderr.write("[plop] memsheet sync: %s\n" % type(e).__name__)
    return d


def _save(store, d):
    try:   # memsheet-1210 저장할 때마다 나.md 를 다시 쓴다
        import memsheet
        memsheet.write_me(d)
    except Exception as e:
        sys.stderr.write("[plop] memsheet write: %s\n" % type(e).__name__)
    store.set(KEY, d)
    with oops.quiet():
        store.changed()


def _public(it):
    out = {"id": it["id"], "text": it["text"], "kind": it.get("kind") or "etc", "kind_label": KINDS.get(it.get("kind"), KINDS["etc"]),
           "src": it.get("src") or "said", "src_label": SRCS.get(it.get("src"), SRCS["said"]),
           "day": time.strftime("%Y-%m-%d", time.localtime(it.get("at") or 0))}
    if it.get("pin"):
        out["pin"] = True
    if it.get("last"):
        out["last_day"] = time.strftime("%Y-%m-%d", time.localtime(it["last"]))
    return out


def listing(store):
    """설정 화면용: 기억한 것 전부(새것부터), 물어볼 것, 되돌릴 수 있는 것의 수."""
    with _lock:
        d = _load(store)
    s = settings()
    items = sorted(d["items"], key=lambda i: (not i.get("pin"), -(i.get("at") or 0)))
    return {"on": s["on"], "learn": s["learn"], "max": s["max"], "items": [_public(i) for i in items],
            "maybe": [{"id": m["id"], "text": m["text"]} for m in d["maybe"]], "undo": len([t for t in d["trash"] if t.get("by") == "forget"]),
            "kinds": [{"id": k, "label": v} for k, v in KINDS.items()],
            "sheet": {"id": "me", "skipped": list(d.get("sheet_skipped") or [])[:10]}}   # memsheet-1210 한 장(GET /memory/me)


def brief(store):
    """state 에 넣을 짧은 것: 몇 개를 기억하는지, 물어볼 것이 있는지."""
    with _lock:
        d = _load(store)
    return {"n": len(d["items"]), "maybe": len(d["maybe"]), "on": settings()["on"]}


# ------------------------------------------------------------ 글 살피기
_SECRET = re.compile(r"비밀\s*번호|비번|암호|패스\s*워드|password|passwd|토큰|token|api[\s_-]*key|secret|시크릿|주민\s*(등록)?\s*번호|카드\s*번호|계좌\s*번호|"
                     r"인증\s*(번호|코드)|\botp\b|\b\d{6}\s*-\s*\d{7}\b|\b(?:\d[ -]?){13,19}\b|[A-Za-z0-9_\-]{32,}|학번|\b[1-3]\d{4}\s+[가-힣]{2,4}\b", re.I)
_K_TONE = re.compile(r"말투|존댓말|반말|짧게|길게|간단히|간결|자세히|이모지|(?<![가-힣])표로|목록으로|답(은|할\s*때|변)|불러|호칭|요약(은|할\s*때)|출처|한국어로|영어로|글머리|번호를\s*매")
_K_PLACE = re.compile(r"(~|/Users/|/Volumes/)\S+|폴더|디렉터리|(에|에다)\s*(있|저장|둬|두|넣|모아)|바탕\s*화면|다운로드")
_K_BASE = re.compile(r"기준|단위|기본(은|으로|값)|시간대|통화|원화|달러|섭씨|화씨|(로|으로)\s*(계산|환산|맞춰|잡아)")
_K_ME = re.compile(r"^(나는|난|내|내가|저는|전|제|제가|우리)\s|(이야|야|입니다|이에요|예요|이다|임)[\s.!~]*$")


def kind_of(text):
    t = text.strip()
    if _K_PLACE.search(t):
        return "place"
    if _K_BASE.search(t):
        return "base"
    if _K_TONE.search(t):
        return "tone"
    if _K_ME.search(t):
        return "me"
    return "etc"


def clean(text):
    t = re.sub(r"\s+", " ", str(text or "")).strip(" \t-·•\"'“”‘’")
    return t.strip()


def refuse(text):
    """적으면 안 되는 글이면 까닭을 돌려준다."""
    t = clean(text)
    if len(t) < 2:
        return "기억할 말이 비어 있어요."
    if len(t) > MAX_TEXT:
        return "기억할 말은 %d자까지예요. 한 문장으로 줄여 주세요." % MAX_TEXT
    extra = [p for p in (config.get().get("me") or {}).get("block") or [] if isinstance(p, str)] if isinstance(config.get().get("me"), dict) else []
    if _SECRET.search(t):
        return "비밀번호나 개인정보처럼 보이는 것은 기억하지 않아요."
    for p in extra:
        try:
            if re.search(p, t, re.I):
                return "기억하지 않기로 정해 둔 말이 들어 있어요."
        except re.error:
            continue
    return None


def _norm(t):
    return re.sub(r"[\s.,!?~'\"“”‘’·]+", "", t).lower()


_END = re.compile(r"(으로|로|이야|야|임|입니다|이에요|예요|이다|해\s*줘|해줘|해\s*주세요|줘|주세요)$")


def _toks(t):
    return [_END.sub("", w) or w for w in re.sub(r"[.,!?~]", " ", t).split()]


def _same_frame(a, b):
    """낱말 수가 같고 한 낱말만 다르면 같은 것을 고쳐 말한 것으로 본다 ("날씨는 서울 기준" → "날씨는 부산 기준"). 세 낱말 이상일 때만."""
    x, y = _toks(a), _toks(b)
    return len(x) == len(y) >= 3 and x[0] == y[0] and sum(1 for p, q in zip(x, y) if p != q) == 1


# ------------------------------------------------------------ 넣기·고치기·빼기
def add(store, text, src="said", kind=None, replace_id=None):
    """기억 하나를 적는다. → {"ok": bool, "item"?, "same"?: 이미 있음, "replaced"?: 바뀐 앞의 것, "why"?: 못 적은 까닭}"""
    t = clean(text)
    why = refuse(t)
    if why:
        return {"ok": False, "why": why}
    with _lock:
        d = _load(store)
        n = _norm(t)
        for it in d["items"]:
            if _norm(it["text"]) == n:
                it["at"] = time.time()
                _save(store, d)
                return {"ok": True, "same": True, "item": _public(it)}
        old = None
        if replace_id is not None:
            old = next((i for i in d["items"] if i["id"] == replace_id), None)
        if old is None:
            old = next((i for i in d["items"] if _same_frame(i["text"], t)), None)
        if old is not None and old.get("pin") and src == "noticed":   # 고정한 기억은 사람만 바꾼다: AI 가 옮겨 적은 글로 바뀌지 않게(12-17 점검 중간)
            return {"ok": False, "why": "고정한 기억은 직접 바꿔 주세요."}
        if old is None and len(d["items"]) >= settings()["max"]:
            return {"ok": False, "why": "기억은 %d개까지예요. 설정에서 안 쓰는 것을 지운 뒤 다시 말해 주세요." % settings()["max"]}
        d["seq"] += 1
        it = {"id": d["seq"], "text": t, "kind": kind if kind in KINDS else kind_of(t), "src": src if src in SRCS else "said", "at": time.time()}
        out = {"ok": True, "item": _public(it)}
        if old is not None:
            d["items"].remove(old)
            d["trash"].append(dict(old, gone=time.time(), by="replace"))
            if old.get("pin"):
                it["pin"] = True
            out["replaced"] = _public(old)
        d["items"].append(it)
        d["maybe"] = [m for m in d["maybe"] if _norm(m["text"]) != n]
        _save(store, d)
        return out


def edit(store, iid, text=None, kind=None, pin=None):
    with _lock:
        d = _load(store)
        it = next((i for i in d["items"] if i["id"] == iid), None)
        if it is None:
            return {"ok": False, "why": "그런 기억은 없어요."}
        if text is not None:
            t = clean(text)
            why = refuse(t)
            if why:
                return {"ok": False, "why": why}
            it["text"] = t
            if kind is None:
                it["kind"] = kind_of(t)
        if kind in KINDS:
            it["kind"] = kind
        if isinstance(pin, bool):
            it["pin"] = pin
            if not pin:
                it.pop("pin", None)
        _save(store, d)
        return {"ok": True, "item": _public(it)}


def _match(d, q):
    """말로 짚은 기억을 찾는다: 번호, 그대로 든 말, 낱말이 가장 많이 겹치는 것."""
    q = clean(q)
    m = re.match(r"^(\d{1,3})\s*번?$", q)
    if m:
        hit = [i for i in d["items"] if i["id"] == int(m.group(1))]
        if hit:
            return hit
    nq = _norm(q)
    if len(nq) < 2:
        return []
    hit = [i for i in d["items"] if nq in _norm(i["text"])]
    if hit:
        return hit if len(hit) == 1 else []   # 여럿이 걸리면 짚지 못한 것으로 본다 (엉뚱한 것까지 지우지 않게)
    words = [w for w in _toks(q) if len(w) >= 2]
    if not words:
        return []
    scored = [(sum(1 for w in words if w in i["text"]), i) for i in d["items"]]
    best = max([s for s, _ in scored] or [0])
    if best == 0 or best < max(1, (len(words) + 1) // 2):
        return []
    top = [i for s, i in scored if s == best]
    return top if len(top) == 1 else []   # 여럿이 똑같이 걸리면 짚지 못한 것으로 본다


def forget(store, iid=None, query=None, last=False, all=False):
    """기억을 뺀다(7일 동안 되돌릴 수 있게 따로 둔다). → 뺀 것들의 목록"""
    with _lock:
        d = _load(store)
        if all:
            gone = list(d["items"])
        elif iid is not None:
            gone = [i for i in d["items"] if i["id"] == iid]
        elif last:
            gone = sorted(d["items"], key=lambda i: i.get("at") or 0)[-1:]
        else:
            gone = _match(d, query or "")
        if not gone:
            return []
        now = time.time()
        d["seq"] += 1
        for it in gone:
            d["items"].remove(it)
            d["trash"].append(dict(it, gone=now, by="forget", batch=d["seq"]))
        _save(store, d)
        return [_public(i) for i in gone]


def undo(store):
    """마지막에 한꺼번에 뺀 것들을 되돌린다."""
    with _lock:
        d = _load(store)
        batches = [t.get("batch") for t in d["trash"] if t.get("by") == "forget" and t.get("batch")]
        if not batches:
            return []
        back = [t for t in d["trash"] if t.get("batch") == max(batches)]
        have = set(_norm(i["text"]) for i in d["items"])
        out = []
        for t in back:
            d["trash"].remove(t)
            if _norm(t["text"]) in have:
                continue
            it = {k: v for k, v in t.items() if k not in ("gone", "by", "batch")}
            d["items"].append(it)
            out.append(_public(it))
        _save(store, d)
        return out


def decide_maybe(store, mid=None, keep=True):
    """AI 가 알아챈 것을 적을지 물어 둔 것에 답한다 (learn: ask). mid 가 없으면 가장 최근 것."""
    with _lock:
        d = _load(store)
        m = next((x for x in d["maybe"] if x["id"] == mid), None) if mid is not None else (d["maybe"][-1] if d["maybe"] else None)
        if m is None:
            return None
        d["maybe"].remove(m)
        _save(store, d)
    return add(store, m["text"], src="noticed") if keep else {"ok": True, "dropped": True}


# ------------------------------------------------------------ 말로 하는 조작 (AI 를 거치지 않는다)
_HEAD = re.compile(r"^\s*(이거\s*|이건\s*)?기억\s*(해\s*둬|해\s*줘|해\s*놔|해\s*주세요|해|하기|할\s*것)?\s*[:：]\s*(?P<x>.+)$", re.S)
_ASK_KEEP = r"기억\s*(해\s*(줘|둬|놔|주세요|줄래|두세요|둘래)|해\s*(놔|둬)\s*(줘|주세요)|해)"
_TAIL = re.compile(r"^(?P<x>.+?)[\s,.]*(?:이라고|라고|이라는\s*(?:것|거|걸)|라는\s*(?:것|거|걸)|다는\s*(?:것|거|걸)|인\s*(?:것|거|걸)|(?<=\S)(?:은|는|을|를|도)|(?:으로|로))?\s*(?:꼭\s*|좀\s*|잘\s*)?" + _ASK_KEEP + r"[\s.!~요]*$", re.S)
_ALWAYS = re.compile(r"^\s*(?P<h>항상|늘|언제나|매번)\s+(?P<x>.+)$", re.S)
_FROMNOW = re.compile(r"^\s*(?P<h>앞으로(?:는|도)?|이제부터(?:는)?|다음부터(?:는)?|지금부터(?:는)?)\s+(?P<x>.+)$", re.S)
_HABIT = re.compile(r"\S(은|는)\s|때(는|마다|에는)|마다|항상|늘|짧게|길게|간단히|자세히|표로|목록으로|존댓말|반말|말투|기준|출처|이모지|(으로|로)\s*(답|불러|써|정리|알려|말)")
_PERIOD = re.compile(r"^(\d+|한|두|세|네|몇|일|이|삼|사|오)\s*(일|주|주일|달|개월|년|시간|분)|^(일주일|한\s*달|며칠|당분간|오늘|내일|이번)")
_DATED = re.compile(r"오늘|내일|모레|글피|이번\s*주|다음\s*주|이따|저녁에|아침에|\d+\s*일\s*까지|(월|화|수|목|금|토|일)요일\s*(에|까지)")
_DATE = re.compile(r"\d+\s*월\s*\d+\s*일|\d+\s*시")   # 날짜만 있는 말은 사정을 말한 것("내 생일은 3월 2일이야")이 아닐 때만 할 일로 본다
_FACT = re.compile(r"\S(은|는)\s.*(이야|야|입니다|이에요|예요|이다|임)[\s.!~]*$")
_DO = re.compile(r"(줘|주세요|줄래|해|해라|하기|할\s*것|마|말아|말\s*것|말고)[\s.!~요]*$")
_QUEST = re.compile(r"[?？]\s*$|(까|나요|가요|어때|을까|ㄹ까)[\s.!~]*$")
_FORGET = re.compile(r"^(?P<x>.*?)[\s,.]*(?:이라는\s*(?:것|거|걸)|라는\s*(?:것|거|걸)|에\s*대한\s*기억|(?<=\S)(?:은|는|을|를|도))?\s*(?:이제\s*|그만\s*)?"
                     r"(?:잊어\s*버려|잊어|까먹어|기억에서\s*(?:지워|빼)|기억\s*(?:지워|삭제해|없애)|기억하지\s*(?:마|말아|마세요|말고))\s*(?:줘|주세요|줄래|버려|도\s*돼)?[\s.!~요]*$", re.S)
_ALL = re.compile(r"^(기억\s*(한|하는|해\s*둔)?\s*(거|것|걸|내용)?\s*)?(다|전부|모두|싹|전체)\s*$|^(나에\s*대해|내\s*기억|기억)\s*(다|전부|모두|싹)?$")
_LAST = re.compile(r"^(방금|아까|마지막|금방)\s*(기억한|말한|적은|넣은)?\s*(거|것|걸|기억)?$")
_LIST = re.compile(r"(뭘|뭐|무얼|무엇을?|어떤\s*(걸|것을?|게))\s*기억|기억\s*(하고\s*있는|하는|한|해\s*둔)\s*(거|것|게|걸|내용)\s*(뭐|뭔|보여|알려|말해|있)|기억\s*목록|(나에\s*대해|나를)\s*(뭐|뭘|얼마나)\s*(알|기억)")
_WIPE = re.compile(r"^(나에\s*대해\s*)?기억\s*(한|하는|해\s*둔|하고\s*있는)?\s*(거|것|걸|내용)?\s*(을|를)?\s*(다|전부|모두|싹|전체)\s*(지워|삭제해|없애|잊어)")
_UNDO = re.compile(r"기억\s*(을|를)?\s*(되돌려|되살려|복구|돌려\s*놔)|(지운|잊은)\s*기억")
_YES = re.compile(r"^(응|네|어|그래|좋아|맞아)?[\s,.]*" + _ASK_KEEP + r"[\s.!~요]*$")
_NO = re.compile(r"^(아니|아냐|됐어|괜찮아)[\s,.]*(기억\s*(하지\s*마|안\s*해도\s*돼|말아\s*줘))?[\s.!~요]*$")


def command(text, has_maybe=False):
    """기억을 다루는 말이면 {"op": add|forget|forget_all|forget_last|list|undo|keep|drop|mine, "text"?}, 아니면 None.
    확실할 때만 잡는다. 나머지는 평소 길(대화·일)로 간다."""
    t = re.sub(r"\s+", " ", str(text or "")).strip()
    if not (2 <= len(t) <= 260):
        return None
    if has_maybe and _YES.match(t):
        return {"op": "keep"}
    if has_maybe and _NO.match(t):
        return {"op": "drop"}
    if _UNDO.search(t):
        return {"op": "undo"}
    if _WIPE.search(t):
        return {"op": "forget_all"}
    if _LIST.search(t):
        return {"op": "list"}
    m = _HEAD.match(t)
    if m:
        return {"op": "add", "text": clean(m.group("x"))}
    m = _FORGET.match(t)
    if m:
        x = clean(m.group("x"))
        if _ALL.match(x):
            return {"op": "forget_all"}
        if not x or _LAST.match(x):
            return {"op": "forget_last"}
        return {"op": "forget", "text": x}
    m = _TAIL.match(t)
    if m and not _QUEST.search(t):
        x = clean(m.group("x"))
        if len(x) >= 2:
            if _DATED.search(x) or (_DATE.search(x) and not _FACT.search(x)):   # "내일 3시 치과 기억해 줘"는 오래 둘 사정이 아니라 잊지 말아야 할 일
                return {"op": "mine", "text": x}
            return {"op": "add", "text": x}
    m = _ALWAYS.match(t)
    if m and not _QUEST.search(t) and not _PERIOD.match(m.group("x")) and (_DO.search(t) or _HABIT.search(m.group("x"))):
        return {"op": "add", "text": t}
    m = _FROMNOW.match(t)
    if m and not _QUEST.search(t) and not _PERIOD.match(m.group("x")) and _HABIT.search(m.group("x")):
        return {"op": "add", "text": clean(m.group("x"))}
    return None


_WHOLE = {   # 글 전체가 이 말뿐이면 앞뒤를 볼 것 없이 바로 한다
    "list": (r"기억|나에\s*대해|나를", r"하고\s*있는|하고|있어|있니|해\s*둔|한|하는|뭘|뭐|무얼|무엇|어떤|거|것|게|걸|내용|목록|보여|알려|말해|얼마나|알고|알아|지금까지"),
    "undo": (r"기억", r"지운|잊은|되돌려|되살려|복구|돌려\s*놔|놓은"),
    "forget_all": (r"기억", r"나에\s*대한|나에\s*대해|해\s*둔|하고\s*있는|한|하는|거|것|걸|내용|다|전부|모두|싹|전체|지워|삭제|없애|잊어"),
}


def plainly(store, text, cmd):
    """command() 가 잡은 말이 그 명령 하나뿐인가. "매번 로그인해야 하는데 고쳐 줘"나 "커피 얘기는 잊어 줘"처럼 앞뒤를 봐야 아는 말은 대화 AI 가 읽는다(LEARN)."""
    op = cmd["op"]
    if op in ("add", "mine"):
        return bool(_HEAD.match(" ".join(str(text or "").split())))
    if op in _WHOLE:
        return plain.only(text, *_WHOLE[op])
    r = store.q("SELECT text FROM talk WHERE role='hub' ORDER BY id DESC LIMIT 1")
    last = (r[0]["text"] if r else "") or ""   # "방금 거", "3번", "아니"가 기억을 두고 한 말인지는 바로 앞의 plop 말이 알려 준다
    if op in ("keep", "drop"):
        return "기억해 둘까요:" in last
    if op == "forget_last":
        return "기억해 둘게요:" in last or "기억을 바꿨어요:" in last
    return last.startswith("기억하고 있는 것") and bool(re.fullmatch(r"\d{1,4}\s*번?", cmd["text"]))


def _said(res, text):
    if not res.get("ok"):
        return res.get("why") or "기억하지 못했어요."
    if res.get("same"):
        return "이미 기억하고 있어요: %s" % res["item"]["text"]
    if res.get("replaced"):
        return "기억을 바꿨어요: %s\n(앞의 \"%s\" 대신)" % (res["item"]["text"], res["replaced"]["text"])
    return "기억해 둘게요: %s" % res["item"]["text"]


def handle(store, cmd):
    """command() 가 잡은 것을 처리하고 대화에 보일 답을 돌려준다. (op 가 mine 인 것은 부르는 쪽이 처리한다.)"""
    op = cmd["op"]
    if not settings()["on"] and op in ("add", "keep"):
        return OFF_SAY
    if op == "add":
        return _said(add(store, cmd["text"], src="said"), cmd["text"])
    if op == "keep":
        res = decide_maybe(store, keep=True)
        return _said(res, "") if res else "기억해 둘 말을 알려 주세요. 예: 기억해 줘: 날씨는 서울 기준"
    if op == "drop":
        decide_maybe(store, keep=False)
        return "기억하지 않을게요."
    if op == "list":
        items = listing(store)["items"]
        if not items:
            return "아직 기억해 둔 것이 없어요. \"기억해 줘: 날씨는 서울 기준\"처럼 말해 주면 적어 둘게요."
        lines = ["%d. %s" % (i["id"], i["text"]) for i in items]
        return "기억하고 있는 것 %d가지예요.\n%s\n지우려면 \"3번 잊어 줘\"처럼 말해 주세요." % (len(items), "\n".join(lines))
    if op == "undo":
        back = undo(store)
        return ("되돌렸어요: " + ", ".join(i["text"] for i in back)) if back else "되돌릴 기억이 없어요."
    if op == "forget_all":
        gone = forget(store, all=True)
        return ("기억해 둔 %d가지를 모두 지웠어요. 7일 안에는 \"기억 되돌려 줘\"로 되살릴 수 있어요." % len(gone)) if gone else "지울 기억이 없어요."
    if op == "forget_last":
        gone = forget(store, last=True)
        return ("잊었어요: %s" % gone[0]["text"]) if gone else "지울 기억이 없어요."
    if op == "forget":
        gone = forget(store, query=cmd["text"])
        if gone:
            return "잊었어요: %s" % ", ".join(i["text"] for i in gone)
        return "\"%s\"에 맞는 기억을 하나로 짚지 못했어요. \"뭘 기억하고 있어?\"로 번호를 보고 \"3번 잊어 줘\"처럼 말해 주세요." % cmd["text"][:40]
    return ""


# ------------------------------------------------------------ AI 에게 건네기
HEADER = "[기억해 둔 것] %s이(가) 전에 알려 준 기준과 사정이다. 받은 말에 다르게 적혀 있으면 받은 말이 먼저다. 이번 말과 관계없는 줄은 무시하고, 기억하고 있다고 굳이 말하지 않는다."
LEARN = ("[기억 남기기] 받은 말에서 %s이(가) 앞으로도 계속 쓰일 자기 사정·취향·기준을 새로 알려 줬거나 기억해 달라고 했을 때만"
         "(예: \"나는 ○○야\", \"○○는 늘 ○○ 기준이야\", \"앞으로 ○○는 ○○하게 해 줘\"), "
         "답을 다 쓴 뒤 맨 끝에 따로 한 줄로 `[기억] 한 문장` 을 적는다. 위 [기억해 둔 것]의 어느 줄을 바꾸는 말이면 그 번호를 넣어 `[기억 3] 새 문장`, 잊어 달라는 말이면 `[기억 3] 지우기` 로 적는다. "
         "기억하거나 잊어 달라는 말뿐이면 다른 말 없이 그 줄만 쓴다. "
         "한 번에 많아야 두 줄. 이번 한 번만 해당하는 말, 때가 정해진 할 일, 물음, 이미 기억해 둔 것, 네가 짐작한 것, 남의 이름·개인정보·비밀번호는 적지 않는다. 대부분의 말에는 적을 것이 없다.")
LEARN_ASKED = ("[기억 남기기] %s이(가) 기억해 달라고 했거나 앞으로 늘 그렇게 해 달라고 한 것만 맨 끝에 따로 한 줄로 `[기억] 한 문장`, 잊어 달라고 한 것은 위 [기억해 둔 것]의 번호로 `[기억 3] 지우기` 로 적는다. "
               "그런 말뿐이면 다른 말 없이 그 줄만 쓴다. 스스로 알게 된 것은 적지 않는다.")   # me.learn 이 off
OFF = "[기억하기 꺼짐] 앞으로도 기억해 달라는 말에는 설정에서 기억하기를 켜면 된다고 알려 준다."
LEARN_PROJ = ("[프로젝트 기억 남기기] 이번 말은 '%s' 프로젝트에서 왔다. 그 프로젝트에서만 계속 쓰일 정한 것·지킬 것·이름을 새로 알려 줬을 때만 "
              "`[기억] ` 대신 `[기억 프로젝트] 한 문장` 으로 적는다. 사람 자신에 대한 것은 그대로 `[기억]`. 이미 프로젝트 기억에 있는 것은 적지 않는다.")
_tl = threading.local()   # 이번 대화의 프로젝트(context 가 정하고 learn 이 쓴다, 같은 스레드)
_PTAG = re.compile(r"\(\s*프로젝트\s*[:：]\s*([^)\n]{1,60})\)\s*$")


def project_of(text):
    """앱이 프로젝트 화면에서 보낸 말 끝의 "(프로젝트: 이름)" 표시 → 이름."""
    m = _PTAG.search(str(text or "").strip())
    return m.group(1).strip() if m else None


_JOSA = re.compile(r"(으로|에서|에게|한테|까지|부터|처럼|보다|이랑|랑|은|는|이|가|을|를|도|에|의|로|와|과|만)$")


def _words(t):
    """견주기용 낱말 (끝의 조사를 뗀다: "날씨는" → "날씨")."""
    out = set()
    for w in _toks(t):
        if len(w) >= 3:
            w = _JOSA.sub("", w)
        if len(w) >= 2:
            out.add(w)
    return out


def pick(store, text="", role="talk", lines=14, chars=1000):
    """이번 말에 건넬 기억을 고른다: 고정한 것, 이번 말과 낱말이 겹치는 것, 새것 순서로 정해진 양까지."""
    with _lock:
        d = _load(store)
    if not d["items"]:
        return []
    want = _words(str(text or "")[:2000])

    def key(i):
        rel = len(want & _words(i["text"]))
        always = i.get("kind") in ("base", "tone", "me") or (role == "work" and i.get("kind") == "place")
        return (not i.get("pin"), -rel, not always, -(i.get("at") or 0))
    out, used = [], 0
    for it in sorted(d["items"], key=key):
        if len(out) >= lines or used + len(it["text"]) > chars:
            break
        out.append(it)
        used += len(it["text"])
    _touch(store, [i["id"] for i in out])
    return out


def _touch(store, ids):
    """건넨 날을 적어 둔다 (설정 화면의 '마지막으로 쓴 날'). 하루에 한 번만 쓴다."""
    day = time.strftime("%Y-%m-%d")
    with _lock:
        d = _load(store)
        hit = False
        for it in d["items"]:
            if it["id"] in ids and time.strftime("%Y-%m-%d", time.localtime(it.get("last") or 0)) != day:
                it["last"], hit = time.time(), True
        if hit:
            store.set(KEY, d)   # 화면을 깨우지 않는다


def alive(store):
    """지금 건네도 되는 기억의 번호. 기억하기를 껐으면 아무것도 없다."""
    if not settings()["on"]:
        return set()
    with _lock:
        return {i["id"] for i in _load(store)["items"]}


def context(store, text="", role="talk", learn=None, project=None):
    """지시문·주문에 붙일 덩어리. 기억이 없고 배울 것도 없으면 빈 글.
    project: 이 말·일의 프로젝트 이름(없으면 말 끝의 "(프로젝트: 이름)" 표시). 그 프로젝트의 기억 한 장(memsheet)도 붙인다."""
    s = settings()
    proj = project or project_of(text)
    if role == "talk":
        _tl.project = proj
    here = role == "talk" if learn is None else learn
    if not s["on"]:
        return "\n\n" + OFF if here else ""
    items = pick(store, text, role)
    parts = []
    if items:
        parts.append(HEADER % config.owner_name() + "\n" + "\n".join("- (%d) %s" % (i["id"], i["text"]) for i in items))
    if proj:
        with oops.quiet():
            import memsheet
            note = memsheet.project_note(proj)
            if note:
                parts.append(note)
    if here:
        parts.append((LEARN_ASKED if s["learn"] == "off" else LEARN) % config.owner_name())
        if proj and s["learn"] != "off":
            parts.append(LEARN_PROJ % proj)
    return ("\n\n" + "\n\n".join(parts)) if parts else ""


OFF_SAY = "기억하기가 꺼져 있어요. 설정에서 켜면 기억해 둘게요."
_LINE = re.compile(r"^[ \t]*\[기억(?:\s*(\d{1,4}|프로젝트))?\][ \t]*(.*)$", re.M)


def hide(shown):
    """글자가 늘어나며 보이는 답에서 `[기억]` 줄부터 뒤를 가린다 (다 온 뒤 learn() 이 떼어 처리한다)."""
    m = _LINE.search(shown)
    if m:
        return shown[:m.start()].rstrip()
    tail = shown.rsplit("\n", 1)[-1].strip()
    if tail and len(tail) < 4 and MARK.startswith(tail):   # "[", "[기" 까지 온 것
        return shown[:len(shown) - len(shown.rsplit("\n", 1)[-1])].rstrip()
    return shown


_DROP = re.compile(r"(?:지우기|지움|지워\s*(?:줘)?|삭제|잊기|없애기)[\s.]*")
_ASKED = re.compile(r"기억|잊|앞으로|(?:이제|지금|다음)부터|항상|(?<![가-힣])늘\s|언제나|매번")   # 직접 부탁한 말에 드는 낱말. 하나도 없으면 AI 가 스스로 알아챈 것이다


def learn(store, text, project=None, said=""):
    """답에서 `[기억] …` 줄을 떼어 적어 두고, `[기억 3] 지우기` 는 뺀다. → (보일 답, 답 끝에 붙일 알림 줄들)
    `[기억 프로젝트] …` 는 이번 대화의 프로젝트 기억 한 장(memsheet)에 붙인다(프로젝트를 모르면 버림).
    said: 사용자가 한 말. 기억해 달라고 직접 말한 것은 묻지 않고 적는다."""
    found = list(_LINE.finditer(text or ""))
    proj = project or getattr(_tl, "project", None)
    pfacts = [clean(m.group(2)) for m in found if m.group(1) == "프로젝트"]
    facts = [(int(m.group(1)) if m.group(1) else None, clean(m.group(2))) for m in found if m.group(1) != "프로젝트"]
    if pfacts:
        shown = re.sub(r"\n{3,}", "\n\n", _LINE.sub("", text).rstrip())
        notes = []
        s = settings()
        if proj and s["on"] and s["learn"] == "auto":   # ask 면 프로젝트 기억은 스스로 적지 않는다
            with oops.quiet():
                import memsheet
                for f in pfacts[:2]:
                    if len(f) >= 2 and memsheet.project_add(proj, f) == "added":
                        notes.append("'%s' 기억에 적어 둘게요: %s" % (proj, f))
        if not facts:
            return shown, notes
        more_shown, more = learn(store, "\n".join("[기억%s] %s" % ((" %d" % r) if r else "", f) for r, f in facts), project=proj, said=said)
        return shown, notes + more
    if not facts:
        return text, []
    shown = _LINE.sub("", text).rstrip()
    shown = re.sub(r"\n{3,}", "\n\n", shown)
    s = settings()
    notes = []
    asked = bool(_ASKED.search(str(said)))
    if not s["on"]:
        return shown, [OFF_SAY] if asked and not shown else notes
    drops = [r for r, f in facts if r and _DROP.fullmatch(f)][:20]
    for rid in drops:
        notes += ["잊었어요: %s" % i["text"] for i in forget(store, iid=rid)]
    if drops and not notes:
        notes.append("지울 기억이 없어요.")
    for rid, fact in [x for x in facts if not _DROP.fullmatch(x[1])][:2]:
        why = refuse(fact)
        if why:
            notes += [why] if asked and len(fact) >= 2 else []
            continue
        if s["learn"] == "off" and not asked:
            continue
        if s["learn"] == "ask" and not asked:
            with _lock:
                d = _load(store)
                if any(_norm(i["text"]) == _norm(fact) for i in d["items"] + d["maybe"]):
                    continue
                d["seq"] += 1
                d["maybe"] = (d["maybe"] + [{"id": d["seq"], "text": fact, "at": time.time()}])[-5:]
                _save(store, d)
            notes.append("기억해 둘까요: %s\n(\"응 기억해 줘\" 또는 \"아니\")" % fact)
            continue
        res = add(store, fact, src="said" if asked else "noticed", replace_id=rid)
        if asked:
            notes.append(_said(res, fact))
        elif res.get("ok") and not res.get("same"):
            notes.append(_said(res, fact) + ("" if res.get("replaced") else "\n(아니면 \"방금 거 잊어 줘\")"))
    return shown, notes
