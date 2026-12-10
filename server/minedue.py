# -*- coding: utf-8 -*-
"""내 할 일의 기간 (v1.15.1, 2026-11-30 사용자 "할 일이 생기면 기간을 자동 설정하고(에이전트가 주는 것은),
대화 과정에서 생긴 할 일은 기간을 정해 둘 수 있는 기능도").

- AI 가 일을 하다 남긴 할 일(work.md 의 "내가 할 일: 할 일 | 설명 | 기한")은 기한을 읽어 저절로 적는다.
  기한을 안 줬거나 못 읽으면 할 일·설명 글에서 때를 찾고, 그래도 없으면 내일로 둔다. by = "auto".
- 대화에서 생긴 할 일은 말에 때가 있으면 talkroute.put_due 가 적고(by 없음 = 말에서 읽음), 없으면 비워 둔다.
- 사람이 화면에서 정하거나 바꾸면 POST /mine/:id/due (by = "me"). 지우기도 같은 길.

mine.due 칸(JSON): {"day": "YYYY-MM-DD", "time": "HH:MM" | null, "by": "auto" | "me"}  (by 가 없으면 말에서 읽은 것)
"""
import json
import re
import sys
from datetime import datetime, timedelta

import rules

_DAY = re.compile(r"^\s*(\d{4})-(\d{1,2})-(\d{1,2})\s*$")
_MD = re.compile(r"(?<!\d)(\d{1,2})\s*[/.]\s*(\d{1,2})(?!\d)")
_HM = re.compile(r"^\s*([01]?\d|2[0-3]):([0-5]\d)\s*$")
_NONE = re.compile(r"^\s*(없음|없어요|없습니다|모름|-|—)?\s*$")
_THIS_WEEK = re.compile(r"이번\s*주(\s*(안|안에|중|중에|까지|내))?\s*$")
_NEXT_WEEK = re.compile(r"다음\s*주(\s*(안|안에|중|중에|까지|내))?\s*$")


def _friday(d, weeks=0):
    """d 가 든 주(월요일 시작)의 금요일. 이미 토·일이면 그 주 일요일."""
    monday = d - timedelta(days=d.weekday())
    if weeks:
        return monday + timedelta(days=7 * weeks + 4)
    return d if d.weekday() >= 5 else monday + timedelta(days=4)


def read(text, now=None):
    """기한 말 → {"day", "time"} 또는 None. "내일", "금요일", "12월 5일 15시", "이번 주", "12/5", "2026-12-05"."""
    now = now or datetime.now()
    t = " ".join(str(text or "").split()).strip(" .")
    if not t or _NONE.match(t) or len(t) > 120:
        return None
    m = _DAY.match(t)
    if m:
        try:
            return {"day": datetime(int(m.group(1)), int(m.group(2)), int(m.group(3))).strftime("%Y-%m-%d"), "time": None}
        except ValueError:
            return None
    if _THIS_WEEK.search(t) and len(t) <= 12:
        return {"day": _friday(now).strftime("%Y-%m-%d"), "time": None}
    if _NEXT_WEEK.search(t) and len(t) <= 12:
        return {"day": _friday(now, 1).strftime("%Y-%m-%d"), "time": None}
    try:
        got = rules.due(t if re.search(r"까지|에\s*$", t) else t + "까지", now)
    except Exception:
        got = None
    if got:
        return {"day": got["day"], "time": got["time"]}
    m = _MD.search(t)
    if m:
        mo, da = int(m.group(1)), int(m.group(2))
        for year in (now.year, now.year + 1):
            try:
                d = datetime(year, mo, da)
            except ValueError:
                return None
            if d.date() >= now.date() - timedelta(days=1):
                return {"day": d.strftime("%Y-%m-%d"), "time": None}
    return None


def clean(body):
    """화면이 보낸 값 → {"day","time"} 또는 None(지우기). 모양이 틀리면 ValueError."""
    if not isinstance(body, dict):
        raise ValueError("본문은 {day, time} 이어야 해요.")
    if body.get("when"):   # 말로 정하기: {"when": "금요일 3시"}
        got = read(str(body["when"]))
        if not got:
            raise ValueError("그 말에서 날짜를 읽지 못했어요.")
        return got
    day = body.get("day")
    if day in (None, ""):
        return None
    m = _DAY.match(str(day))
    if not m:
        raise ValueError("day 는 YYYY-MM-DD 여야 해요.")
    try:
        day = datetime(int(m.group(1)), int(m.group(2)), int(m.group(3))).strftime("%Y-%m-%d")
    except ValueError:
        raise ValueError("없는 날짜예요.")
    tm = body.get("time")
    if tm in (None, ""):
        tm = None
    else:
        hm = _HM.match(str(tm))
        if not hm:
            raise ValueError("time 은 HH:MM 이어야 해요.")
        tm = "%02d:%s" % (int(hm.group(1)), hm.group(2))
    return {"day": day, "time": tm}


def put(store, mid, due, by):
    """mine.due 를 적는다(due 가 None 이면 지운다). 적은 값을 돌려준다."""
    num = int(str(mid).lstrip("m"))
    val = dict(due, by=by) if due else None
    store.x("UPDATE mine SET due=? WHERE id=?", (json.dumps(val, ensure_ascii=False) if val else None, num))
    return val


def auto(store, mid, title, note="", hint="", now=None):
    """AI 가 남긴 할 일에 기간을 저절로 붙인다: 기한 말 → 할 일·설명 글의 때 → 내일."""
    now = now or datetime.now()
    try:
        got = read(hint, now) if hint else None
        if not got:
            for text in (title, note):
                d = rules.due(text or "", now) if text else None
                if d:
                    got = {"day": d["day"], "time": d["time"]}
                    break
        if not got:
            got = {"day": (now + timedelta(days=1)).strftime("%Y-%m-%d"), "time": None}
        return put(store, mid, got, "auto")
    except Exception as e:   # 기간을 못 붙여도 할 일은 남는다
        sys.stderr.write("[hub] minedue auto: %s\n" % type(e).__name__)
        return None


def from_words(store, mid, text, now=None):
    """사람 말에서 나온 할 일: 말에 때가 있을 때만 적는다(없으면 비워 두고 사람이 정한다)."""
    try:
        d = rules.due(text or "", now)
        if d:
            return put(store, mid, {"day": d["day"], "time": d["time"]}, "said")
    except Exception as e:
        sys.stderr.write("[hub] minedue words: %s\n" % type(e).__name__)
    return None


def split_todo(line):
    """'할 일 | 설명 | 기한' → (할 일, 설명, 기한). 설명 안의 | 는 마지막 칸만 기한으로 본다(기한으로 읽히는 말일 때만)."""
    todo, _, rest = str(line).partition("|")
    note, hint = rest, ""
    if "|" in rest:
        head, _, tail = rest.rpartition("|")
        if read(tail) or _NONE.match(tail):
            note, hint = head, tail
    return todo.strip(), note.strip(), hint.strip()
