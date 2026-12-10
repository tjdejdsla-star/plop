# -*- coding: utf-8 -*-
"""한도·서버 재시작 때문에 답하지 못한 대화(링크·첨부·가벼운 부탁 포함)를, AI 가 다시 쓸 수 있게 되면 저절로 다시 답한다.

2026-12-03 사용자: 보낸 링크 7개 중 6개가 한도·재시작으로 "다시 물어봐 주세요"로 끝나 그대로 묻혔다 → "다시 요약하게 바꿔".
2026-12-06 플롭-460:
- 주간 한도 소진(최대 7일) 뒤에 풀려도 놓치지 않게 WINDOW 를 7일로 늘렸다.
- 재시도할 때 또 한도에 걸려도 시도 횟수(n)를 소모하지 않아 영구 포기되지 않는다.
- 유료 AI 가 모두 한도로 쉬는 중 로컬 모델만 남았을 때 링크·보류 요청을 로컬로 소모해 버리지 않고 유료 AI 가 풀릴 때까지 기다린다.
- 첨부(att), 링크 던지기(dropin), 원래 스레드 연결을 그대로 복원해 재시도하고, 실패한 가벼운 일(quick)은 잡 자체를 다시 줄에 세운다.
- 쿨다운 해제·계정 전환·한도 만료 시 wake(reset_gap=True) 로 기다림 없이 즉시 깨어난다.

- 대상: 최근 7일, plop 답 줄이 실패(한도·재시작·잠시 뒤)로 끝난 것.
  kv talk_retry_force 에 답 줄 번호를 넣으면 실패가 아니어도 한 번 다시 한다(예: 못 읽던 인스타 공유 주소).
- 다시 할 때: 대화 맨 아래에 새 답 줄을 만들어 같은 말로 다시 묻는다(예전 줄은 위에 묻혀 안 보이므로).
  또 한도에 걸리면 새 줄은 지우고(횟수도 되돌려) 다음 차례로 미룬다(실패 줄이 쌓이지 않게). 되면 예전 줄 끝에 "아래에 다시 답했어요".
- 한 줄에 비한도 실패 세 번까지, 평상시 30분 간격(한도 회복 신호가 오면 간격 무시). 한 번에 하나씩.
- 기록: kv talk_retry {답 줄 번호: {n, at, new, ok}}.
"""
from __future__ import annotations
import oops  # c1-1210
import json, re, threading, time

LINK_RE = re.compile(r"https?://\S+", re.I)
ATT_MARK = "\n\n[첨부]\n"
FAIL_MARKS = ("사용 한도에 닿아", "서버가 다시 켜져서 답이 끊겼어요", "답하지 못했어요. 잠시 뒤")
LIMIT_MARKS = ("사용 한도에 닿아",)
WINDOW = 7 * 86400   # 주간 한도 소진 후 회복까지 놓치지 않도록 7일
EVERY = 600          # 10분마다 살핀다 (한도 회복 신호가 오면 즉시 깨어남)
FIRST = 180          # 서버가 켜지고 3분 뒤 처음
GAP = 1800           # 같은 줄은 평상시 30분 간격
MAX_TRIES = 3
WAIT_ANSWER = 20 * 60
NOTE = "\n\n(한도가 풀려 대화 아래쪽에 다시 답했어요)"
LIMIT_TAIL = " 한도가 풀리면 저절로 다시 읽고 답할게요."
LIMIT_TAIL_PLAIN = " 한도가 풀리면 저절로 다시 답할게요."

_wake = threading.Event()
_reset_gap = threading.Event()
_tick_lock = threading.Lock()


def wake(reset_gap=False):
    """한도 해제·계정 전환·쿨다운 만료 시 잠든 재시도 고리를 즉시 깨운다."""
    if reset_gap:
        _reset_gap.set()
    _wake.set()


def _row(store, sql, args):
    rows = store.q(sql, args)
    return rows[0] if rows else None


def _extra(raw):
    if isinstance(raw, dict):
        return raw
    try:
        v = json.loads(raw or "{}")
        return v if isinstance(v, dict) else {}
    except (ValueError, TypeError):
        return {}


def has_link(text):
    return bool(LINK_RE.search(str(text or "").split("\n\n[첨부]\n")[0]))


def _log(store):
    d = store.get("talk_retry") or {}
    return d if isinstance(d, dict) else {}


def _full_q(me_row):
    text = str(me_row["text"] or "")
    if ATT_MARK in text:
        return text
    ex = _extra(me_row["extra"]) if "extra" in me_row.keys() else {}
    raw_att = ex.get("_att_raw")
    if raw_att:
        return text + ATT_MARK + str(raw_att)
    pics_raw = me_row["pics"] if "pics" in me_row.keys() else None
    if pics_raw:
        try:
            pics = json.loads(pics_raw) if isinstance(pics_raw, str) else pics_raw
        except (ValueError, TypeError):
            pics = []
        if pics:
            try:
                import os, config, worker as _w
                base = os.path.join(_w.WORK_DIR, config.workshop(), "첨부")
                lines = ["- 사진: " + os.path.join(base, p) for p in pics if p]
                if lines:
                    return text + ATT_MARK + "\n".join(lines)
            except Exception as _oops_e:
                oops.note(_oops_e)
    att = me_row["att"] if "att" in me_row.keys() else None
    if att and str(att).lstrip().startswith(("- 사진:", "- 음성:", "- 문서:", "- 영상")):
        return text + ATT_MARK + str(att)
    return text


