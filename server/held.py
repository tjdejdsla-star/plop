# -*- coding: utf-8 -*-
"""한도·꺼짐 동안 온 말을 받아 두었다가, 풀리면 한 번 정리해서 차례로 나눈다 (플롭-481, 2026-12-07).

사용자(12-06): "한도에 찼을때 온 링크와, 요청들을 한도가 풀렸을때 바로 받는것이 아니고, 모두 정리하고 순서에 맡게 분배해야해.
그리고 동작하지 않는동안의 요청들을 어떻게 저장해둘지도 고민해봐야해."  기획: _AI작업실/drafts/플롭-481-한도대기-정리분배-기획.md
겪은 일: 21:04 유튜브 링크는 한도로 실패 줄, 바로 뒤 "이 영상에서 … 제안해"는 다른 AI 가 링크 없이 받아 엉뚱한 일(#480)을 만들었고,
2시간 46분 뒤 링크만 talkretry 로 따로 메모가 됐다.

받기    take()     대화가 한도로 못 답하게 되면 실패 줄 대신 '받아 둔 말'에 넣고 조용한 한 줄만 남긴다 (worker._talk_one 의 실패 자리).
        join()     기다리는 말을 가리키는 뒤 말("이 영상", "이거", "아까 거", "그거 말고" …, JOIN_GAP 안)은 AI 가 비어 있어도
                   같은 묶음으로 기다린다 (worker.capture 맨 앞). 같은 링크를 다시 보낸 말도 같은 묶음.
        offline()  plop 이 꺼져 있던 동안 쓴 말(텔레그램 밀린 것, 폰 꾸러미 POST /capture/held)도 같은 칸에.
        restore()  켜질 때: 재시작으로 끊긴 대화("서버가 다시 켜져서 답이 끊겼어요"), 보내던 중이던 묶음을 다시 기다림으로.
정리    tick()     기다리는 묶음을 맡을 AI 가 돌아오면 GATHER 초 더 모은 뒤 arrange():
                   때 지난 말("10분 뒤 알려 줘")은 건너뜀, 같은 링크만 다시 보낸 말은 접음,
                   묶음 차례 = 사람이 앞으로 뺀 것 → 때가 걸린 것 → 짧은 물음 → 링크·자료 → 큰 일, 같은 차례는 먼저 쓴 말부터.
                   말이 2개 이상이면 정리 한 줄을 대화에 남긴다(누르지 않아도 바로 시작).
나누기  run()      묶음을 하나씩 원래 대화 길(talk_q)로 보낸다. 갈 곳(바로 답·일로 맡기기·메모)은 대화 AI 가 지금처럼 정한다.
                   때가 걸린 묶음에서 생긴 일은 일 줄 맨 앞으로. 또 한도면 그 묶음부터 순서 그대로 다시 기다린다(횟수를 깎지 않는다).
                   다른 까닭으로 MAX_TRIES 번 못 하면 실패 줄을 남긴다. 큰 일의 한도 아끼기는 limitwatch.short 가 이미 한다.
                   AI 로 따로 정리하지 않는다: 갈 곳은 대화 AI 가 정하므로, 풀린 직후 한도를 정리에 쓰지 않으려고 규칙만 쓴다.
저장    hub.db 표 held(말 하나), held_batch(정리 한 번). 바깥으로 보내지 않는다. 지우지 않는다.
주소    GET /held, POST /held/<번호> {"act": "drop"|"first"|"go"}, POST /capture/held {"items": [{"text", "at"}], "src"}.
        state.held = {"wait": 기다리는 말 수, "items": [...]} (기다리는 말이 있을 때만)
install() 이 붙어야 켜진다(ON). 붙지 않으면 예전처럼 실패 줄 + talkretry.
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, re, sys, threading, time

ON = False
GATHER = 90          # 맡을 AI 가 돌아온 뒤 밀린 말(폰·텔레그램)이 더 들어오기를 기다리는 초
QUIET = 10           # 마지막 말이 들어온 뒤 이만큼은 조용해야 정리한다
JOIN_GAP = 600       # 뒤 말이 앞 말을 가리키면 같은 묶음으로 보는 간격(초)
EVERY = 10           # 살피는 간격
WAIT_ANSWER = 20 * 60
MAX_TRIES = 3
RESTART_WINDOW = 86400
STARTED = time.time()

ATT_MARK = "\n\n[첨부]\n"
LIMIT_MARK = "사용 한도에 닿아"
RESTART_TEXT = "서버가 다시 켜져서 답이 끊겼어요"
DONE_NOTE = "\n\n(기다렸다가 대화 아래쪽에 이어서 답했어요)"

LINK_RE = re.compile(r"https?://[^\s<>\"']+", re.I)
POINT_RE = re.compile(r"(이|그|저|위|위에|위의|아까|방금|앞에|앞의)\s*(영상|링크|주소|글|사이트|페이지|사진|그림|자료|파일|내용|거|것)"
                      r"|이거|그거|요거|방금\s*보낸|아까\s*보낸|앞에\s*보낸")
FOLLOW_RE = re.compile(r"^\s*(아니|아냐|아님|취소|그거\s*말고|말고|대신|추가로|그리고|참고로|덧붙여|아\s|아,)")
URGENT_RE = re.compile(r"마감|기한|예약|일정|캘린더|알람|리마인더|급해|급한|급하게|서둘러|빨리|당장|지금\s*바로|오늘|내일|모레"
                       r"|\d+\s*시\s*(\d+\s*분\s*)?(까지|전에|에)|\d+\s*(분|시간)\s*(뒤|후)")
BIG_RE = re.compile(r"만들어|만들기|만들자|고쳐|고치|수정해|구현|개발|기획|설계|개선|바꿔|작성해|디자인|추가해|넣어\s*줘|빌드|보고서|기획서|코드")
AFTER_RE = re.compile(r"(\d+)\s*(분|시간)\s*(뒤|후)")

SCHEMA = """
CREATE TABLE IF NOT EXISTS held(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, wrote REAL, src TEXT, text TEXT, me INTEGER, reply INTEGER,
  why TEXT, forced INTEGER DEFAULT 0, hint TEXT, grp INTEGER, state TEXT DEFAULT 'wait', tier INTEGER, pin INTEGER DEFAULT 0,
  batch INTEGER, sent INTEGER, tries INTEGER DEFAULT 0, note TEXT, updated REAL);
