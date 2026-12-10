# -*- coding: utf-8 -*-
"""학교 마감 끝냄 표시 (2026-12-01 사용자 "학교 마감도 내가 할 수 있게 해 주고 다른 데 반영하면 되잖아",
"다른 곳은 구글 캘린더, 에이전트 등 전부").

붙인 곳(학교 에이전트 등)이 오늘 자료(/agent/today)의 due 로 알려 준 마감을 사람이 끝냄으로 표시한다.
- 앱: POST /due/done {agent, key, title, day, cal?, done: true|false}
- 에이전트: GET /agent/due/done?agent=X → {"items": [{key, title, day, cal, done, at}]}  (그 에이전트 몫, 되돌린 것도 done=false 로 한동안 남김)
  에이전트는 이것을 보고 제 원본(구글 캘린더·제 할 일)에 반영하고, 아침·저녁 알림과 오늘 자료에서 뺀다.
- state.dueDone: 끝낸 마감 목록(아이폰·맥 앱이 할 일 개수·오늘 화면에서 빼고 끝낸 일 칸에 보임)
- 오늘 자료(state.today, /today)의 due 줄에는 끝낸 것에 done: true 를 붙여 준다.

key: 에이전트가 due 에 실어 보낸 key(구글 일정 id, 제 할 일 "todo:N"). 없으면 "day|title".
저장: kv "due_done" = {"agent\\tkey": {agent, key, title, day, cal, done, at}}. 14일 지난 것은 지운다.
"""
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import re
import time
from datetime import datetime, timedelta

KV = "due_done"
KEEP_DAYS = 14
_AGENT = re.compile(r"^[A-Za-z0-9_-]{1,40}$")
_DAY = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def _s(v, n):
    return v.strip()[:n] if isinstance(v, str) and v.strip() else None


def key_of(due, day=None):
    """오늘 자료의 due 한 줄 → 끝냄 표시 열쇠."""
    k = _s(due.get("key"), 200)
    if k:
        return k
    return "%s|%s" % (due.get("day") or day or "", (due.get("title") or "").strip())


def _all(store):
    got = store.get(KV) or {}
    return got if isinstance(got, dict) else {}


def _prune(items):
    edge = (datetime.now() - timedelta(days=KEEP_DAYS)).strftime("%Y-%m-%d")
    stale = time.time() - KEEP_DAYS * 86400
    return {k: v for k, v in items.items() if isinstance(v, dict) and (v.get("day") or "9999") >= edge and (v.get("at") or 0) >= stale}


def put(store, agent, key, title, day, done, cal=None):
    items = _prune(_all(store))
    k = "%s\t%s" % (agent, key)
    items[k] = {"agent": agent, "key": key, "title": title, "day": day, "cal": cal, "done": bool(done), "at": time.time()}
    store.set(KV, items)
    return items[k]


def done_list(store):
    """끝낸 것만(state.dueDone). 최근 것부터."""
    out = [dict(v, at=datetime.fromtimestamp(v["at"]).strftime("%Y-%m-%d %H:%M")) for v in _all(store).values()
           if isinstance(v, dict) and v.get("done")]
    out.sort(key=lambda v: v["at"], reverse=True)
    return [{k: v[k] for k in ("agent", "key", "title", "day", "at") if v.get(k) is not None} for v in out]


def for_agent(store, agent):
    return [{k: v.get(k) for k in ("key", "title", "day", "cal", "done", "at")}
            for v in _all(store).values() if isinstance(v, dict) and v.get("agent") == agent]


def mark_today(store, out):
    """today_get 결과의 due 줄에 key 와 done 을 붙인다."""
    done = {(v["agent"], v["key"]) for v in _all(store).values() if isinstance(v, dict) and v.get("done")}
    for a in out.get("agents") or []:
        for d in a.get("due") or []:
            k = key_of(d, out.get("day"))
            d["key"] = k
            if (a.get("agent"), k) in done:
                d["done"] = True
    return out


def install(srv):
    store, H, Bad = srv.STORE, srv.H, srv.Bad

    orig_today = store.today_get

    def today_get(*a, **kw):
        out = orig_today(*a, **kw)
        try:
            mark_today(store, out)
        except Exception as _oops_e:
            oops.note(_oops_e)
        return out
    store.today_get = today_get

    def state(out):
        try:
            out["dueDone"] = done_list(store)
        except Exception as _oops_e:
            oops.note(_oops_e)
    hooks.post(store, "state", state, by="duedone")

    def r_due_done(self, qs):
        d = self.body()
        agent, key, title = d.get("agent"), _s(d.get("key"), 200), _s(d.get("title"), 120)
        if not isinstance(agent, str) or not _AGENT.match(agent):
            raise Bad(400, "agent 가 맞지 않아요.")
        if not key or not title:
            raise Bad(400, "key 와 title 이 있어야 해요.")
        day = d.get("day") if isinstance(d.get("day"), str) and _DAY.match(d["day"]) else None
        got = put(store, agent, key, title, day, d.get("done") is not False, cal=_s(d.get("cal"), 200))
        store.emit("due", {"agent": agent, "key": key, "done": got["done"]})
        store.changed()
        return {"ok": True, "done": got["done"]}

    def a_due_done(self, qs):
        agent = (qs.get("agent") or [""])[0]
        self.guard_agent(agent)
        return {"items": for_agent(store, agent)}

    srv.ROUTES[:0] = [(r"/due/done", "POST", r_due_done), (r"/agent/due/done", "GET", a_due_done)]
