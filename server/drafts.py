# -*- coding: utf-8 -*-
"""시안 고르기 (1.16). 만들어 달라는 부탁이면 서로 다른 시안 여러 개를 만들고, 사람이 하나를 고르면 그 안으로 이어서 마무리한다.

흐름
1. 나누기(plan.md)가 일마다 drafts(0, 2~5)를 적는다. 적지 않았으면 want() 가 글을 보고 정한다.
   수는 kv "drafts:want:<일>" 에 둔다 (jobs 표는 그대로).
2. 일을 시킬 때 worker 가 guide() 를 지시문 끝에 붙인다: 시안마다 따로 한 파일, 끝에 "시안: A | 이름 | 한 줄 | 파일" 줄.
3. 끝나면 after_run() 이 시안 줄을 읽어 kv "drafts:<일>" 에 {round, items[], path, picked, ...} 로 남기고
   "내가 할 일"에 "시안 고르기" 한 줄(같은 일 번호)을 붙인다.
4. 화면은 state.done[].drafts 로 시안을 나란히 보고, POST /jobs/<일>/pick {key, note} 로 고른다.
   pick() 은 할 일을 끝냄으로 바꾸고, 대화 기록에 한 줄을 남기고, 같은 일을 "고른 안으로 마무리" 지시로 다시 줄 세운다.
   {again: true} 는 모두 마음에 들지 않을 때: 다른 시안을 새로 만든다.
5. 고르지 않고 글로 "B안으로 해 줘" 라고 써도(앞 일 고치기로 잡힌 경우) note_amend() 가 고른 것으로 적는다.

설정 (data/config.json 의 "sian", 적지 않으면 아래 기본값)
  {"auto": true, "n": 3}   auto: 만들기 부탁이면 기본으로 시안을 만든다. n: 기본 시안 수(2~5)
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, os, re, threading, time

import config

KEYS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
MAX_N = 5
FILE_KINDS = (".html", ".htm", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg", ".pdf", ".md", ".txt", ".csv")

PICK_TITLE = "시안 고르기"
LINE = re.compile(r"^\s*시안\s*[:：]\s*([A-Za-z])\s*[|｜]\s*(.+)$", re.M)


def conf():
    c = config.get().get("sian")
    c = c if isinstance(c, dict) else {}
    n = c.get("n", 3)
    n = n if isinstance(n, int) and not isinstance(n, bool) and 2 <= n <= MAX_N else 3
    return {"auto": c.get("auto", True) is not False, "n": n}


# ------------------------------------------------------------------ 1. 시안을 만들 일인가
_NO = re.compile(r"시안\s*(은|는)?\s*(없이|빼고|말고|필요\s*없)|하나만\s*(만들|해|써|그려)|바로\s*(만들어|써|그려|해)\s*줘?\s*$|한\s*개만|한\s*가지만|그대로\s*(만들|해)")
_COUNT = re.compile(r"(?:시안|안|버전|가지|종류|후보)\s*(?:을|를)?\s*([2-5]|두|세|네|다섯)\s*(?:개|가지|종류|안)?|([2-5]|두|세|네|다섯)\s*(?:개|가지|종류)\s*(?:의\s*)?(?:시안|안|버전|후보)")
_ASK = re.compile(r"시안|여러\s*(안|개|가지|버전)|후보\s*(를|을)?\s*(몇|여러)|골라\s*볼|고를\s*수|비교해\s*볼")
# 사람이 보고 취향으로 고를 만한 것을 새로 만드는 말
_MAKE = re.compile(r"(디자인|로고|포스터|배너|썸네일|표지|아이콘|캐릭터|일러스트|그림|이미지|화면|홈\s*화면|페이지|랜딩|카드|명함|초대장|안내장|"
                   r"현수막|슬로건|카피|문구|제목|이름|네이밍|이름표|캘리|레이아웃|색\s*조합|팔레트|테마|모양|스타일|목업|시안|소리|효과음|음악|징글)"
                   r"[^.?!\n]{0,14}?(만들|그려|짜\s*줘|지어|뽑아|디자인|잡아|꾸며|바꿔\s*줘|새로|구상)")
_NOT = re.compile(r"고쳐|수정|버그|오류|에러|안\s*돼|안\s*되|찾아|알아봐|조사|요약|정리|번역|계산|비교\s*표|설치|올려|보내|백업|삭제|지워|옮겨|켜|꺼|확인해|점검|분석")
_KNUM = {"두": 2, "세": 3, "네": 4, "다섯": 5}


def count_in(text):
    """글에 적힌 시안 수(2~5). 없으면 None."""
    m = _COUNT.search(text or "")
    if not m:
        return None
    v = m.group(1) or m.group(2)
    n = _KNUM.get(v) or (int(v) if v and v.isdigit() else None)
    return n if n and 2 <= n <= MAX_N else None


def want(text, planner=None, fix=False, mission=False):
    """이 일에 시안을 몇 개 만들지. 0 이면 시안 없이.
    planner: 나누기 AI 가 적은 값(int 또는 None). 글에 개수나 '시안 없이'가 분명하면 글이 이긴다."""
    t = text or ""
    if mission:
        return 0
    if _NO.search(t):
        return 0
    n = count_in(t)
    if fix:
        # '시안 고르기 오류'는 고치기다. 여러 안을 실제로 요청한 경우에만 시안 안내를 붙인다.
        if re.search(r"시안\s*(?:을|으로)?\s*(?:보여|만들|내\s*줘|부탁)|여러\s*(?:안|후보).*고르", t) or (n and "시안" in t):
            return n or conf()["n"]
        return 0
    if n:
        return n
    if _ASK.search(t):
        return conf()["n"]
    if isinstance(planner, int) and not isinstance(planner, bool):
        if planner <= 0:
            return 0
        if not conf()["auto"]:
            return 0
        return max(2, min(MAX_N, planner))
    if not conf()["auto"]:
        return 0
    if _MAKE.search(t) and not _NOT.search(t):
        return conf()["n"]
    return 0


def set_want(store, jid, n):
    store.set("drafts:want:%d" % jid, int(n or 0))


def want_of(store, jid):
    """나누기가 정해 둔 수. 정한 적이 없으면 None (그때는 guide 가 글을 보고 정한다)."""
    v = store.get("drafts:want:%d" % jid)
    return max(0, v) if isinstance(v, int) and not isinstance(v, bool) else None


def is_fix(j):
    return str(j.get("body") or "").startswith("[플롭 고치기]") or j.get("topic") == "플롭 고치기"


# ------------------------------------------------------------------ 2. 일을 시킬 때 붙이는 안내
GUIDE = """

