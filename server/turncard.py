# -*- coding: utf-8 -*-
"""내 차례 카드 한 벌 (turn-1223): 어디서 보든 같은 카드, 같은 단추.

카드 한 장의 모양은 flow 의 need 와 같다. 스레드·받은 편지함·/state 의 asks[].card 가 모두 이 모양으로 나간다.
  text   무엇을 해도 되는지 한 문장             line   누르면 생기는 일 한 줄(note 는 옛 앱이 읽는 같은 글)
  detail 접어 둘 원래 명령·주소                 detail_label 그 이름(명령·주소·파일·내용)
  grave  누르면 잃는 것이 있는 일. line 을 또렷하게 보인다
  acts   단추는 둘이다. 첫째가 부탁한 일을 나아가게 하는 것(오른쪽, 검정), 둘째가 거절·미루기(왼쪽)
         place "more" 는 작은 글로 두고, place "after" 는 그리지 않는다(허용한 뒤에 "이번만으로" 바꾼다. 옛 앱은 단추로 그린다)
  until  이때까지 답이 없으면 지나간다            batch  "모두 이번만"에 드는가
  write  선택지에 없는 답을 쓰는 한 줄           hold   5초 기다리는 중
  close  X 를 누르면 부를 것(AI 가 멈춰서 기다리는 물음에는 없다. 거절이 닫기다)

주소
  POST /ask/N {…, "after": 5}                          밖으로 보내는 일은 5초 뒤에 한다 → 답에 hold
  POST /ask/N/undo                                     그 5초 안에 취소. 카드가 그대로 남는다
  POST /ask/N/once                                     방금 한 허용을 기억하지 않게 한다. 허용의 답이나 hold 에 once 로 온다
  POST /ask/N/again                                    답이 없어 건너뛴 일을 허용하고 다시 하게 한다
  POST /threads/N/need/close {"ref": …, "undo"?: true} 카드를 내 차례에서 뺀다
  POST /msg/N/close {"undo"?: true}                    답을 기다리는 글을 내 차례에서 뺀다
"""
import copy
import hashlib
import json
import re
import threading
import time
from datetime import datetime

import flow
import hooks
import oops
import plainask
import remember

HOLD_SEC = 5
UNTIL_MAX = 6 * 3600        # 이보다 먼 때는 말하지 않는다(며칠 뒤에 내려가는 카드)
MISSED_SEC = 24 * 3600      # 답 없이 지나간 물음을 다시 할 수 있는 동안
DIRECT = ("플롭 직접 전송", "플롭 본문 변경")
ALONE = ("중요한 작업", "키", "올리기", "고르기", "시작 전", "마지막 확인") + DIRECT   # "모두 이번만"에 들지 않는 카드(server.r_asks_selected 와 같음)
GONE = re.compile("덮어써|사라져|사라질|되돌릴 수 없")   # 누르면 잃는 것이 있다고 적힌 카드
NO_ACTS = ("later", "skip", "drop")
_held = {}                  # 5초 기다리는 답: 확인 번호 → {"until", "text", "timer"}
_lock = threading.RLock()


# ------------------------------------------------------------ 카드
def _body(n, **more):
    return {"path": "/ask/%d" % n, "body": more}


def _question(title):
    t = flow.plain(title, 80).rstrip(".")
    return t if t.endswith(("?", "요", "다")) and not re.search(r"(?:까|나|가|래)요$", t) else t + "?"


def ask_card(a, more=None):
    """확인 한 줄(asks) → 카드. 스레드의 카드와 같은 함수로 만든다."""
    a = dict(a)
    m = flow._more(a) if more is None else more
    if a["kind"] == "고르기":
        import choice
        return _ask(choice.need_of(a), a, m) if choice.is_choice(a) else None
    ship = m.get("ship") or a["kind"] == "올리기"
    return _ask(flow.ship_need(a, m) if ship else flow.ask_need(a, m), a, m)


