# -*- coding: utf-8 -*-
"""사람이 몸으로 하는 일로 들리는 말을 간직한다. 체크해서 없애는 할 일 목록은 두지 않는다 (2026-12-17).

- 때가 있으면 일정: 예약(schedule.py)의 알림으로 적고, 달력에는 그 날·그 시각으로 보인다(rule.event).
  시각이 있으면 30분 전에, 날짜만 있으면 그날 아침 8시에 한 번 알린다.
- 때가 없으면 메모: 메모(memo.py)가 사정을 보고 조사해서 알맞을 때 제안한다.

부르는 곳: worker.capture(내 말), worker 의 계획(mine:true)과 결과("일정 적기:" 줄), talkroute 의 옮기기, memo 의 '일정에 넣기'.
"""
import re
import sys
from datetime import datetime, timedelta

import rules
import json
import schedule, when

AHEAD = timedelta(minutes=30)
MORNING = 8
EVENING = 18
_DAY = re.compile(r"^\s*(\d{4})-(\d{1,2})-(\d{1,2})(?:\s+([01]?\d|2[0-3]):([0-5]\d))?\s*$")
_MD = re.compile(r"(?<!\d)(\d{1,2})\s*[/.]\s*(\d{1,2})(?!\d)")
_MEMO = re.compile(r"^\s*메모\s*[:：]\s*(\S.*)$", re.S)
_NONE = re.compile(r"^\s*(없음|없어요|없습니다|모름|-|—)?\s*$")


def read(text, now=None):
    """때를 적은 말 → {"day", "time"} 또는 None. "내일", "금요일 3시", "12월 5일 15시", "12/5", "2026-12-05 15:00"."""
    now = now or datetime.now()
    t = " ".join(str(text or "").split()).strip(" .")
    if _NONE.match(t) or len(t) > 120:
        return None
    m = _DAY.match(t)
    if m:
        try:
            day = datetime(int(m.group(1)), int(m.group(2)), int(m.group(3)))
        except ValueError:
            return None
        return {"day": day.strftime("%Y-%m-%d"), "time": "%02d:%s" % (int(m.group(4)), m.group(5)) if m.group(4) else None}
    got = rules.due(t if re.search(r"까지|에\s*$", t) else t + "까지", now)
    if got:
        return {"day": got["day"], "time": got["time"]}
    m = _MD.search(t) if not re.search(r"20\d\d\s?[-./년]", t) else None   # 해까지 적은 날짜를 위에서 못 읽었으면 지났거나 없는 날이다
    if m:
        for year in (now.year, now.year + 1):
            try:
                d = datetime(year, int(m.group(1)), int(m.group(2)))
            except ValueError:
                return None
            if d.date() >= now.date():
                return {"day": d.strftime("%Y-%m-%d"), "time": None}
    return None


def remind_at(ev, now):
    """일정 {"day","time"} 을 알릴 때. 이미 지난 일정이면 None. exact 는 일정이 아니라 그 시각에 알려 달라고 한 것."""
    day = datetime.strptime(ev["day"], "%Y-%m-%d")
    if ev.get("time"):
        hh, mm = (int(x) for x in ev["time"].split(":")[:2])
        at = day.replace(hour=hh, minute=mm)
        return next((t for t in ((at,) if ev.get("exact") else (at - AHEAD, at)) if t > now), None)
    tries = [day.replace(hour=MORNING), day.replace(hour=EVENING)]
    if day.date() == now.date() and now.hour < 22:
        tries.append(now + timedelta(hours=1))
    return next((t for t in tries if t > now), None)


def say_day(ev, now=None):
    now = now or datetime.now()
    d = datetime.strptime(ev["day"], "%Y-%m-%d")
    if ev.get("time"):
        hh, mm = (int(x) for x in ev["time"].split(":")[:2])
        return when.say_time(d.replace(hour=hh, minute=mm), now)
    n = (d.date() - now.date()).days
    return {0: "오늘", 1: "내일", 2: "모레"}.get(n) or "%d월 %d일" % (d.month, d.day)


def row_of(title, ev, now=None):
    """일정 한 줄의 예약 칸 (text, rule, 알릴 때, say)."""
    say = say_day(ev, now)
    return ("%s · %s" % (title, say) if ev.get("time") else title,
            {"type": "once", "event": {"title": title, "day": ev["day"], "time": ev.get("time"), **({"exact": True} if ev.get("exact") else {})}}, remind_at(ev, now), say)