def candidates(store, now=None, ignore_gap=False):
    """→ [(답 줄 번호, 내 말)] 다시 할 차례인 것, 오래된 것부터."""
    now = now or time.time()
    cutoff = now - WINDOW
    # 내 말이 창 경계 바로 직전에 있고 답이 창 안에 있는 경우도 놓치지 않게 1시간 여유 있게 읽는다
    rows = store.q("SELECT id, role, text, att, pics, failed, at, extra FROM talk WHERE at > ? ORDER BY id", (cutoff - 3600,))
    log, force = _log(store), set(int(x) for x in (store.get("talk_retry_force") or []) if str(x).isdigit())
    made = set()
    for v in log.values():
        made.update(v.get("new") or [])
    me_by_id = {r["id"]: r for r in rows if r["role"] == "me"}
    out, last_me = [], None
    for r in rows:
        if r["role"] == "me":
            last_me = r
            continue
        if r["role"] != "hub" or r["id"] in made:
            continue
        ex = _extra(r["extra"])
        if ex.get("held") or ex.get("held_send"):
            continue   # 플롭-481: 받아 둔 말(held.py)이 맡는 줄은 여기서 다시 하지 않는다
        src_me = me_by_id.get(ex.get("reply_to")) or last_me
        if src_me is None:
            continue
        if r["at"] <= cutoff and r["id"] not in force:
            continue
        text = r["text"] or ""
        # 12-03: 링크 없는 말도 한도·재시작으로 못 답했으면 다시 한다(홈 조명 앱 기획 talk 679 가 빠졌음). force 는 링크와 상관없이.
        if not ((r["failed"] and any(m in text for m in FAIL_MARKS)) or r["id"] in force):
            continue
        qinfo = ex.get("quick") if isinstance(ex.get("quick"), dict) else None
        if qinfo and qinfo.get("job"):
            j = store.job(int(qinfo["job"]))
            if j and j.get("status") in ("planning", "queued", "running", "done"):
                continue   # 이미 대기 중이거나 끝난 가벼운 일은 중복 재시도하지 않는다
        rec = log.get(str(r["id"])) or {}
        if rec.get("ok") or rec.get("n", 0) >= MAX_TRIES:
            continue
        if not ignore_gap and now - rec.get("at", 0) < GAP:
            continue
        out.append((r["id"], _full_q(src_me)))
    return out


def _req_for(q):
    """이 요청을 제대로 처리하는 데 필요한 능력(web·see·hear)."""
    try:
        import dropin, route
        base = route.request(q, role="talk")
        d = dropin.look(q) if dropin.settings()["on"] else None
        if d and d.get("bare"):
            return dropin.req(d, q)
        return dropin.need(q, base)
    except Exception:
        return {"web": has_link(q)}


def _can_handle(eng, model, req):
    try:
        import route
        card = route.card(eng, model)
        for u in ("web", "see", "hear"):
            if req.get(u) and card.get(u) is False:
                return False
        return True
    except Exception:
        return True


def _ready(worker, q):
    """이 요청을 제대로 답할 수 있고 쉬지 않는(한도에 안 걸린) AI 가 하나라도 있나."""
    try:
        ready, cooled, _ch = worker._candidates("talk")
        if not ready:
            return False
        # 유료(비로컬) AI 가 한도로 쉬는 중이고 로컬 모델만 남았다면, 보류된 요청을 로컬로 소모하지 않고 유료 AI 가 풀릴 때까지 기다린다
        has_cooled_remote = any(getattr(e, "auth", "") != "local" for e, _ in cooled)
        remote_ready = [(e, m) for e, m in ready if getattr(e, "auth", "") != "local"]
        pool = remote_ready if has_cooled_remote else ready
        if not pool:
            return False
        req = _req_for(q)
        return any(_can_handle(e, m, req) for e, m in pool)
    except Exception:
        return True


def _retry_quick(worker, tid, jid):
    """한도 등으로 실패한 가벼운 일(quick)은 대화로 돌리지 않고 원래 잡을 다시 줄에 세운다."""
    st = worker.store
    j = st.job(jid)
    if not j or j.get("status") != "failed":
        return "failed"
    log = _log(st)
    rec = dict(log.get(str(tid)) or {})
    rec["n"], rec["at"] = rec.get("n", 0) + 1, time.time()
    rec["ok"] = True
    log[str(tid)] = rec
    st.set("talk_retry", log)
    st.update_job(jid, quiet=True, status="queued", step=1, error=None, finished=None)
    st.set_talk(tid, "한도가 풀려 다시 진행할게요.", done=False, failed=False, extra={"quick": {"state": "doing", "job": jid}})
    force = [x for x in (st.get("talk_retry_force") or []) if str(x) != str(tid)]
    st.set("talk_retry_force", force)
    st.changed()
    worker.wake.set()
    return "ok"