def _ask(need, a, m):
    """확인 카드에 새 칸을 얹는다. 말은 plainask 가, 단추는 허락을 기억할 수 있는지가 정한다."""
    n, kind, now = a["id"], a["kind"], time.time()
    if kind == "마지막 확인":   # super-end-1225
        import lastask
        out = lastask.need_of(a, m)
        return dict(out, hold=_hold_public(n, _held[n])) if n in _held else out
    out = dict(need)
    line, detail, label, said, acts = need.get("note"), m.get("detail"), "명령", None, need["acts"]
    if a["tool_name"]:
        said = plainask.of_row(a, m)
        if said:
            out["text"], line, label = said["text"], said["line"], said["label"]
        else:
            out["text"], line = _question(a["title"]), m.get("say") or m.get("if_yes")
    elif kind == "고르기":
        out["write"] = {"path": "/ask/%d" % n, "body": {}, "key": "text", "hint": "다르게 쓰기"}
    elif kind == "올리기":
        out["text"], line = "올릴까요?", (m.get("does") or [""])[0] or a["what"]
    elif kind == "시작 전":
        rows = [r for r in m.get("brief") or [] if isinstance(r, dict) and r.get("v")]
        import brief
        out["text"], line, detail = brief.words(a, m)
        label = "자세히"
    elif kind == "키":
        out["text"], line, label = _question(a["title"]), "키 값은 AI에게 보이지 않아요.", "주소"
        acts = [{"id": "allow", "label": "빌려주기", "call": _body(n, allow=True)}, acts[1],
                {"id": "once", "label": "이번만", "place": "after", "call": _body(n, allow=True, note="once")},
                {"id": "always", "label": "늘 빌려주기", "place": "more", "call": _body(n, allow=True, note="always")}]
        if m.get("if_yes") == "이번만":   # 쓸 때마다 묻기로 한 키
            acts = [dict(acts[0], call=_body(n, allow=True, note="once")), acts[1]]
    else:   # 도구 없이 글로만 온 확인: 물음을 되풀이하지 않는 첫 말이 한 줄, 나머지는 펼쳐 본다
        out["text"], label = _question(a["title"]), "내용"
        say, (first, _, rest) = str(m.get("say") or m.get("if_yes") or ""), str(a["what"] or "").strip().partition("\n")
        if kind in DIRECT:   # 받는 사람과 제목은 펼치지 않아도 보이게
            rows = [r.split("  ", 1)[1].strip() for r in str(a["what"] or "").split("\n") if r.startswith(("받는 사람  ", "제목  ", "파일  "))]
            line, detail = " · ".join(rows) or first, detail or a["what"]
        elif a["mac"] and a["blocking"]:   # 이 일 동안만 켜는 Mac 앱 조작
            line, detail = str(a["why"] or say).split(". ")[-1], a["what"]
        elif kind == "estimate" or not say or out["text"].startswith(say):
            line, detail = first or a["why"], detail or rest
        else:
            line, detail = say, detail or a["what"]
        yes, no = {"estimate": ("시작", "그만두기")}.get(kind) or (("했어요", "나중에") if a["mac"] and not a["blocking"] else (None, None))
        acts = [dict(acts[0], label=yes or acts[0]["label"]), dict(acts[1], label=no or acts[1]["label"])]
    if a["tool_name"]:
        if a["sig"] and kind != "중요한 작업" and not a["mac"]:
            acts = acts + [{"id": "once", "label": "이번만", "place": "after", "call": _body(n, allow=True, scope="once")}]
    sends = bool(said and said["out"]) or kind in ("올리기", DIRECT[0])
    if sends:
        acts = [_later(x) for x in acts]
    gone = bool(GONE.search(line or "")) and "보낸 것" not in line   # 보내는 것은 5초 안에 취소할 수 있다
    if gone:
        out["grave"] = True
    will = plainask.will(said["text"]) if said and (gone or said["out"]) else None
    if will:   # 밖으로 나가거나 잃는 일은 단추가 그 일을 말한다
        out["text"] = will[0]
        acts = [dict(acts[0], label=will[1]), dict(acts[1], label="그만두기")] + acts[2:]
    out["acts"] = acts
    if line:
        out["line"] = out["note"] = "\n".join(flow.plain(x, 200) for x in line.split("\n"))
    if detail and str(detail).strip() not in (out["text"], line):
        out["detail"], out["detail_label"] = str(detail).strip()[:1500], label
    if a["blocking"] and a["expires"] and 0 < a["expires"] - now < UNTIL_MAX:
        out["until"] = int(a["expires"])
    if a["tool_name"] and not a["mac"] and kind not in ALONE and not sends and not m.get("src"):
        out["batch"] = True
    if not a["blocking"]:
        out["close"] = _body(n, allow=False)
    h = _held.get(n)
    if h:
        out["hold"] = _hold_public(n, h)
    return out