[시안 {n}개로 만들기]
이 일은 {owner}이(가) 여러 안을 나란히 보고 마음에 드는 하나를 고르는 일이다. 하나만 만들지 말고, 서로 분명히 다른 시안 {n}개를 만든다.
- 시안끼리는 방향이 달라야 한다(구성, 분위기, 말투, 크기감 가운데 둘 이상). 색이나 글씨만 바꾼 것은 다른 시안이 아니다.
- 시안마다 따로 한 파일로 저장한다: `{drafts}/플롭-{id}-시안{k0}-짧은이름.html` 처럼 파일 이름에 시안 글자를 넣는다. 화면·포스터·카드처럼 보는 것은 .html(한 파일, 바깥 글꼴·스크립트 없이), 그림이면 .png·.svg, 글이면 .md.
- html 시안은 {owner}이(가) 아이폰(너비 390)과 맥(너비 1280) 어디서 열어도 한눈에 보이게 만든다: `<meta name="viewport" content="width=device-width,initial-scale=1">` 를 넣고, 고정 너비 칸을 옆으로 늘어놓지 않는다(좁으면 아래로 내려가게 flex-wrap 이나 한 줄). 기기 화면을 흉내 낸 시안이면 기기 틀 하나가 화면 높이 안에 다 들어오게(max-height:100vh 에 맞춰 줄이기) 하고, 설명은 틀 아래로 둔다.
- 파일 안에는 그 시안만 담는다. "마음에 드는 것을 골라 주세요" 같은 말과 고르는 단추는 넣지 않는다(플롭 화면이 고르는 단추를 붙인다). 시안 이름이나 설명을 쪽 안에 크게 적지 않는다.
- 이번에는 설명 그림(-설명.svg)을 만들지 않는다.
- "내가 할 일"에 시안 고르기를 적지 않는다(플롭이 알아서 붙인다).
- 마지막 답의 "요약:" 줄 바로 위에 시안마다 한 줄씩 적는다. 글자는 {keys} 를 차례로 쓴다.
  시안: {k0} | 이름(8자 안팎) | 무엇이 다른지 한 줄(30자 안팎) | 파일 경로({work_dir} 기준)