def put(store, raw, src="hub", hint="", note="", now=None):
    """한 가지를 간직한다 → {"to": "schedule"|"memo", "title", "say", "schedule"?|"memo"?}."""
    now = now or datetime.now()
    title, tag = rules.strip_tag(str(raw or "").strip())
    memo_only = _MEMO.match(title)   # "메모: 회의는 12월 30일까지 미룸"은 날짜가 들어 있어도 적어 둘 글이다
    if memo_only:
        title = raw = memo_only.group(1)
    title = rules.mine_title(title) or title
    ev = read(hint, now) if hint else None
    try:
        d = None if memo_only else rules.due(title, now)
    except Exception as e:
        sys.stderr.write("[plop] keep due: %s\n" % type(e).__name__)
        d = None
    if d:
        ev = ev or {"day": d["day"], "time": d["time"]}
        if len((d.get("rest") or "").strip()) >= 2:
            title = d["rest"].strip()
    title = (rules.clean_title(title) or title)[:80]
    if ev and src == "memo":
        ev = dict(ev, exact=True)
    at = remind_at(ev, now) if ev else None
    if at:
        sch = schedule.SCH
        if sch is not None:
            text, rule, _, say = row_of(title, ev, now)
            try:
                row = sch.add(text, rule, at, say, kind="remind", src=src)
                return {"to": "schedule", "title": title, "schedule": sch.public(row), "say": "일정에 적었어요. %s · %s" % (say, title)}
            except ValueError as e:   # 예약이 가득 찼으면 메모로 남겨 잃지 않는다
                sys.stderr.write("[plop] keep schedule: %s\n" % e)
    import memo
    words = " ".join(x for x in (str(raw).strip(), str(note or "").strip(), str(hint or "").strip()) if x)
    got = memo.capture(store, words, src)
    if not got.get("items"):
        raise ValueError(got.get("say") or "적어 두지 못했어요.")
    it = got["items"][0]
    if not got.get("again") and not it.get("url") and title and title != it.get("title") and not note and not hint:
        store.x("UPDATE memos SET title=? WHERE id=?", (title, int(it["id"])))      # "할 일: 빨래 돌리기" 는 제목만 "빨래 돌리기"로(적은 말은 그대로 둔다)
    return {"to": "memo", "title": title, "memo": got["items"][0]["id"], "say": noted(title)}


def noted(title):
    return "메모에 담았어요. %s" % title


def put_many(store, raws, src="hub"):
    """여럿을 간직하고 worker.capture 답에 실을 것을 돌려준다: {"says", "schedule", "memos", "left"(담지 못한 글), "of": {메모 번호: 그 메모를 알리는 말}}."""
    out = {"says": [], "schedule": [], "memos": [], "left": [], "of": {}}
    for raw in raws:
        try:
            got = put(store, raw, src)
        except Exception as e:
            sys.stderr.write("[plop] keep put: %s %s\n" % (type(e).__name__, str(e)[:120]))
            out["left"].append(raw)
            continue
        out["says"].append(got["say"])
        if got["to"] == "schedule":
            out["schedule"].append(got["schedule"])
        else:
            out["memos"].append(got["memo"])
            out["of"][got["memo"]] = got["say"]
    return out


def move_old(store):
    """할 일 목록이 있던 판에서 올라왔을 때 한 번: 열려 있던 할 일을 일정이나 메모로 옮긴다(지우지 않는다)."""
    if store.get("todo_moved"):
        return 0
    import drafts
    n = 0
    for r in store.q("SELECT id, title, note, due FROM mine WHERE status='open' AND IFNULL(kind,'')!='check' AND title!=?", (drafts.PICK_TITLE,)):
        due = json.loads(r["due"]) if r["due"] else {}
        put(store, r["title"], hint=" ".join(x for x in (due.get("day"), due.get("time")) if x), note=r["note"] or "")
        store.x("UPDATE mine SET status='handed', done_at=strftime('%s','now') WHERE id=?", (r["id"],))
        n += 1
    store.set("todo_moved", {"n": n})
    return n


def install(srv):
    move_old(srv.STORE)