def _later(act):
    """밖으로 보내는 허용은 5초 뒤에. 거절은 바로."""
    call = act.get("call") or {}
    if (call.get("body") or {}).get("allow") is not True:
        return act
    return dict(act, call=dict(call, body=dict(call["body"], after=HOLD_SEC)))


SNOOZE = (("내일 아침", "내일 아침 8시"), ("오늘 저녁", "오늘 저녁 7시"), ("다음 주 월요일", "다음 주 월요일 아침 8시"))


def snooze(tid):
    """카드를 미룰 수 있는 때. 첫째는 한 번 눌러 미루는 때, 나머지는 바꿀 때. 지난 때와 같은 때는 뺀다. 누르면 POST /threads/N/later {until}."""
    import when
    now = datetime.now()
    at = {}
    for label, until in SNOOZE:
        got = when.read(until, now)
        if got:
            at.setdefault(got["next"], {"label": label, "until": until})
    return {"path": "/threads/%d/later" % int(tid), "options": list(at.values())}


def dress(store, need, tid):
    """flow 가 고른 카드 한 장에 새 칸을 얹는다. 때가 지나면 스스로 지나가는 카드는 미룰 수 없다."""
    out = _dress(store, need, tid)
    if out.get("kind") != "memo" and not out.get("until") and not out.get("hold"):   # 메모는 '나중에'와 '내일 알려 주기'가 따로 있다
        out["later"] = snooze(tid)
    return out


def _dress(store, need, tid):
    ref = str(need.get("ref") or "")
    kind, _, num = ref.partition(":")
    if kind == "ask" and need["kind"] != "missed" and num.isdigit():
        a = store.ask(int(num))
        if a:
            got = _ask(need, a, flow._more(a))
            return dict(got, sub=need["sub"] if need["kind"] == "ship" and need.get("sub") else got["text"])
    out = dict(need)
    if need["kind"] == "check":
        out["close"] = {"path": "/mine/%s/drop" % num, "body": {}, "undo": {"path": "/mine/%s" % num, "body": {"done": False}}}
        return out
    if need.get("note") and not need.get("where") and not str(need["note"]).endswith("끝내지 못하고 멈췄어요."):   # 제목과 같은 말
        out.setdefault("line", need["note"])
    no = next((x for x in need.get("acts") or [] if x.get("id") in NO_ACTS and x.get("call")), None)
    if no and need["kind"] != "merge":
        out["close"] = dict(no["call"])
    elif ref:
        path = "/threads/%d/need/close" % int(tid)
        out["close"] = {"path": path, "body": {"ref": ref}, "undo": {"path": path, "body": {"ref": ref, "undo": True}}}
    return out


# ------------------------------------------------------------ X: 내 차례에서 빼기
def looked(store, jid):
    """카드에 답했거나 닫았으면 그 결과를 본 것이다. 내 차례에서 빠진 스레드가 '새 결과'로 다시 나오지 않게 한다."""
    j = store.job(int(jid)) if jid else None
    if j and j["status"] in ("done", "failed", "canceled"):
        import dispatch
        tid = dispatch.mapped(store, "job", j["id"])
        if tid:
            flow.seen(store, tid)


