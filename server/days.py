# -*- coding: utf-8 -*-
"""여러 날 보기와 일정(달력에 보이는 것).

- GET /days?from=YYYY-MM-DD&to=YYYY-MM-DD (62일까지) → {"from", "to", "days": [{"day", "agents": [{agent, label, line?, events?, due?, facts?, note?}]}], "filling": false}
- 하루 자료(state.today, GET /today, /days)의 agents 에 plop 일정(keep.py 가 적은 것)을 {"agent": "plop", "label": "일정", "events": [...]} 로 더한다.
  붙인 에이전트가 보낸 일정(POST /agent/today)과 같은 꼴이라 화면은 따로 다루지 않는다. events[].sched 는 예약 번호(지우기·고치기는 /schedule/:id).
"""
import json
import re
from datetime import date, timedelta

import oops

DAY = re.compile(r"^\d{4}-\d{2}-\d{2}$")
MAX_DAYS = 62


def each(a, b):
    while a <= b:
        yield a.isoformat()
        a += timedelta(days=1)


def events(store, day):
    """그날의 plop 일정. 알림이 울린 뒤(done)에도 그날 달력에는 남는다."""
    out = []
    for r in store.q("SELECT id, rule, status FROM sched WHERE status NOT IN ('cancelled') AND rule LIKE '%\"event\"%'"):
        try:
            e = json.loads(r["rule"]).get("event") or {}
        except (ValueError, TypeError, AttributeError):
            continue
        if e.get("day") == day and e.get("title"):
            x = {"title": e["title"], "sched": r["id"], "live": r["status"] in ("on", "paused")}   # live: 아직 고치거나 지울 수 있는 일정
            if e.get("time"):
                x["time"] = e["time"]
            out.append(x)
    return sorted(out, key=lambda x: x.get("time") or "")


def install(srv):
    store, Bad = srv.STORE, srv.Bad
    orig = store.today_get

    def today_get(*a, **kw):
        out = orig(*a, **kw)
        try:
            ev = events(store, out["day"])
            if ev:
                out["agents"].append({"agent": "plop", "label": "일정", "events": ev})
        except Exception as e:
            oops.note(e)
        return out
    store.today_get = today_get

    def r_days(self, qs):
        a, b = (qs.get("from") or [""])[0], (qs.get("to") or [""])[0]
        if not DAY.match(a) or not DAY.match(b):
            raise Bad(400, "from 과 to 는 YYYY-MM-DD 로 적어 주세요.")
        try:
            da, db = date.fromisoformat(a), date.fromisoformat(b)
        except ValueError:
            raise Bad(400, "없는 날짜예요.")
        if db < da or (db - da).days >= MAX_DAYS:
            raise Bad(400, "기간은 %d일까지예요." % MAX_DAYS)
        return {"from": a, "to": b, "days": [store.today_get(d) for d in each(da, db)], "filling": False}

    srv.ROUTES[:0] = [(r"/days", "GET", r_days)]