- "파일:" 줄에는 시안 {k0} 의 파일을 적는다.
"""

PICK_FOLLOW = """[시안 고름]
{owner}이(가) 고른 시안: {key} 「{name}」{note}
이 안을 바탕으로 마무리한다.
- 고른 시안을 다듬어 최종 결과물을 새 파일로 만든다: `{drafts}/플롭-{id}-최종-짧은이름` + 알맞은 확장자. 고른 시안 파일: {file}
- 덧붙인 말이 있으면 그대로 반영한다. 다른 시안의 좋은 점을 가져오라는 말이면 그 시안 파일도 읽는다.
- 원래 부탁에 고른 뒤의 다음 단계(인쇄용 파일, 앱이나 화면에 넣기, 글 다듬기 등)가 있으면 그것까지 한다.
- 다른 시안 파일은 지우거나 옮기지 않는다. 이번에는 새 시안을 만들지 않고 "시안:" 줄도 쓰지 않는다.
- 끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약 첫머리에 "{key}안으로" 처럼 무엇을 골라 마무리했는지 적는다."""

AGAIN_FOLLOW = """[시안 다시]
{owner}이(가) 앞 시안({old}) 모두 마음에 들지 않는다고 했다.{note}
앞 시안과 방향이 분명히 다른 새 시안 {n}개를 만든다. 형식은 처음과 같다: 시안마다 따로 한 파일(`{drafts}/플롭-{id}-시안<글자>-짧은이름`), 고르는 단추나 고르라는 말은 넣지 않고, 마지막 답의 "요약:" 위에 시안마다 "시안: 글자 | 이름 | 무엇이 다른지 한 줄 | 파일 경로" 한 줄, "파일:" 에는 새 시안 첫 파일.
새 시안의 글자는 {keys} 를 쓴다(앞 시안 파일과 이름이 겹치지 않게). 앞 시안 파일은 그대로 둔다. "내가 할 일"에 고르기를 적지 않는다."""


def _fmt(tpl, **kw):
    out = tpl
    for k, v in kw.items():
        out = out.replace("{%s}" % k, str(v))
    return out


def _owner():
    return (config.get().get("owner") or {}).get("name") or "사용자"


def guide(store, j, work_dir):
    """일을 시킬 때 지시문 끝에 붙일 말. 시안이 필요 없거나 이미 시안을 낸 일이면 ""."""
    if not j or j.get("kind") in ("review", "quick", "mission", "project") or j.get("parent"):
        return ""
    jid = j["id"]
    n = want_of(store, jid)
    if n is None:
        n = want("%s\n%s" % (j.get("raw") or "", j.get("title") or ""), fix=is_fix(j))
    if not n or record(store, jid):
        return ""
    keys = KEYS[:n]
    return _fmt(GUIDE, n=n, owner=_owner(), drafts=config.drafts(), id=jid, k0=keys[0],
                keys=", ".join(keys), work_dir=work_dir)


# ------------------------------------------------------------------ 3. 끝난 뒤 시안 줄 읽기
def record(store, jid):
    r = store.get("drafts:%d" % jid)
    return r if isinstance(r, dict) else None


def _save(store, jid, rec):
    store.set("drafts:%d" % jid, rec)


def _rel(path, work_dir):
    p = (path or "").strip().strip("`\"' ")
    if not p or p == "없음":
        return None
    full = os.path.expanduser(p) if p.startswith("~") else (p if os.path.isabs(p) else os.path.join(work_dir, p))
    full = os.path.realpath(full)
    if not os.path.isfile(full) or os.path.splitext(full)[1].lower() not in FILE_KINDS:
        return None
    root = os.path.realpath(work_dir)
    return os.path.relpath(full, root) if full.startswith(root + os.sep) else None


def parse(text, work_dir):
    """마지막 답의 "시안:" 줄들 → [{key, name, desc, path}] (파일이 정말 있는 것만, 같은 글자는 처음 것만)."""
    out, seen = [], set()
    for m in LINE.finditer(text or ""):
        key = m.group(1).upper()
        if key in seen:
            continue
        parts = [p.strip() for p in re.split(r"\s*[|｜]\s*", m.group(2))]
        path = None
        for p in reversed(parts):   # 경로는 보통 맨 끝. 빠뜨리거나 순서를 바꿔도 찾는다
            path = _rel(p, work_dir)
            if path:
                parts.remove(p)
                break
        if not path:
            continue
        name = (parts[0] if parts else "") or ("%s안" % key)
        desc = parts[1] if len(parts) > 1 else ""
        seen.add(key)
        out.append({"key": key, "name": name[:24], "desc": desc[:80], "path": path})
    return out[:MAX_N + 5]


def after_run(store, j, text, path, work_dir):
    """일이 끝난 뒤(finish_job 바로 앞) 부른다. 시안이 둘 이상 나왔으면 기록하고 (결과 경로, 요약 앞 말)을 돌려준다.
    시안이 아니면 (path, None)."""
    if not j or j.get("kind") in ("review", "quick") or j.get("parent"):
        return path, None
    jid = j["id"]
    items = parse(text, work_dir)
    rec = record(store, jid)
    if len(items) < 2:
        if rec and rec.get("state") == "picked" and not rec.get("final_at"):
            rec["final_at"] = time.time()   # 고른 안으로 마무리한 결과
            if path:
                rec["final"] = path
            _save(store, jid, rec)
        return path, None
    rnd = (rec or {}).get("round", 0) + 1
    old = (rec or {}).get("items") or []
    if old:   # 다시 만든 시안: 앞 판은 history 에 (글자가 겹치면 새것이 이긴다)
        hist = (rec.get("history") or []) + [{"round": rec.get("round", 1), "items": old}]
    else:
        hist = []
    mid = store.add_mine(PICK_TITLE, frm=j["title"], quiet=True, job_id=jid,
                         note="시안 %d개를 나란히 보고 마음에 드는 하나를 눌러 주세요. 고르면 그 안으로 이어서 마무리해요." % len(items))
    if rec and rec.get("mine") and rec.get("state") == "open":
        try:
            store.set_mine(int(rec["mine"]), True)
        except Exception as _oops_e:
            oops.note(_oops_e)
    rec = {"round": rnd, "items": items, "state": "open", "at": time.time(), "mine": mid, "history": hist[-3:],
           "path": items[0]["path"]}
    _save(store, jid, rec)
    store.note(jid, "시안 %d개를 만들었어요. 고르면 그 안으로 이어서 마무리해요." % len(items), quiet=True)
    return items[0]["path"], "시안 %d개" % len(items)


# ------------------------------------------------------------------ 4. 고르기
class PickError(Exception):
    def __init__(self, code, text):
        Exception.__init__(self, text)
        self.code, self.text = code, text


def _close_mine(store, rec):
    if rec.get("mine"):
        try:
            store.set_mine(int(rec["mine"]), True)
        except Exception as _oops_e:
            oops.note(_oops_e)


def _requeue(store, jid, follow, label=None):
    store.requeue_followup(store.job(jid), follow, label=label, error=None)


_PICK_LOCK = threading.Lock()


def pick(store, jid, key=None, note=None, again=False, src="hub"):
    """고르기를 한 번에 하나씩: 거의 같이 두 번 누르면 두 번 다시 줄에 서던 것(12-17 점검 중간)."""
    with _PICK_LOCK:
        return _pick(store, jid, key, note, again, src)


def _pick(store, jid, key=None, note=None, again=False, src="hub"):
    """시안 하나를 고르거나(key) 다시 만들기(again). 같은 일을 다시 줄 세운다. → 화면에 돌려줄 dict."""
    j = store.job(jid)
    rec = record(store, jid)
    if not j or not rec or not rec.get("items"):
        raise PickError(404, "고를 시안이 없어요.")
    if rec.get("state") != "open":
        raise PickError(409, "이미 %s안으로 이어서 하고 있어요." % rec.get("picked") if rec.get("picked") else "이미 다시 만들고 있어요.")
    if j["status"] in ("planning", "queued", "running"):
        raise PickError(409, "이 일은 아직 하는 중이에요.")
    note = " ".join(str(note or "").split())[:600]
    say_note = ("\n덧붙인 말: " + note) if note else ""
    work_dir = None
    if again:
        used = {i["key"] for i in rec["items"]} | {i["key"] for h in rec.get("history") or [] for i in h.get("items") or []}
        n = len(rec["items"])
        free = [k for k in KEYS if k not in used][:n]
        if len(free) < 2:
            free = list(KEYS[:n])
        follow = _fmt(AGAIN_FOLLOW, owner=_owner(), drafts=config.drafts(), id=jid, old=", ".join(i["key"] for i in rec["items"]), note=say_note, n=len(free), keys=", ".join(free))
        rec.update(state="again", again_at=time.time(), again_note=note or None)
        _save(store, jid, rec)
        _close_mine(store, rec)
        _requeue(store, jid, follow, label="시안 다시 만들기")
        store.note(jid, "시안을 다시 만들어요.", quiet=True)
        store.add_talk("hub", "「%s」 시안을 다시 만들어요.%s" % (j["title"], (" (" + note[:80] + ")") if note else ""),
                       extra={"trace": {"to": "job", "job": jid, "act": "again"}})
        store.changed()
        return {"ok": True, "again": True, "job": jid}
    key = str(key or "").strip().upper()[:1]
    it = next((i for i in rec["items"] if i["key"] == key), None)
    if not it:
        raise PickError(400, "그런 시안이 없어요.")
    follow = _fmt(PICK_FOLLOW, owner=_owner(), key=key, name=it["name"], note=say_note, drafts=config.drafts(), id=jid, file=it["path"])
    rec.update(state="picked", picked=key, picked_at=time.time(), note=note or None, by=src)
    _save(store, jid, rec)
    _close_mine(store, rec)
    _requeue(store, jid, follow, label="%s안으로 마무리" % key)
    store.note(jid, "고른 시안: %s안 「%s」. 이 안으로 마무리해요." % (key, it["name"]), quiet=True)
    store.add_talk("hub", "「%s」 고른 시안: %s안 「%s」. 이 안으로 이어서 마무리해요.%s" % (j["title"], key, it["name"], (" (" + note[:80] + ")") if note else ""),
                   extra={"trace": {"to": "job", "job": jid, "act": "pick", "key": key}})
    store.changed()
    return {"ok": True, "picked": key, "name": it["name"], "job": jid}


# 숫자 꼴은 '시안·안·거·것'까지 있어야 고른 말로 본다: "2번 줄 고쳐 줘"가 2안 고르기로 잡히던 것(12-17 점검 중간)
_SAID = re.compile(r"(?<![A-Za-z])([A-Ea-e])\s*(?:안|시안|번|버전)|(?:시안|안)\s*([A-Ea-e])(?![A-Za-z])|([1-5]|첫|두|세|네|다섯)\s*(?:번째|번)\s*(?:시안|안|거|것)")
_NOT_PICK = re.compile(r"^\s*(?:은|는|을|를|이|가)?\s*(?:말고|빼고|아니|대신|싫|별로)")
_ORD = {"첫": 1, "두": 2, "세": 3, "네": 4, "다섯": 5}


def said_key(text, items):
    """글에서 고른 시안 글자를 읽는다 ("B안으로", "두 번째 거"). 모르면 None."""
    keys = [i["key"] for i in items]
    for m in _SAID.finditer(text or ""):
        if _NOT_PICK.match((text or "")[m.end():m.end() + 8]):
            continue   # "B 버전 말고" 는 고른 말이 아니다
        if m.group(1) or m.group(2):
            k = (m.group(1) or m.group(2)).upper()
            if k in keys:
                return k
        elif m.group(3):
            v = m.group(3)
            n = _ORD.get(v) or (int(v) if v.isdigit() else 0)
            if 1 <= n <= len(keys):
                return keys[n - 1]
    return None


def note_amend(store, jid, text):
    """뒤에 들어온 말이 끝난 시안 일을 바꾸는 말로 잡혔을 때(worker._amend). 시안을 고른 말이면 고른 것으로 적는다.
    고른 것으로 처리했으면 True (그러면 worker 는 따로 다시 줄 세우지 않는다)."""
    rec = record(store, jid)
    if not rec or rec.get("state") != "open":
        return False
    key = said_key(text, rec.get("items") or [])
    if not key:
        return False
    try:
        pick(store, jid, key=key, note=text, src="talk")
        return True
    except PickError:
        return False


# ------------------------------------------------------------------ 5. 화면에 보낼 모양
def _file_of(H, jid, it):
    f = H._result_file(it["path"])
    if not f:
        return None
    return {"url": "/jobs/%d/draft/%s" % (jid, it["key"]), "kind": f[1], "name": os.path.basename(f[0])}


def view(store, H, jid):
    """state 에 실을 시안 묶음. 고를 수 없는(파일이 사라진) 시안은 뺀다."""
    rec = record(store, jid)
    if not rec or not rec.get("items"):
        return None
    items = []
    for it in rec["items"]:
        f = _file_of(H, jid, it)
        if not f:
            continue
        d = {"key": it["key"], "name": it["name"], "file": f, "thumb": "/jobs/%d/draft/%s/thumb" % (jid, it["key"])}
        if it.get("desc"):
            d["desc"] = it["desc"]
        items.append(d)
    if len(items) < 2 and rec.get("state") == "open":
        return None
    out = {"job": jid, "round": rec.get("round", 1), "state": rec.get("state"), "items": items}
    if rec.get("picked"):
        out["picked"] = rec["picked"]
    if rec.get("note"):
        out["note"] = rec["note"][:200]
    if rec.get("mine"):
        out["mine"] = "m%s" % rec["mine"]
    return out


def decorate(state, store, H):
    """full_state() 끝에서 부른다. 시안을 낸 끝난 일에 drafts 를, 고른 안으로 마무리한 끝난 일에 from_drafts 를 붙인다.
    같은 일 번호로 끝난 일이 여러 줄(시안 판, 마무리 판)일 수 있어 경로로 가른다."""
    cache = {}
    for d in state.get("done") or []:
        jid = d.get("id")
        if not isinstance(jid, int):
            continue
        if jid not in cache:
            cache[jid] = record(store, jid)
        rec = cache[jid]
        if not rec or not rec.get("items"):
            continue
        paths = {i["path"] for i in rec["items"]} | {i["path"] for h in rec.get("history") or [] for i in h.get("items") or []}
        if d.get("path") in paths:
            cur = d.get("path") in {i["path"] for i in rec["items"]}
            v = view(store, H, jid) if cur else None
            if v:
                if v["state"] != "open":
                    v["live"] = False   # 이미 고르거나 다시 만드는 중: 보기만
                d["drafts"] = v
        elif rec.get("picked") and rec.get("final") and d.get("path") == rec.get("final"):
            it = next((i for i in rec["items"] if i["key"] == rec["picked"]), None)
            d["from_drafts"] = {"key": rec["picked"], "name": it["name"] if it else "", "n": len(rec["items"])}
    for m in state.get("mine") or []:
        jid = m.get("job")
        if isinstance(jid, int) and m.get("title") == PICK_TITLE:
            rec = cache.get(jid) if jid in cache else record(store, jid)
            if rec and rec.get("mine") and "m%s" % rec["mine"] == m.get("id"):
                m["drafts"] = True   # 이 할 일을 누르면 시안 고르는 창으로
    return state


def draft_file(store, H, jid, key):
    """GET /jobs/<일>/draft/<글자> 가 보낼 파일 (진짜 경로, 종류, 형식) 또는 None. 앞 판 시안도 볼 수 있다."""
    rec = record(store, jid)
    if not rec:
        return None
    key = str(key or "").upper()[:1]
    for it in list(rec.get("items") or []) + [i for h in reversed(rec.get("history") or []) for i in h.get("items") or []]:
        if it["key"] == key:
            return H._result_file(it["path"])
    return None


# ------------------------------------------------------------------ 6. 플롭에 붙이기 (server.py 가 켜질 때 한 번)
_DUP_MINE = re.compile(r"시안|후보")
_DUP_MINE2 = re.compile(r"고르|골라|선택|정하")


def _drop_dup_mine(store, jid, keep):
    """AI 가 안내와 달리 "내가 할 일: 시안 고르기"를 또 적었으면 플롭이 붙인 것 하나만 남긴다."""
    for r in store.q("SELECT id, title FROM mine WHERE job_id=? AND status='open' AND id!=? AND created>?", (jid, keep, time.time() - 900)):
        if _DUP_MINE.search(r["title"] or "") and _DUP_MINE2.search(r["title"] or ""):
            store.x("UPDATE mine SET status='dropped', done_at=? WHERE id=?", (time.time(), r["id"]))


def install(srv):
    """srv: server 모듈. 주소 셋을 앞에 끼우고, state 에 시안을 싣고, 일이 끝날 때·일을 시킬 때·앞 일을 고칠 때를 감싼다.
    무엇이 잘못돼도 플롭은 시안 없이 예전처럼 돈다."""
    store, worker, H, Bad, routes = srv.STORE, srv.WORKER, srv.H, srv.Bad, srv.ROUTES
    work_dir = srv.worker_mod.WORK_DIR

    def r_pick(self, qs, jid):
        d = self.body()
        try:
            out = pick(store, int(jid), key=d.get("key"), note=d.get("note") if isinstance(d.get("note"), str) else None,
                       again=d.get("again") is True)
        except PickError as e:
            raise Bad(e.code, e.text)
        worker.wake.set()
        return out

    def _send_file(self, f, csp_html, qs=None):
        path, kind, ctype = f[0], f[1], ("text/html; charset=utf-8" if f[1] == "html" else f[2])
        want_play = str(((qs or {}).get("play") or ["0"])[0]) not in ("0", "", "false")
        if kind == "audio" and want_play:
            try:
                import mediaout
                conv = mediaout.playable_audio(path, os.path.join(srv.DATA, "media_cache"))
                if conv:
                    path, ctype = conv
            except Exception as _oops_e:
                oops.note(_oops_e)
        if hasattr(self, "_send_file_range"):
            self._send_file_range(path, ctype, csp=csp_html if kind == "html" else getattr(H, "MEDIA_CSP", None))
            return
        with open(path, "rb") as fh:
            body = fh.read()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("Content-Security-Policy", csp_html if kind == "html" else "sandbox; default-src 'none'; style-src 'unsafe-inline'; img-src data:")
        self.end_headers()
        self.wfile.write(body)

    def r_draft(self, qs, jid, key):
        f = draft_file(store, H, int(jid), key)
        if not f:
            raise Bad(404, "그 시안 파일을 찾지 못했어요.")
        _send_file(self, f, H.HTML_CSP, qs)

    def r_draft_thumb(self, qs, jid, key):
        f = draft_file(store, H, int(jid), key)
        t = self._thumb("%s-%s" % (int(jid), str(key).upper()[:1]), f[0], f[1]) if f else None
        if not t:
            raise Bad(404, "미리 보기 그림을 만들 수 없어요.")
        with open(t, "rb") as fh:
            body = fh.read()
        self.send_response(200)
        self.send_header("Content-Type", "image/jpeg")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "private, max-age=3600")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    orig_act = H.r_job_act

    def r_followup(self, qs, jid):
        """끝난 시안 일에 "B안으로 해 줘"처럼 이어서 시키면 고른 것으로 적는다. 아니면 원래대로."""
        d = self.body(srv.MAX_UPLOAD)
        text = d.get("text") if isinstance(d.get("text"), str) else ""
        if text.strip() and note_amend(store, int(jid), text):
            worker.wake.set()
            return {"ok": True, "picked": (record(store, int(jid)) or {}).get("picked")}
        self.body = lambda limit=None: d   # 원래 처리가 같은 글을 다시 읽게
        return orig_act(self, qs, jid, "followup")

    routes[0:0] = [(r"/jobs/(\d+)/pick", "POST", r_pick),
                   (r"/jobs/(\d+)/followup", "POST", r_followup),
                   (r"/jobs/(\d+)/draft/([A-Za-z])", "GET", r_draft),
                   (r"/jobs/(\d+)/draft/([A-Za-z])/thumb", "GET", r_draft_thumb)]

    def full_state(out):
        try:
            decorate(out, store, H)
        except Exception as e:
            import sys
            sys.stderr.write("[hub] 시안 싣기 실패: %s\n" % type(e).__name__)
    hooks.post(srv, "full_state", full_state, by="drafts")

    def finish_job(jid, summary, path, result_text=None):
        ch = None   # 시안을 낸 일은 결과 자리를 시안 묶음으로 바꾼다
        try:
            j = store.job(jid)
            if result_text and j:
                path2, label = after_run(store, j, result_text, path, work_dir)
                if label:
                    ch = {"path": path2}
                    rec = record(store, jid)
                    if rec and rec.get("mine"):
                        _drop_dup_mine(store, jid, int(rec["mine"]))
        except Exception as e:
            import sys
            sys.stderr.write("[hub] 시안 읽기 실패: %s\n" % type(e).__name__)
        return ch
    hooks.pre(store, "finish_job", finish_job, by="drafts")

    orig_others = worker._others_text

    def others_text(jid):
        out = orig_others(jid)
        try:
            out += guide(store, store.job(jid), work_dir)
        except Exception as _oops_e:
            oops.note(_oops_e)
        return out
    worker._others_text = others_text

    orig_requeue = worker._requeue_amended

    def requeue_amended(jid, text, *a, **kw):
        try:
            if note_amend(store, jid, text):
                worker.wake.set()
                return
        except Exception as _oops_e:
            oops.note(_oops_e)
        return orig_requeue(jid, text, *a, **kw)
    worker._requeue_amended = requeue_amended