def close_need(store, ref, undo=False):
    with _lock:
        d = dict(store.get(flow.CLOSED) or {})
        d.pop(ref, None)
        if not undo:
            d[ref] = time.time()
        store.set(flow.CLOSED, dict(list(d.items())[-300:]))
    flow.bump()
    store.changed()


def close_msg(store, mid, undo=False):
    """답을 기다리는 글을 내 차례에서 뺀다. 묻던 쪽에는 답이 없는 것으로 남는다. → 바뀌었나"""
    with store.cond:
        r = store.q("SELECT status, expires FROM msgs WHERE id=? AND dir='in'", (int(mid),))
        was, now = ("closed", "waiting") if undo else ("waiting", "closed")
        if not r or r[0]["status"] != was or (undo and r[0]["expires"] is not None and time.time() >= r[0]["expires"]):
            return False
        store.x("UPDATE msgs SET status=?, read=1 WHERE id=?", (now, int(mid)))
        store.cond.notify_all()
    if not undo:
        store.notify("clear", "", "", {"nids": ["msg-%d" % int(mid)]})
    flow.bump()
    store.changed()
    return True


# ------------------------------------------------------------ 5초 안에 취소
def _hold_public(n, h):
    return {"left": round(max(0, h["until"] - time.time()), 1), "until": h["until"], "text": h["text"],
            "undo": {"path": "/ask/%d/undo" % n, "body": {}}, **({"once": once_call(n)} if h["sig"] else {})}


def once_call(n):
    return {"path": "/ask/%d/once" % n, "body": {}}


def _hold_text(a):
    """'GitHub에 올려도 될까요?' → '{n}초 뒤에 올려요'"""
    if a["kind"] == "마지막 확인":
        import lastwords
        return "{n}초 뒤에 %s" % lastwords.YES.get(flow._more(a).get("yes_label"), "시작해요")
    m = re.search(r"(\S+)도 될까요\?$", (plainask.of_row(a, flow._more(a)) or {}).get("text") or "" if a["tool_name"] else "")
    return "{n}초 뒤에 %s" % (m.group(1) + "요" if m else "올려요" if a["kind"] == "올리기" else "보내요")


def hold(store, a, sec, run):
    """허락한 일을 sec 초 뒤에 한다. 그 안에 취소하면 아무 일도 없던 것이 된다."""
    n = a["id"]

    def go():
        with _lock:
            if _held.pop(n, None) is None:
                return
        with oops.quiet():
            run()
        flow.bump()
        store.changed()
    with _lock:
        if n not in _held:
            t = threading.Timer(sec, go)
            t.daemon = True
            _held[n] = {"until": time.time() + sec, "text": _hold_text(a), "sig": a["sig"], "timer": t}
            t.start()
        h = _held[n]
    flow.bump()
    store.changed()
    return _hold_public(n, h)


def unhold(store, n):
    with _lock:
        h = _held.pop(int(n), None)
    if not h:
        return False
    h["timer"].cancel()
    flow.bump()
    store.changed()
    return True


# ------------------------------------------------------------ 답이 없어 건너뛴 일
AGAIN = "ask_again"         # 다시 하기로 허락한 동작: {열쇠: 이때까지}


def _again_key(job_id, tool, ti):
    ti = ti if isinstance(ti, dict) else {}
    what = " ".join(str(ti.get("command") or "").split()) or json.dumps(ti, ensure_ascii=False, sort_keys=True)
    return hashlib.sha1(("%s\n%s\n%s" % (job_id, tool, what)).encode("utf-8", "replace")).hexdigest()[:20]


