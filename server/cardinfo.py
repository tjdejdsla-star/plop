# -*- coding: utf-8 -*-
"""일 카드의 어림·쓴 양, 끝난 카드 거두기, 도는 일이 있는 줄 닫기 지킴 (cardinfo-1210, 2026-12-10 로드맵 1단계).

1) 쓴 양 (state.done[].used, state.jobs[].used)
   끝난 일: 그 결과가 나오기까지 이 일(과 딸린 미션)이 실제로 쓴 시간과 양. runs 표에서 이 결과와 앞 결과 사이의 실행만 센다
   (같은 일에 이어서 시키면 결과가 여러 번 나오므로, 결과마다 그 차례의 몫만).
   하는 중인 일: 이번 차례가 시작된 뒤로 지금까지(시간은 시작부터, 양은 사용량 기록 meter 가 받은 것).
   used = {"sec", "time": "12분", "cost": 구독 AI 가 알려 준 셈 값($), "money": 종량제 열쇠로 실제로 낸 돈($)|없음,
           "five": 5시간 한도 %|없음, "week": 이번 주 한도 %|없음, "who": ["Claude", ...], "text": 한 줄}
   text 는 사람이 읽는 한 줄: "12분 · 5시간 한도 약 2%" / "3분 · 종량제 $0.40" / "5분" (한도를 알려 주지 않는 AI).
   구독 AI 의 $ 는 실제로 내는 돈이 아니라서 text 에 넣지 않는다(cost 로만).

2) 끝난 카드 거두기 (state.done[].closed)
   같은 일에 새 결과가 나왔거나(newer) 이어서 하는 중이면(again) 그 끝난 카드는 지난 카드다.
   closed = {"why": "newer"|"again", "text": "새 결과가 나왔어요"|"이어서 하는 중이에요"}
   closed 가 있으면 next 에는 보기 단추(open·share·link)만 남긴다. 화면 규칙 하나: closed 가 있으면 행동 단추를 그리지 않는다.

3) 도는 일이 있는 줄 닫기 지킴 (POST /threads/<id>/delete, POST /projects/delete)
   AI 가 아직 돌거나(planning·queued·running) 사람 답을 기다리는(막는 확인 카드) 일, 앱에 넣기를 기다리는 고침(flow appfix)이
   있으면 닫지 않고 409 와 까닭 한 줄.
   그래도 닫으려면 {"force": true, "why"?: "까닭"} 을 보낸다. 그러면 멈춘 일마다, 그리고 지운 줄에 까닭 한 줄을 남긴다
   (GET /trash 의 threads[].why). GET /threads/<id>/delete-info·/projects/delete-info 에 busy·waiting·why·can_close 를 싣는다.

설정 data/config.json "cardinfo": {"off": true} 면 아무것도 붙이지 않는다.
"""
from __future__ import annotations

import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json
import threading
import time

ACTIVE = ("planning", "queued", "running")
VIEW_ONLY = ("open", "share", "link")
CLOSED_TEXT = {"newer": "새 결과가 나왔어요", "again": "이어서 하는 중이에요"}
_cache = {}            # (done 줄 번호) → used. 끝난 결과는 바뀌지 않으므로 기억해 둔다
_cache_lock = threading.Lock()
CACHE_MAX = 400