def _attach_same_thread(store, old_tid, new_tid):
    try:
        import dispatch
        th = dispatch.thread_of(store, "talk", int(old_tid))
        if th:
            dispatch.attach(store, "talk", int(new_tid), int(th))
    except Exception as _oops_e:
        oops.note(_oops_e)


def retry_one(worker, tid, q, wait=WAIT_ANSWER, sleep=time.sleep):
    """한 줄 다시 하기. → 'ok' | 'limit' | 'failed' | 'busy'"""
    st = worker.store
    old_row = _row(st, "SELECT text, extra FROM talk WHERE id=?", (tid,))
    old_ex = _extra(old_row["extra"]) if old_row else {}
    qinfo = old_ex.get("quick") if isinstance(old_ex.get("quick"), dict) else None
    if qinfo and qinfo.get("job"):
        return _retry_quick(worker, tid, int(qinfo["job"]))

    log = _log(st)
    rec = dict(log.get(str(tid)) or {})
    prev_n = rec.get("n", 0)
    rec["n"], rec["at"] = prev_n + 1, time.time()
    new = st.add_talk("hub", "", done=False, extra={"retry_of": tid})
    _attach_same_thread(st, tid, new)
    rec.setdefault("new", []).append(new)
    log[str(tid)] = rec
    st.set("talk_retry", log)

    # 원래 링크·파일 던지기였으면 dropin 컨텍스트를 그대로 복원해 _talk_drop 길로 보낸다
    forced, hint = False, None
    try:
        import dropin
        d = dropin.look(q) if dropin.settings()["on"] else None
        if d and d.get("bare"):
            worker.drops[new] = d
            forced, hint = True, "drop"
    except Exception as _oops_e:
        oops.note(_oops_e)
    worker.talk_q.put((new, q, "app", forced, None, hint))
    end = time.time() + wait
    row = None
    while time.time() < end:
        sleep(5)
        row = _row(st, "SELECT text, done, failed FROM talk WHERE id=?", (new,))
        if row and row["done"]:
            break
    if not row or not row["done"]:
        return "busy"
    text = row["text"] or ""
    if row["failed"] and any(m in text for m in LIMIT_MARKS):   # 또 한도: 새 줄은 지우고 횟수도 되돌려 다음 차례로
        st.x("DELETE FROM talk WHERE id=?", (new,))
        try:
            st.x("DELETE FROM thread_items WHERE kind='talk' AND ref=?", (new,))
        except Exception as _oops_e:
            oops.note(_oops_e)
        log = _log(st)
        rec = dict(log.get(str(tid)) or rec)
        rec["n"] = prev_n   # 한도 때문에 못 한 차례는 MAX_TRIES 를 깎지 않는다
        rec["at"] = time.time()
        rec["new"] = [x for x in (rec.get("new") or []) if x != new]
        log[str(tid)] = rec
        st.set("talk_retry", log)
        st.changed()
        return "limit"
    if row["failed"]:
        return "failed"
    old = _row(st, "SELECT text FROM talk WHERE id=?", (tid,))
    if old and NOTE.strip() not in (old["text"] or ""):
        st.x("UPDATE talk SET text=? WHERE id=?", ((old["text"] or "") + NOTE, tid))
    log = _log(st)
    rec = dict(log.get(str(tid)) or rec)
    rec["ok"] = True
    log[str(tid)] = rec
    st.set("talk_retry", log)
    force = [x for x in (st.get("talk_retry_force") or []) if str(x) != str(tid)]
    st.set("talk_retry_force", force)
    st.changed()
    return "ok"


def tick(worker, ignore_gap=False):
    if not _tick_lock.acquire(blocking=False):
        return []
    try:
        st = worker.store
        done = []
        for tid, q in candidates(st, ignore_gap=ignore_gap):
            if not _ready(worker, q):
                continue
            got = retry_one(worker, tid, q)
            done.append((tid, got))
            if got == "limit":
                break
        # 보관 기간(2 * WINDOW) 지난 기록은 버린다
        log, now = _log(st), time.time()
        keep = {k: v for k, v in log.items() if now - (v.get("at") or 0) < WINDOW * 2}
        if keep != log:
            st.set("talk_retry", keep)
        return done
    finally:
        _tick_lock.release()


def loop(worker):
    _wake.wait(FIRST)
    while True:
        _wake.clear()
        rg = _reset_gap.is_set()
        _reset_gap.clear()
        try:
            tick(worker, ignore_gap=rg)
        except Exception as _oops_e:
            oops.note(_oops_e)
        _wake.wait(EVERY)


def start(worker):
    threading.Thread(target=loop, args=(worker,), daemon=True, name="talkretry").start()