def take_again(store, job_id, tool, ti):
    """사람이 '다시 하기'로 허락한 바로 그 동작이면 한 번 쓰고 지운다."""
    d = dict(store.get(AGAIN) or {})
    until = d.pop(_again_key(job_id, tool, ti), None)
    if until is None:
        return False
    store.set(AGAIN, d)
    return float(until) > time.time()


_MISSED = "FROM asks WHERE status='expired' AND blocking=1 AND tool_name IS NOT NULL AND decided>=expires AND decided>? AND job_id "   # 일을 멈춰서 거둔 것은 빼고


_missed_seen = [None, frozenset()]


def missed_jobs(store):
    """답을 못 받고 지나간 물음이 있는 일들. 스레드마다 부르므로 DB 가 그대로면 다시 묻지 않는다(때는 한 시간 단위로 자른다)."""
    since = (time.time() - MISSED_SEC) // 3600 * 3600
    stamp = store.db.stamp()
    if stamp is None or _missed_seen[0] != (stamp, since):
        _missed_seen[1] = frozenset(r[0] for r in store.q("SELECT DISTINCT job_id " + _MISSED + "IS NOT NULL", (since,)))
        _missed_seen[0] = (stamp, since)
    return _missed_seen[1]


def missed_of(store, ids):
    """이 일들에서 답을 못 받고 지나간 물음(가장 나중 것부터)."""
    ids = sorted(missed_jobs(store).intersection(ids))
    rows = store.q("SELECT * %sIN (%s) ORDER BY id DESC" % (_MISSED, ",".join("?" * len(ids))), (time.time() - MISSED_SEC, *ids)) if ids else []
    got = {}
    for a in rows:
        a = dict(a)
        key = _again_key(a["job_id"], a["tool_name"], json.loads(a["tool_input"] or "{}"))
        if key in got or store.q("SELECT 1 FROM asks WHERE job_id=? AND id>? AND status='allowed' AND tool_name=? AND tool_input=? LIMIT 1",
                                 (a["job_id"], a["id"], a["tool_name"], a["tool_input"])):
            continue   # 뒤에 다시 물어 허락했다
        got[key] = a
    return list(got.values())


def missed_need(a):
    p = plainask.of_row(a, flow._more(a)) or {}
    text = "답이 없어서 건너뛰었어요"
    return {"kind": "missed", "text": text, "sub": text, "note": " · ".join(x for x in (plainask.noun(p.get("text") or a["title"]), p.get("line")) if x),
            "acts": [{"id": "again", "label": "다시 하기", "call": {"path": "/ask/%d/again" % a["id"], "body": {}}}],
            "ref": "ask:%d" % a["id"], "step": "다시 하기"}


def again(store, worker, a):
    """건너뛴 일을 허락하고, 그 일에 이어서 다시 하게 한다. → 이어 하게 했나"""
    j = store.job(a["job_id"]) if a.get("job_id") else None
    if not j or j["status"] not in ("done", "failed"):
        return False
    ti = json.loads(a["tool_input"] or "{}")
    d = {k: v for k, v in (store.get(AGAIN) or {}).items() if float(v) > time.time()}
    d[_again_key(j["id"], a["tool_name"], ti)] = time.time() + MISSED_SEC
    store.set(AGAIN, dict(list(d.items())[-100:]))
    p = plainask.of_row(a, flow._more(a)) or {}
    text = ("앞서 '%s'에 답이 없어서 건너뛴 동작을 사용자가 방금 허락했다. 아래 동작을 글자 그대로 한 번 다시 하고(이미 됐으면 하지 않는다), "
            "그 때문에 못 한 것을 마저 끝낸 뒤 같은 형식으로 끝맺어라.\n%s" % (plainask.noun(p.get("text") or a["title"]), ti.get("command") or json.dumps(ti, ensure_ascii=False)))[:4000]
    if not follow(store, worker, j, text, "건너뛴 일 다시 하기"):
        return False
    close_need(store, "ask:%d" % a["id"])
    return True