# ------------------------------------------------------------ 쉬운 말
def dur_text(sec):
    sec = max(0, int(sec or 0))
    if sec < 60:
        return "1분 안쪽"
    m = sec / 60.0
    if m < 60:
        return "%d분" % max(1, int(round(m)))
    h, mm = int(m // 60), int(round(m % 60))
    if mm == 60:
        h, mm = h + 1, 0
    return "%d시간" % h + (" %d분" % mm if mm else "")


def pct_text(v):
    if v is None:
        return ""
    if v < 1:
        return "1% 안쪽"
    return "약 %d%%" % int(round(v))


def money_text(v):
    if not v or v <= 0:
        return ""
    if v < 0.01:
        return "$0.01 안쪽"
    return "$%.2f" % v


def _eng(name):
    try:
        import engines
        return engines.get(name) if name else None
    except Exception:
        return None


def _calib(store, kind):
    try:
        import estimate
        c = estimate.calib(store, kind)
        return c["k"] if c else None
    except Exception:
        return None


def summarize(store, sec, by_engine):
    """by_engine: {엔진 이름: 셈 값($)} → used 사전."""
    out = {"sec": int(sec or 0), "time": dur_text(sec), "cost": 0.0, "who": []}
    sub_cost, money = 0.0, 0.0
    for name, cost in by_engine.items():
        eng = _eng(name)
        label = eng.label if eng is not None else (name or "Claude")
        if label not in out["who"]:
            out["who"].append(label)
        cost = float(cost or 0)
        out["cost"] += cost
        auth = getattr(eng, "auth", "subscription") if eng is not None else "subscription"
        typ = getattr(eng, "type", "claude_code") if eng is not None else "claude_code"
        if auth == "key":
            money += cost
        elif auth == "subscription" and typ == "claude_code":
            sub_cost += cost   # 한도를 알려 주는 구독 AI(Claude Code)만 한도 % 로 바꾼다
    out["cost"] = round(out["cost"], 4)
    bits = [out["time"]]
    if sub_cost > 0:
        for kind in ("five", "week"):
            k = _calib(store, kind)
            if k:
                out[kind] = round(sub_cost * k, 2)
        if out.get("five") is not None:
            bits.append("5시간 한도 " + pct_text(out["five"]))
    if money > 0:
        out["money"] = round(money, 4)
        bits.append("종량제 " + money_text(money))   # 구독 한도와 헷갈리지 않게 실제로 낸 돈은 늘 '종량제'를 붙인다
    out["text"] = " · ".join(b for b in bits if b)
    return out


# ------------------------------------------------------------ 끝난 일의 쓴 양
def _job_ids(store, jid):
    ids = [int(jid)]
    try:
        ids += [r["id"] for r in store.q("SELECT id FROM jobs WHERE parent=?", (int(jid),))]
    except Exception as _oops_e:
        oops.note(_oops_e)
    return ids


def used_between(store, jid, since, until):
    ids = _job_ids(store, jid)
    rows = store.q("SELECT engine, cost, started, finished, duration_ms FROM runs WHERE job_id IN (%s) AND finished>? AND finished<=?"
                   % ",".join("?" * len(ids)), tuple(ids) + (float(since or 0), float(until) + 5))
    if not rows:
        return None
    sec, by = 0.0, {}
    for r in rows:
        s = (r["duration_ms"] or 0) / 1000.0 if (r["duration_ms"] or 0) > 0 else max(0.0, (r["finished"] or 0) - (r["started"] or 0))
        sec += s
        by[r["engine"] or "claude"] = by.get(r["engine"] or "claude", 0.0) + float(r["cost"] or 0)
    return summarize(store, sec, by)


def done_rows(store, ids):
    """일 번호마다 끝난 줄들(새것부터): {일: [{"id", "at"}]}"""
    ids = [i for i in ids if isinstance(i, int)]
    if not ids:
        return {}
    out = {}
    for r in store.q("SELECT id, job_id, at FROM done WHERE job_id IN (%s) ORDER BY at DESC, id DESC" % ",".join("?" * len(ids)), tuple(ids)):
        out.setdefault(r["job_id"], []).append({"id": r["id"], "at": r["at"]})
    return out


def _used_cached(store, jid, rows, i):
    row = rows[i]
    with _cache_lock:
        if row["id"] in _cache:
            return _cache[row["id"]]
    prev = rows[i + 1]["at"] if i + 1 < len(rows) else 0
    u = used_between(store, jid, prev, row["at"])
    with _cache_lock:
        if len(_cache) > CACHE_MAX:
            _cache.clear()
        _cache[row["id"]] = u
    return u


def decorate_done(store, done):
    ids = sorted({d.get("id") for d in done if isinstance(d.get("id"), int)})
    if not ids:
        return
    rows = done_rows(store, ids)
    status = {r["id"]: r["status"] for r in store.q("SELECT id, status FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids))}
    seen = {}
    for d in done:
        jid = d.get("id")
        if not isinstance(jid, int) or not rows.get(jid):
            continue
        i = seen.get(jid, 0)   # 같은 일의 끝난 카드는 state 에도 새것부터 온다
        seen[jid] = i + 1
        rs = rows[jid]
        if i >= len(rs):
            continue
        try:
            u = _used_cached(store, jid, rs, i)
            if u:
                d["used"] = u
        except Exception as _oops_e:
            oops.note(_oops_e)
        why = "newer" if i > 0 else ("again" if status.get(jid) in ACTIVE else None)
        if why:
            d["closed"] = {"why": why, "text": CLOSED_TEXT[why]}
            if isinstance(d.get("next"), list):
                keep = [b for b in d["next"] if b.get("do") in VIEW_ONLY]
                for b in keep:
                    b.pop("primary", None)
                d["next"] = keep


# ------------------------------------------------------------ 하는 중인 일의 쓴 양
def _meter_since(jid, since):
    try:
        import otel
        rows = otel._rows("job=? AND name='api_request' AND at>=?", (int(jid), float(since)))
    except Exception:
        return None
    if not rows:
        return None
    return sum(float(r.get("cost") or 0) for r in rows)


def decorate_jobs(store, jobs):
    run = [j for j in jobs if j.get("status") == "running" and isinstance(j.get("id"), int)]
    if not run:
        return
    ids = [j["id"] for j in run]
    meta = {r["id"]: dict(r) for r in store.q("SELECT id, started, engine FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids))}
    now = time.time()
    for j in run:
        m = meta.get(j["id"]) or {}
        if not m.get("started"):
            continue
        cost = _meter_since(j["id"], m["started"])
        u = summarize(store, now - m["started"], {m.get("engine") or "claude": cost or 0.0})
        u["so_far"] = True
        u["text"] = "지금까지 " + u["text"]
        j["used"] = u


# ------------------------------------------------------------ 줄 닫기 지킴
def thread_busy(store, tids):
    """줄들(번호 목록)에서 아직 도는 일과 사람 답을 기다리는 일. → (도는 일 번호들, 답을 기다리는 일 번호들)"""
    tids = [int(t) for t in tids]
    if not tids:
        return [], []
    tops = [r["ref"] for r in store.q("SELECT ref FROM thread_items WHERE kind='job' AND thread IN (%s)" % ",".join("?" * len(tids)), tuple(tids))]
    if not tops:
        return [], []
    ph = ",".join("?" * len(tops))
    rows = store.q("SELECT id, status FROM jobs WHERE id IN (%s) OR parent IN (%s)" % (ph, ph), tuple(tops) * 2)
    run = [r["id"] for r in rows if r["status"] in ACTIVE]
    ids = [r["id"] for r in rows]
    wait = []
    if ids:
        wait = sorted({r["job_id"] for r in store.q("SELECT job_id FROM asks WHERE status='pending' AND blocking=1 AND job_id IN (%s)"
                                                    % ",".join("?" * len(ids)), tuple(ids))})
    try:   # flow 상태 넷의 '하는 중'에 드는 앱에 넣기를 기다리는 고침(appfix)도 기다림으로 본다
        import flow
        af = flow.appfix_all(store)
        wait = sorted(set(wait) | {j for j in tops if (af.get(str(j)) or {}).get("state") == "wait"})
    except Exception as _oops_e:
        oops.note(_oops_e)
    return run, wait


def busy_why(run, wait):
    if not run and not wait:
        return ""
    if wait and not run:
        return "답이나 앱에 넣기를 기다리는 일이 있어 닫지 않았어요. 끝난 뒤 닫거나, 그래도 닫을 수 있어요."
    return "AI 가 아직 하는 일이 %d개 있어 닫지 않았어요. 끝난 뒤 닫거나, 멈추고 닫을 수 있어요." % len(run)


def forced_why(run, wait, given=""):
    given = " ".join(str(given or "").split())[:120]
    if given:
        return given
    n = len(set(run) | set(wait))
    return "하던 일 %d개를 멈추고 닫았어요." % n


def ensure(store):
    try:
        with store.lock:
            cols = [r[1] for r in store.db.execute("PRAGMA table_info(threads)").fetchall()]
            if "deleted_why" not in cols:
                store.db.execute("ALTER TABLE threads ADD COLUMN deleted_why TEXT")
    except Exception as _oops_e:
        oops.note(_oops_e)


def _project_tids(store, name):
    try:
        import trash
        p = trash._find_project(store, name)
        nm = p["name"] if p else trash._clean(name)
        return [t["id"] for t in trash._project_threads(store, nm) if t.get("state") != "hidden"]
    except Exception:
        return []


def install(srv):
    """srv: server 모듈. full_state·줄 지우기·지운 목록에 붙는다."""
    import config
    if (config.get().get("cardinfo") or {}).get("off"):
        return False
    store = srv.STORE
    _STORE[0] = store
    ensure(store)

    def full_state(out):
        try:
            decorate_done(store, out.get("done") or [])
            decorate_jobs(store, out.get("jobs") or [])
        except Exception as e:
            srv.sys.stderr.write("[hub] cardinfo: %s %s\n" % (type(e).__name__, str(e)[:120]))
    hooks.post(srv, "full_state", full_state, by="cardinfo")

    def body(h):
        try:
            return h.body() or {}
        except Exception:
            return {}

    def guard_del(raw):
        def r_del(h, qs, tid):
            b = body(h)
            run, wait = thread_busy(store, [int(tid)])
            if (run or wait) and not b.get("force"):
                raise srv.Bad(409, busy_why(run, wait))
            why = forced_why(run, wait, b.get("why")) if (run or wait) else ""
            h.body = lambda *a, **k: b   # 이미 읽은 몸을 원래 처리에도 그대로
            out = raw(h, qs, tid)
            if why:
                _leave_why(store, [int(tid)], run, wait, why)
                if isinstance(out, dict):
                    out["why"] = why
            return out
        return r_del

    def guard_pdel(raw):
        def r_pdel(h, qs, *g):
            b = body(h)
            tids = _project_tids(store, b.get("name") or "")
            run, wait = thread_busy(store, tids)
            if (run or wait) and not b.get("force"):
                raise srv.Bad(409, busy_why(run, wait))
            why = forced_why(run, wait, b.get("why")) if (run or wait) else ""
            h.body = lambda *a, **k: b
            out = raw(h, qs, *g)
            if why:
                _leave_why(store, tids, run, wait, why)
                if isinstance(out, dict):
                    out["why"] = why
            return out
        return r_pdel

    def info_thread(raw):
        def r_info(h, qs, tid):
            out = raw(h, qs, tid)
            if isinstance(out, dict):
                run, wait = thread_busy(store, [int(tid)])
                out.update(busy=len(run), waiting=len(wait), can_close=not (run or wait), why=busy_why(run, wait))
            return out
        return r_info

    def info_project(raw):
        def r_info(h, qs, *g):
            out = raw(h, qs, *g)
            if isinstance(out, dict):
                run, wait = thread_busy(store, _project_tids(store, (qs.get("name") or [""])[0]))
                out.update(busy=len(run), waiting=len(wait), can_close=not (run or wait), why=busy_why(run, wait))
            return out
        return r_info

    def trash_list(raw):
        def r_trash(h, qs, *g):
            out = raw(h, qs, *g)
            try:
                ids = [t["id"] for t in (out or {}).get("threads") or []]
                if ids:
                    why = {r["id"]: r["deleted_why"] for r in store.q(
                        "SELECT id, deleted_why FROM threads WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)) if r["deleted_why"]}
                    for t in out["threads"]:
                        if why.get(t["id"]):
                            t["why"] = why[t["id"]]
            except Exception as _oops_e:
                oops.note(_oops_e)
            return out
        return r_trash

    def job_one(raw):
        def r_job(h, qs, jid):
            out = raw(h, qs, jid)
            try:
                d = (out or {}).get("job") or {}
                if d.get("status") == "done":
                    rs = done_rows(store, [int(jid)]).get(int(jid)) or []
                    u = _used_cached(store, int(jid), rs, 0) if rs else None
                    if u:
                        d["used"] = u
                elif d.get("status") == "running":
                    decorate_jobs(store, [d])
            except Exception as _oops_e:
                oops.note(_oops_e)
            return out
        return r_job

    wrap = {(r"/jobs/(\d+)", "GET"): job_one,
            (r"/threads/(\d+)/delete", "POST"): guard_del, (r"/projects/delete", "POST"): guard_pdel,
            (r"/threads/(\d+)/delete-info", "GET"): info_thread, (r"/projects/delete-info", "GET"): info_project,
            (r"/trash", "GET"): trash_list,
            (r"/threads/(\d+)/restore", "POST"): restore_clear}
    for i, r in enumerate(srv.ROUTES):
        f = wrap.get((r[0], r[1]))
        if f:
            srv.ROUTES[i] = (r[0], r[1], f(r[2])) + tuple(r[3:])
    return True


def restore_clear(raw):
    def r_res(h, qs, tid):
        out = raw(h, qs, tid)
        try:
            _STORE[0].x("UPDATE threads SET deleted_why=NULL WHERE id=?", (int(tid),))
        except Exception as _oops_e:
            oops.note(_oops_e)
        return out
    return r_res


_STORE = [None]


def _leave_why(store, tids, run, wait, why):
    for t in tids:
        try:
            store.x("UPDATE threads SET deleted_why=? WHERE id=?", (why, int(t)))
        except Exception as _oops_e:
            oops.note(_oops_e)
    for jid in sorted(set(run) | set(wait)):
        try:
            store.note(jid, "줄을 닫아서 멈췄어요. " + why, quiet=True)
        except Exception as _oops_e:
            oops.note(_oops_e)