CREATE INDEX IF NOT EXISTS held_state ON held(state, id);
CREATE TABLE IF NOT EXISTS held_batch(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, why TEXT, items TEXT, plan TEXT, state TEXT, talk INTEGER, updated REAL);
"""
STATES = ("wait", "sent", "done", "merged", "skipped", "canceled", "failed")

_ready_dbs = set()
_lock = threading.RLock()
_sending = {}          # 보낸 대화 줄 번호 → 묶음 번호 (그 줄이 또 한도면 take 가 가로채지 않고 run 이 되돌린다)
_tick = {"since": 0}


# ---------------------------------------------------------------- 저장
def ensure(store):
    if id(store) in _ready_dbs:
        return
    with store.lock:
        store.db.executescript(SCHEMA)
    _ready_dbs.add(id(store))


def _rows(store, where, args=()):
    ensure(store)
    return [dict(r) for r in store.q("SELECT * FROM held WHERE " + where, args)]


def waiting(store):
    return _rows(store, "state='wait' ORDER BY wrote, id")


def _set(store, ids, **kw):
    if not ids:
        return
    kw["updated"] = time.time()
    cols = ", ".join("%s=?" % k for k in kw)
    store.x("UPDATE held SET %s WHERE id IN (%s)" % (cols, ",".join(str(int(i)) for i in ids)), tuple(kw.values()))


def _extra(raw):
    try:
        v = json.loads(raw or "{}") if not isinstance(raw, dict) else raw
        return v if isinstance(v, dict) else {}
    except (ValueError, TypeError):
        return {}


def _body(text):
    return str(text or "").split(ATT_MARK)[0]


def _links(text):
    out = set()
    for u in LINK_RE.findall(_body(text)):
        u = u.rstrip(".,)]}>…!?").split("#")[0]
        base, _, qs = u.partition("?")
        keep = [p for p in qs.split("&") if p.startswith("v=")]   # 유튜브 watch?v= 만 남기고 si= 같은 꼬리는 뗀다
        out.add((base.rstrip("/") + ("?" + "&".join(keep) if keep else "")).lower().replace("://www.", "://"))
    return out


def _bare_link(text):
    b = _body(text)
    return bool(LINK_RE.search(b)) and not LINK_RE.sub(" ", b).strip()


def _group_of(store, text, wrote):
    """새 말이 기다리는 묶음에 붙을 자리. 같은 링크를 다시 보냈거나, JOIN_GAP 안에 앞 말을 가리키거나 이어 말하면 그 묶음 번호."""
    w = waiting(store)
    if not w:
        return None
    links = _links(text)
    if links:
        for it in w:
            if links & _links(it["text"]):
                return it["grp"]
    last = max(w, key=lambda r: (r["wrote"] or 0, r["id"]))
    if abs((wrote or time.time()) - (last["wrote"] or 0)) > JOIN_GAP:
        return None
    body = _body(text)
    if FOLLOW_RE.search(body):   # "그거 말고", "취소", "그리고 …": 바로 앞 말을 고치거나 잇는 말
        return last["grp"]
    if POINT_RE.search(body):    # "이 영상", "이거": 가리킬 링크·첨부가 그 묶음에 있을 때만
        media = [it for it in w if it["grp"] == last["grp"] and (LINK_RE.search(_body(it["text"])) or ATT_MARK in str(it["text"] or ""))]
        if media:
            return last["grp"]
    return None


def add(store, text, src="app", why="limit", me=None, reply=None, wrote=None, forced=False, hint=None, grp=None):
    """받아 둔 말 한 줄을 넣고 번호를 돌려준다. grp 가 없으면 붙을 묶음을 찾고, 없으면 새 묶음."""
    ensure(store)
    now = time.time()
    wrote = wrote or now
    with _lock:
        if grp is None:
            grp = _group_of(store, text, wrote)
        hid = store.x("INSERT INTO held(at, wrote, src, text, me, reply, why, forced, hint, grp, state, updated) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
                      (now, wrote, src or "app", text, me, reply, why, 1 if forced else 0, hint, grp, "wait", now))
        if grp is None:
            store.x("UPDATE held SET grp=? WHERE id=?", (hid, hid))
    return hid


def count(store):
    ensure(store)
    return store.q("SELECT COUNT(*) c FROM held WHERE state='wait'")[0]["c"]


# ---------------------------------------------------------------- 받기
def _hm(ts):
    same = time.strftime("%Y%m%d", time.localtime(ts)) == time.strftime("%Y%m%d")
    return time.strftime("%H:%M" if same else "%m월 %d일 %H:%M", time.localtime(ts))


def _until(worker, eng=None):
    """eng 가 풀리는 시각. 모르면 쉬는 AI 가운데 가장 먼저 풀리는 시각, 그것도 없으면 0."""
    now = time.time()
    cool = getattr(worker, "cool", {}) or {}
    mine = cool.get(getattr(eng, "name", ""), 0)
    if mine and mine > now:
        return mine
    t = [v for v in list(cool.values()) + [getattr(worker, "paused_until", 0)] if v and v > now]
    return min(t) if t else 0


def _line(kind, n, label="", until=0):
    if kind == "limit":
        when = " (%s쯤 풀려요)" % _hm(until) if until else ""
        return ("받아 뒀어요. 지금은 %s 사용 한도에 닿아 있어요%s. 풀리면 기다리던 말 %d개를 모아 정리한 뒤 차례로 할게요."
                % (label or "AI", when, n))
    if kind == "join":
        return "앞에 보낸 말과 한 묶음으로 받아 뒀어요. 한도가 풀리면 함께 할게요. (기다리는 말 %d개)" % n
    if kind == "offline":
        return "plop 이 꺼져 있던 동안 받은 말이라 받아 뒀어요. 모아서 정리한 뒤 차례로 할게요."
    return "plop 이 다시 켜지느라 끊긴 말이라 받아 뒀어요. 모아서 정리한 뒤 차례로 다시 할게요."


def take(worker, reply, q, src, forced=False, hint=None, eng=None):
    """worker._talk_one 이 한도로 못 답하게 됐을 때 부른다. 받아 뒀으면 True(실패 줄을 쓰지 않는다)."""
    if not ON:
        return False
    try:
        st = worker.store
        if reply in _sending:
            return False   # 받아 둔 묶음을 보내다 또 한도: run 이 되돌린다
        rows = st.q("SELECT role, many, extra FROM talk WHERE id=?", (reply,))
        if not rows:
            return False
        ex = _extra(rows[0]["extra"])
        if rows[0]["many"] or ex.get("quick") or ex.get("held_send") or ex.get("held"):
            return False
        d = (getattr(worker, "drops", {}) or {}).get(reply)
        hid = add(st, q, src, "limit", me=ex.get("reply_to"), reply=reply, forced=bool(forced or d), hint="drop" if d else hint)
        text = _line("limit", count(st), getattr(eng, "label", ""), _until(worker, eng))
        st.set_talk(reply, text, done=True, failed=False, extra=dict(ex, held=hid))
        st.changed()
        return True
    except Exception as e:
        sys.stderr.write("[hub] held.take: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return False


def join(worker, text, src, mode="auto", want=None, att=""):
    """worker.capture 맨 앞: 기다리는 말을 가리키는 뒤 말이면 같은 묶음으로 받아 두고 /capture 답을, 아니면 None."""
    if not ON:
        return None
    try:
        st = worker.store
        if not count(st):
            return None
        grp = _group_of(st, text, time.time())
        if grp is None:
            return None
        q = text + (att or "")
        me = st.add_talk("me", q)
        reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
        hid = add(st, q, src, "join", me=me, reply=reply, forced=(mode == "ask"), grp=grp)
        st.set_talk(reply, _line("join", count(st)), done=True, extra={"reply_to": me, "held": hid})
        try:
            route_hook = getattr(worker, "_route", None)
            if route_hook:
                route_hook(reply, "talk")
        except Exception as _oops_e:
            oops.note(_oops_e)
        st.changed()
        return {"parts": [], "talk": {"id": me, "reply_id": reply}, "held": hid}
    except Exception as e:
        sys.stderr.write("[hub] held.join: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return None


def offline(worker, text, src="hub", wrote=0, force=False):
    """plop 이 꺼져 있던 동안 쓴 말이면 받아 두고 True. wrote: 쓴 시각(초). force: 꾸러미로 온 것(시각과 상관없이)."""
    if not ON or not str(text or "").strip():
        return False
    try:
        wrote = float(wrote or 0)
    except (TypeError, ValueError):
        wrote = 0
    if not force and (not wrote or wrote >= STARTED - 5):
        return False
    try:
        st = worker.store
        me = st.add_talk("me", text)
        reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
        hid = add(st, text, src, "offline", me=me, reply=reply, wrote=min(wrote or time.time(), time.time()))
        st.set_talk(reply, _line("offline", count(st)), done=True, extra={"reply_to": me, "held": hid})
        st.changed()
        return True
    except Exception as e:
        sys.stderr.write("[hub] held.offline: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return False


def restore(worker):
    """켜질 때 한 번: 보내던 중이던 묶음은 다시 기다림으로, 재시작으로 끊긴 대화는 받아 둔 말로."""
    st = worker.store
    ensure(st)
    now = time.time()
    back = 0
    for r in _rows(st, "state='sent'"):
        if r["sent"]:
            row = st.q("SELECT done, failed FROM talk WHERE id=?", (r["sent"],))
            if row and (row[0]["failed"] or not row[0]["done"]):
                st.x("DELETE FROM talk WHERE id=?", (r["sent"],))
                try:
                    st.x("DELETE FROM thread_items WHERE kind='talk' AND ref=?", (r["sent"],))
                except Exception as _oops_e:
                    oops.note(_oops_e)
            elif row:
                _set(st, [r["id"]], state="done")
                continue
        _set(st, [r["id"]], state="wait", sent=None)
        back += 1
    log = st.get("talk_retry") or {}
    known = set(x["reply"] for x in _rows(st, "reply IS NOT NULL"))
    took = 0
    for r in st.q("SELECT id, extra, many FROM talk WHERE role='hub' AND failed=1 AND text LIKE ? AND at > ? ORDER BY id",
                  (RESTART_TEXT + "%", now - RESTART_WINDOW)):
        ex = _extra(r["extra"])
        if r["id"] in known or str(r["id"]) in log or r["many"] or ex.get("quick") or ex.get("held_send") or ex.get("held"):
            continue
        me_id = ex.get("reply_to")
        mrow = st.q("SELECT * FROM talk WHERE id=? AND role='me'", (me_id,)) if me_id else []
        if not mrow:
            continue
        try:
            import talkretry
            q = talkretry._full_q(mrow[0])
        except Exception:
            q = mrow[0]["text"] or ""
        if not q.strip():
            continue
        hid = add(st, q, "app", "restart", me=me_id, reply=r["id"], wrote=mrow[0]["at"])
        st.set_talk(r["id"], _line("restart", 0), done=True, failed=False, quiet=True, extra=dict(ex, held=hid))
        took += 1
    if back or took:
        st.changed()
    return back, took


# ---------------------------------------------------------------- 정리
def _groups(items):
    out = {}
    for it in sorted(items, key=lambda r: (r["wrote"] or 0, r["id"])):
        out.setdefault(it["grp"] or it["id"], []).append(it)
    return out


def _compose(items):
    """묶음 → (보낼 말, forced, hint). 하나면 받은 그대로, 여럿이면 글은 한 덩어리로(나누기가 다시 가르지 않게), 첨부는 끝에 모은다."""
    if len(items) == 1:
        it = items[0]
        return it["text"], bool(it["forced"]), it["hint"]
    bodies, atts = [], []
    for it in items:
        body, _, tail = str(it["text"] or "").partition(ATT_MARK)
        if body.strip():
            bodies.append(body.strip())
        if tail.strip():
            atts.append(tail.strip())
    q = " ".join(bodies)
    if atts:
        q += ATT_MARK + "\n".join(atts)
    return q, False, None


def _tier(q):
    """1 때가 걸린 것, 2 짧은 물음, 3 링크·자료, 4 큰 일."""
    body = _body(q)
    if URGENT_RE.search(LINK_RE.sub(" ", body)):
        return 1
    if BIG_RE.search(LINK_RE.sub(" ", body)):
        return 4
    if LINK_RE.search(body) or ATT_MARK in str(q or ""):
        return 3
    return 2


def _stale(it, now):
    m = AFTER_RE.search(LINK_RE.sub(" ", _body(it["text"])))
    if not m:
        return ""
    sec = int(m.group(1)) * (60 if m.group(2) == "분" else 3600)
    if (it["wrote"] or now) + sec < now:
        return "말한 때(%s)가 지났어요" % _hm((it["wrote"] or now) + sec)
    return ""


def _brief(text, n=34):
    b = _body(text)
    b = LINK_RE.sub(lambda m: " 유튜브 링크 " if re.search(r"youtu\.?be", m.group(0), re.I) else " 링크 ", b)
    b = re.sub(r"\s+", " ", b).strip() or "첨부"
    return b if len(b) <= n else b[:n - 1].rstrip() + "…"


def _ago(ts, now):
    d = int((now - (ts or now)) // 86400)
    return " (%d일 전)" % d if d >= 1 else ""


def arrange(worker, why=""):
    """기다리는 말을 묶고 접고 건너뛰고 차례를 매긴다. → (차례대로 묶음 목록, 정리 번호)"""
    st = worker.store
    now = time.time()
    items = waiting(st)
    if not items:
        return [], None
    plan, skipped, folded = [], [], []
    for gid, its in _groups(items).items():
        live = []
        for it in its:
            why_old = _stale(it, now)
            if why_old:
                _set(st, [it["id"]], state="skipped", note=why_old)
                skipped.append(it)
            else:
                live.append(it)
        keep, seen = [], set()
        for it in live:
            ls = _links(it["text"])
            if _bare_link(it["text"]) and ls and ls <= seen:
                _set(st, [it["id"]], state="merged", note="같은 링크를 다시 보낸 것이라 앞 말에 합쳤어요")
                folded.append(it)
                continue
            seen |= ls
            keep.append(it)
        if not keep:
            continue
        q, forced, hint = _compose(keep)
        plan.append({"grp": gid, "items": [it["id"] for it in keep], "tier": _tier(q), "pin": max(it["pin"] or 0 for it in keep),
                     "first": keep[0]["wrote"] or 0, "q": q, "forced": forced, "hint": hint, "src": keep[0]["src"] or "app",
                     "reply": keep[0]["reply"], "title": " + ".join(_brief(it["text"], 24 if len(keep) > 1 else 34) for it in keep[:2])
                     + _ago(keep[0]["wrote"], now), "n": len(keep)})
    plan.sort(key=lambda g: (-g["pin"], g["tier"], g["first"]))
    whys = set(it["why"] for it in items)
    why = why or ("limit" if "limit" in whys or "join" in whys else "offline" if "offline" in whys else "restart")
    bid = st.x("INSERT INTO held_batch(at, why, items, plan, state, updated) VALUES(?,?,?,?,?,?)",
               (now, why, json.dumps([it["id"] for it in items]),
                json.dumps([{k: g[k] for k in ("grp", "items", "tier", "title")} for g in plan], ensure_ascii=False), "made", now))
    for n, g in enumerate(plan):
        _set(st, g["items"], tier=g["tier"], batch=bid)
    total = len(items)
    if total >= 2 or skipped or folded:
        head = {"limit": "한도가 풀려서", "offline": "plop 이 꺼져 있던 동안", "restart": "plop 이 다시 켜져서"}.get(why, "")
        lines = ["%s 기다리던 말 %d개를 %d묶음으로 정리했어요. 이 순서로 차례로 할게요." % (head, total, len(plan))]
        for n, g in enumerate(plan, 1):
            lines.append("%d. %s%s" % (n, g["title"], " (말 %d개를 한 묶음으로)" % g["n"] if g["n"] > 1 else ""))
        if folded:
            lines.append("같은 링크를 다시 보낸 것 %d개는 앞 말에 합쳤어요." % len(folded))
        if skipped:
            lines.append("때가 지난 말 %d개는 건너뛰었어요: %s. 필요하면 다시 보내 주세요."
                         % (len(skipped), ", ".join(_brief(it["text"], 20) for it in skipped[:3])))
        tid = st.add_talk("hub", "\n".join(lines).strip(), extra={"held_batch": bid})
        st.x("UPDATE held_batch SET talk=? WHERE id=?", (tid, bid))
        st.changed()
    return plan, bid


# ---------------------------------------------------------------- 나누기
def _ready(worker, q):
    try:
        import talkretry
        return talkretry._ready(worker, q)
    except Exception:
        return True


def _drop_row(st, tid):
    st.x("DELETE FROM talk WHERE id=?", (tid,))
    try:
        st.x("DELETE FROM thread_items WHERE kind='talk' AND ref=?", (tid,))
    except Exception as _oops_e:
        oops.note(_oops_e)


def send(worker, g, wait=WAIT_ANSWER, sleep=time.sleep):
    """묶음 하나를 대화 길로 보내고 답을 기다린다. → 'ok' | 'limit' | 'failed' | 'busy' | 'gone'"""
    st = worker.store
    ids = [r["id"] for r in _rows(st, "state='wait' AND id IN (%s)" % ",".join(str(int(i)) for i in g["items"]))]
    if not ids:
        return "gone"   # 그사이 사람이 뺐다
    new = st.add_talk("hub", "", done=False, extra={"retry_of": g.get("reply"), "held_send": g["grp"]})
    try:
        import talkretry
        if g.get("reply"):
            talkretry._attach_same_thread(st, g["reply"], new)
    except Exception as _oops_e:
        oops.note(_oops_e)
    with _lock:
        _sending[new] = g["grp"]
    _set(st, ids, state="sent", sent=new)
    q, forced, hint = g["q"], g["forced"], g["hint"]
    try:   # 링크·파일만 던진 말, 메모로 적어 달라는 링크는 받을 때와 같이 던지기 길로
        import dropin
        body, _, tail = str(q).partition(ATT_MARK)
        d = dropin.look(body, (ATT_MARK + tail) if tail else "") if dropin.settings()["on"] else None
        memo = False
        if d and not d["bare"]:
            try:
                import linkmemo
                memo = linkmemo.is_memo_link(body)
            except Exception:
                memo = False
        if d and (d["bare"] or memo):
            worker.drops[new] = d if d["bare"] else dict(d, want_action="memo")
            forced, hint = True, "drop"
    except Exception as _oops_e:
        oops.note(_oops_e)
    st.changed()
    worker.talk_q.put((new, q, g.get("src") or "app", bool(forced), None, hint))
    end = time.time() + wait
    row = None
    while time.time() < end:
        sleep(3)
        got = st.q("SELECT text, done, failed, extra FROM talk WHERE id=?", (new,))
        row = got[0] if got else None
        if row is None or row["done"]:
            break
    with _lock:
        _sending.pop(new, None)
    if row is None:
        _set(st, ids, state="wait", sent=None)
        return "gone"
    if not row["done"]:
        _set(st, ids, state="done", note="답이 오래 걸려 기다리지 않고 다음으로 넘어갔어요")
        return "busy"
    if row["failed"] and LIMIT_MARK in (row["text"] or ""):   # 또 한도: 순서 그대로 다시 기다린다(횟수를 깎지 않는다)
        _drop_row(st, new)
        _set(st, ids, state="wait", sent=None)
        st.changed()
        return "limit"
    if row["failed"]:
        tries = max(r["tries"] or 0 for r in _rows(st, "id IN (%s)" % ",".join(str(i) for i in ids))) + 1
        if tries >= MAX_TRIES:
            _set(st, ids, state="failed", tries=tries, note="세 번 해 봤지만 답하지 못했어요")
        else:
            _drop_row(st, new)
            _set(st, ids, state="wait", sent=None, tries=tries)
        st.changed()
        return "failed"
    _set(st, ids, state="done")
    ex = _extra(row["extra"])
    jobs = [j.get("id") if isinstance(j, dict) else j for j in ((ex.get("moved") or ex.get("trace") or {}).get("jobs") or [])]
    jobs = [int(j) for j in jobs if str(j).isdigit()]
    if g.get("tier") == 1 and jobs:
        try:
            st.reorder(jobs)   # 때가 걸린 묶음에서 생긴 일은 일 줄 맨 앞으로
        except Exception as _oops_e:
            oops.note(_oops_e)
    for r in _rows(st, "id IN (%s)" % ",".join(str(i) for i in ids)):
        if r["reply"]:
            old = st.q("SELECT text FROM talk WHERE id=?", (r["reply"],))
            if old and DONE_NOTE.strip() not in (old[0]["text"] or ""):
                st.x("UPDATE talk SET text=? WHERE id=?", ((old[0]["text"] or "") + DONE_NOTE, r["reply"]))
    st.changed()
    return "ok"


def run(worker, plan, bid=None, wait=WAIT_ANSWER, sleep=time.sleep):
    """정리한 차례대로 하나씩. 맡을 AI 가 아직 쉬는 묶음은 건너뛰고(기다림 그대로), 또 한도면 멈춘다."""
    st = worker.store
    out = []
    for g in plan:
        if not _ready(worker, g["q"]):
            out.append((g["grp"], "notready"))
            continue
        got = send(worker, g, wait=wait, sleep=sleep)
        out.append((g["grp"], got))
        if got == "limit":
            break
    if bid:
        st.x("UPDATE held_batch SET state=?, updated=? WHERE id=?", ("done" if all(x[1] in ("ok", "busy", "gone") for x in out) else "part", time.time(), bid))
    return out


def tick(worker, now=None):
    """기다리는 말이 있고 맡을 AI 가 돌아왔으면 GATHER 초 더 모은 뒤 정리하고 나눈다. → run 결과 또는 None"""
    if not ON:
        return None
    st = worker.store
    now = now or time.time()
    items = waiting(st)
    if not items:
        _tick["since"] = 0
        return None
    if not any(_ready(worker, _compose(its)[0]) for its in _groups(items).values()):
        _tick["since"] = 0
        return None
    if not _tick["since"]:
        _tick["since"] = now
    if now - _tick["since"] < GATHER or now - max(it["at"] or 0 for it in items) < QUIET:
        return None
    plan, bid = arrange(worker)
    _tick["since"] = 0
    return run(worker, plan, bid)


def loop(worker):
    while True:
        try:
            tick(worker)
        except Exception as e:
            sys.stderr.write("[hub] held.tick: %s %s\n" % (type(e).__name__, str(e)[:160]))
        time.sleep(EVERY)


# ---------------------------------------------------------------- 보기·고르기
def listing(store, limit=30):
    now = time.time()
    rows = _rows(store, "state IN ('wait','sent') OR (updated > ? AND state IN ('skipped','failed','canceled')) ORDER BY pin DESC, wrote, id LIMIT ?",
                 (now - 86400, limit))
    return [{"id": r["id"], "grp": r["grp"], "state": r["state"], "why": r["why"], "title": _brief(r["text"], 40),
             "at": _hm(r["wrote"] or r["at"]), "note": r["note"] or ""} for r in rows]


def act(store, hid, what):
    rows = _rows(store, "id=?", (int(hid),))
    if not rows:
        return False, "받아 둔 말 목록에 없어요."
    r = rows[0]
    if what == "drop":
        if r["state"] not in ("wait", "skipped", "failed"):
            return False, "이미 보낸 말이라 뺄 수 없어요."
        _set(store, [r["id"]], state="canceled", note="사람이 뺐어요")
    elif what == "first":
        if r["state"] != "wait":
            return False, "기다리는 말만 앞으로 뺄 수 있어요."
        top = store.q("SELECT MAX(pin) m FROM held WHERE state='wait'")[0]["m"] or 0
        store.x("UPDATE held SET pin=?, updated=? WHERE state='wait' AND grp=?", (top + 1, time.time(), r["grp"]))
    elif what == "go":
        if r["state"] not in ("skipped", "failed", "canceled"):
            return False, "건너뛰었거나 뺀 말만 다시 넣을 수 있어요."
        _set(store, [r["id"]], state="wait", tries=0, note=None)
    else:
        return False, "act 는 drop(빼기), first(앞으로), go(다시 넣기) 가운데 하나여야 해요."
    store.changed()
    return True, ""


def install(srv):
    global ON
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad
    ensure(store)
    ON = True
    try:
        back, took = restore(worker)
        if back or took:
            sys.stderr.write("[hub] held: 보내던 묶음 %d개, 끊긴 대화 %d개를 다시 기다림으로\n" % (back, took))
    except Exception as e:
        sys.stderr.write("[hub] held.restore: %s %s\n" % (type(e).__name__, str(e)[:120]))
    def full(out):
        try:
            n = count(store)
            if n:
                out["held"] = {"wait": n, "items": [x for x in listing(store, 10) if x["state"] == "wait"]}
        except Exception as _oops_e:
            oops.note(_oops_e)
    hooks.post(store, "state", full, by="held")

    def r_list(self, qs):
        return {"ok": True, "wait": count(store), "items": listing(store)}

    def r_act(self, qs, hid):
        ok, msg = act(store, int(hid), self.body().get("act"))
        if not ok:
            raise Bad(400, msg)
        return {"ok": True, "items": listing(store)}

    def r_capture_held(self, qs):
        b = self.body(srv.MAX_UPLOAD)
        raw = b.get("items")
        if not isinstance(raw, list) or not 1 <= len(raw) <= 50:
            raise Bad(400, "글은 한 번에 1개부터 50개까지 보낼 수 있어요.")
        src = str(b.get("src") or "phone")[:20]
        numbered = any(isinstance(x, dict) and "rid" in x for x in raw)
        items, seen = [], set()
        for x in raw:
            if not isinstance(x, dict) or not isinstance(x.get("text"), str) or not x["text"].strip():
                raise Bad(400, "비어 있는 글이 있어요.")
            rid = x.get("rid")
            if numbered:
                if not isinstance(rid, str) or not srv.RID.fullmatch(rid) or rid in seen:
                    raise Bad(400, "맡아 둔 글마다 서로 다른 보내기 번호가 필요해요.")
                seen.add(rid)
            try:
                at = float(x.get("at") or 0)
                if not 0 <= at < 1e12:
                    raise ValueError()
            except (TypeError, ValueError, OverflowError):
                raise Bad(400, "글을 쓴 시각을 확인해 주세요.")
            items.append((at, x["text"], rid))
        if len(items) == 1 and not numbered:
            return worker.capture(items[0][1], src, "auto")

        def accept(text, at):
            if not offline(worker, text, src, at or time.time(), force=True):
                raise RuntimeError("offline receipt not confirmed")
            return {"held": True}

        accepted = []
        for at, text, rid in sorted(items, key=lambda it: it[0]):
            if numbered:
                # 다음 연결에서 꾸러미 구성이 달라져도 글마다 원래 번호로 확인한다.
                srv.SENT.run(rid, {"held": text, "at": at, "src": src}, lambda: accept(text, at))
                accepted.append(rid)
            elif offline(worker, text, src, at or time.time(), force=True):
                accepted.append(None)
        result = {"ok": True, "held": len(accepted), "wait": count(store)}
        if numbered:
            result["accepted"] = accepted
        return result
    srv.ROUTES[:0] = [(r"/held", "GET", r_list), (r"/held/(\d+)", "POST", r_act), (r"/capture/held", "POST", r_capture_held)]
    threading.Thread(target=loop, args=(worker,), daemon=True, name="held").start()