def follow(store, worker, j, text, label):
    """끝난 일을 이어서 시킨다. label 은 단계 이름. → 시켰나"""
    if not store.requeue_followup(j, text, label=label, **({"error": None} if j["status"] == "failed" else {})):
        return False
    with oops.quiet():
        import dispatch
        dispatch.touch_job_thread(store, j.get("parent") or j["id"])
    flow.bump()
    store.changed()
    worker.wake.set()
    return True


# ------------------------------------------------------------ flow 가 부르는 것: 다른 카드가 없을 때 남은 것
def leftover(store, jobs, fam):
    """원본에 못 들어간 일이 먼저, 그다음 답이 없어 건너뛴 일."""
    last = jobs[-1]
    with oops.quiet():
        import landed
        need = landed.need_of(store, fam)
        if need and not flow.closed(store, need["ref"], need.pop("since", 0)):
            return need
    for a in missed_of(store, landed.pieces(store, last)):
        if _matters(a, last) and not flow.closed(store, "ask:%d" % a["id"], a["decided"]):
            return missed_need(a)
    return None


def _matters(a, j):
    """내 차례로 올릴 만한가: 밖으로 내보내려던 일이거나, 그 때문에 일이 멈췄거나, 못 한 것이 남았거나."""
    if j["status"] == "failed" or (plainask.of_row(a, flow._more(a)) or {}).get("out"):
        return True
    import dispatch
    return bool((dispatch._report(j) or {}).get("missed"))


def candidates(store):
    """leftover 가 카드를 낼 수 있는 일들. 받은 편지함이 이 일들의 스레드를 함께 본다."""
    ids = set(missed_jobs(store))
    with oops.quiet():
        import landed
        ids |= landed.held_jobs()
    return ids


# ------------------------------------------------------------ 붙이기
def install(srv):
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad

    def state(out):
        """/state 의 확인마다 카드 한 장과 제 스레드. 스레드가 없는 물음도, 한 스레드에 둘 이상인 물음도 같은 카드로 그린다."""
        for a in out.get("asks") or []:
            with oops.quiet():
                row = store.ask(a["id"])
                a["card"] = ask_card(row)
                tid = flow._thread_of_job(store, row["job_id"])
                if tid:
                    a["thread"] = tid
        return out
    hooks.post(store, "state", state, by="turncard")

    raw_more = flow.me_more

    def me_more(st, me, msgs=None):
        out = raw_more(st, me, msgs)
        with oops.quiet():   # 한 스레드가 여럿을 물으면 카드마다 하나씩 센다. 스레드의 카드(need)는 그중 하나뿐이다
            shown = {str((t.get("need") or {}).get("ref")): t["id"] for t in me} | {"ask:%s" % x["id"]: 0 for x in out if x["kind"] == "ask"}
            mine = {int(t["id"]) for t in me}
            for a in st.q("SELECT id, job_id, title, created FROM asks WHERE status='pending' AND job_id IS NOT NULL AND (expires IS NULL OR expires>?) ORDER BY id", (time.time(),)):
                if "ask:%d" % a["id"] not in shown and flow._thread_of_job(st, a["job_id"]) in mine:
                    out.append({"kind": "ask", "id": a["id"], "title": flow.plain(a["title"], 80), "thread": flow._thread_of_job(st, a["job_id"]),
                                "at": time.strftime("%Y-%m-%d %H:%M", time.localtime(a["created"])), "key": "ask:%d" % a["id"]})
        for x in out:
            with oops.quiet():
                if x["kind"] == "ask":
                    x["card"] = ask_card(st.ask(x["id"]))
                elif x["kind"] == "msg":
                    path = "/msg/%d/close" % x["id"]
                    x["close"] = {"path": path, "body": {}, "undo": {"path": path, "body": {"undo": True}}}
        return out
    flow.me_more = me_more

    def answered(orig, job_of):
        """답이 먹힌 뒤에 그 스레드를 본 것으로 한다."""
        def r(h, qs, *g):
            out = orig(h, qs, *g)
            if isinstance(out, dict) and out.get("ok") and not out.get("hold"):
                with oops.quiet():
                    looked(store, job_of(g[0]))
            return out
        return r

    def ask_route(orig):
        def r_ask(h, qs, aid):
            d, n = h.body(), int(aid)
            sec = d.pop("after", None)
            if d.get("allow") is False and unhold(store, n):
                pass   # 5초 안에 거절로 바꿨다
            if d.get("allow") is True and isinstance(sec, (int, float)) and 0 < sec <= 10:
                a = store.ask(n)
                if a and a["status"] == "pending" and (a["expires"] is None or a["expires"] - time.time() > sec + 1):
                    later = copy.copy(h)
                    later.body = lambda *x, **k: dict(d)
                    return {"ok": True, "hold": hold(store, a, sec, lambda: orig(later, qs, aid))}
            h.body = lambda *x, **k: d
            out = orig(h, qs, aid)
            if isinstance(out, dict) and out.pop("remembered", False):
                out["once"] = once_call(n)
            return out
        return r_ask
    def mine_job(mid):
        m = store.mine(int(str(mid).lstrip("m"))) or {}
        return m.get("job_id") if m.get("status") in ("done", "dropped") else None   # 되돌리기(open)는 그대로 둔다

    for i, r in enumerate(srv.ROUTES):
        if r[1] == "POST" and r[0] == r"/ask/(\d+)":
            srv.ROUTES[i] = (r[0], r[1], ask_route(answered(r[2], lambda n: (store.ask(int(n)) or {}).get("job_id"))))
        elif r[1] == "POST" and r[0] in (r"/mine/(m?\d+)", r"/mine/(m?\d+)/drop"):
            srv.ROUTES[i] = (r[0], r[1], answered(r[2], mine_job))
        elif r[1] == "POST" and r[0].startswith(r"/site/(\d+)/"):
            srv.ROUTES[i] = (r[0], r[1], answered(r[2], int))

    def r_undo(h, qs, aid):
        h.body()
        if not unhold(store, aid):
            raise Bad(409, "벌써 보냈어요.")
        return {"ok": True, "say": "취소했어요"}

    def r_once(h, qs, aid):
        h.body()
        if not remember.unlearn(store, int(aid)):
            raise Bad(409, "기억한 것이 없어요.")
        return {"ok": True, "say": "이번만 허용했어요"}

    def r_again(h, qs, aid):
        h.body()
        a = store.ask(int(aid))
        if not a or a["status"] != "expired" or not a["tool_name"] or not again(store, worker, a):
            raise Bad(409, "지금은 다시 할 수 없어요.")
        return {"ok": True, "say": "다시 하고 있어요"}

    def r_need_close(h, qs, tid):
        d = h.body()
        ref, undo = str(d.get("ref") or ""), d.get("undo") is True
        if not re.fullmatch(r"(?:job|ask|site):\d{1,12}", ref):
            raise Bad(400, "닫을 수 없는 카드예요.")
        close_need(store, ref, undo)
        if not undo:
            flow.seen(store, int(tid))
        return {"ok": True, "say": "다시 내 차례에 뒀어요" if undo else "내 차례에서 뺐어요"}

    def r_msg_close(h, qs, mid):
        undo = h.body().get("undo") is True
        if not close_msg(store, mid, undo):
            raise Bad(409, "이미 답했거나 끝난 물음이에요.")
        return {"ok": True, "say": "다시 내 차례에 뒀어요" if undo else "내 차례에서 뺐어요"}

    srv.ROUTES += [(r"/ask/(\d+)/undo", "POST", r_undo), (r"/ask/(\d+)/again", "POST", r_again), (r"/ask/(\d+)/once", "POST", r_once),
                   (r"/threads/(\d+)/need/close", "POST", r_need_close), (r"/msg/(\d+)/close", "POST", r_msg_close)]
