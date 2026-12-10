# -*- coding: utf-8 -*-
"""영어 때 표현 읽기 (i18n-1210). when.py(한국어)와 같은 모양으로 돌려준다.

"remind me tomorrow at 8am to …", "every Monday at 9", "in 30 minutes", "every day at 7:30 pm" 같은 말에서
언제(한 번 또는 되풀이)와 맡길 글을 가른다. 계산만 한다(지금 시각은 받아서 씀).

- find(text, now)  → {"rest", "rule", "next", "say", "lenient"} 또는 None. 확실할 때만(되풀이는 늘, 한 번은 알리기·예약 말이 있거나
                     "in 30 minutes" 처럼 분명할 때, 또는 글 맨 앞에서 쉼표로 끊길 때).
- read(phrase, now) → 글 전체가 때 표현일 때 {"rule", "next", "say"}.
- due(text, now)    → 할 일의 때 {"day", "time", "phrase", "rest"} ("by Friday", "tomorrow at 3pm").
- say_time / say_rule / say → 사람이 읽는 영어.
규칙(rule) 모양은 when.py 와 같다.
"""
from __future__ import annotations
import calendar, re
from datetime import datetime, timedelta

DAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
DAY_RX = r"(?:mon(?:day)?|tue(?:s|sday)?|wed(?:nesday)?|thu(?:r|rs|rsday)?|fri(?:day)?|sat(?:urday)?|sun(?:day)?)s?"
PART_AT = {"morning": (8, 0), "noon": (12, 0), "midday": (12, 0), "afternoon": (14, 0), "evening": (18, 0),
           "tonight": (21, 0), "night": (21, 0), "midnight": (0, 0)}
NUMW = {"one": 1, "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10,
        "eleven": 11, "twelve": 12, "fifteen": 15, "twenty": 20, "thirty": 30, "forty-five": 45, "an": 1, "a": 1}
MIN_EVERY = 30
CUE = re.compile(r"\b(remind me|reminder|schedule|set (?:a|an) (?:alarm|reminder)|every|daily|weekly|monthly)\b", re.I)

T_RX = r"(?:at\s+)?(?:(?P<h>\d{1,2})(?::(?P<m>\d{2}))?\s*(?P<ap>a\.?m\.?|p\.?m\.?)?|(?P<pw>noon|midnight))"
_TIME = re.compile(r"\b(?:at\s+)?(?:(\d{1,2})(?::(\d{2}))?\s*(a\.?m\.?|p\.?m\.?|o'?clock)|(\d{1,2}):(\d{2})|(noon|midnight))\b|\bat\s+(\d{1,2})(?::(\d{2}))?\b", re.I)


def _day_idx(w):
    w = w.lower().rstrip("s") if len(w) > 3 else w.lower()
    for i, d in enumerate(DAYS):
        if d.startswith(w[:3]):
            return i
    return None


def _num(w):
    w = str(w).lower()
    return int(w) if w.isdigit() else NUMW.get(w)


def _time_in(s):
    """글 조각에서 시각 하나: ((h, m), span) 또는 (None, None)."""
    m = _TIME.search(s)
    if not m:
        part = re.search(r"\b(morning|noon|midday|afternoon|evening|tonight|night|midnight)\b", s, re.I)
        if part:
            return PART_AT[part.group(1).lower()], part.span()
        return None, None
    if m.group(6):
        return PART_AT[m.group(6).lower()], m.span()
    if m.group(4):
        h, mi = int(m.group(4)), int(m.group(5))
    elif m.group(1):
        h, mi = int(m.group(1)), int(m.group(2) or 0)
        ap = (m.group(3) or "").lower().replace(".", "")
        if ap.startswith("p") and h < 12:
            h += 12
        if ap.startswith("a") and h == 12:
            h = 0
    else:
        h, mi = int(m.group(7)), int(m.group(8) or 0)
        ctx = s[m.end():m.end() + 14].lower()
        if "pm" in ctx or "evening" in ctx or "night" in ctx or (1 <= h <= 6 and "morning" not in ctx):
            h = h + 12 if h < 12 else h
    if not (0 <= h <= 23 and 0 <= mi <= 59):
        return None, None
    return (h, mi), m.span()


def _at(rule):
    h, m = rule.get("at", "08:00").split(":")
    return int(h), int(m)


def next_after(rule, after):
    import when
    return when.next_after(rule, after)


# ---------------------------------------------------------------- 읽기
_PATTERNS = [
    ("every", re.compile(r"\bevery\s+(?P<n>\d{1,3}|[a-z\-]+)\s+(?P<u>min(?:ute)?s?|hours?|hrs?)\b|\bevery\s+(?P<u2>hour|half[\s-]hour)\b|\bhourly\b", re.I)),
    ("weekday", re.compile(r"\b(?:every\s+weekday|on\s+weekdays|weekdays|every\s+work\s*day)\b", re.I)),
    ("weekend", re.compile(r"\b(?:every\s+weekend|on\s+weekends|weekends)\b", re.I)),
    ("weekly", re.compile(r"\b(?:every|on)\s+(?P<days>%s(?:\s*(?:,|and|&)\s*%s)*)\b" % (DAY_RX, DAY_RX), re.I)),
    ("monthly", re.compile(r"\b(?:on\s+the\s+(?P<d>\d{1,2})(?:st|nd|rd|th)?\s+of\s+every\s+month|every\s+month\s+on\s+the\s+(?P<d2>\d{1,2})(?:st|nd|rd|th)?|monthly\s+on\s+(?:the\s+)?(?P<d3>\d{1,2})(?:st|nd|rd|th)?|(?:on\s+)?the\s+last\s+day\s+of\s+(?:every|each)\s+month)\b", re.I)),
    ("daily", re.compile(r"\b(?:every\s+day|everyday|daily|each\s+day|every\s+(?:morning|evening|night))\b", re.I)),
    ("in", re.compile(r"\bin\s+(?P<n>\d{1,3}|[a-z\-]+)\s+(?P<u>min(?:ute)?s?|hours?|hrs?|days?)\b|\bin\s+half\s+an\s+hour\b", re.I)),
    ("day", re.compile(r"\b(?P<w>today|tonight|tomorrow|day\s+after\s+tomorrow|this\s+(?:morning|afternoon|evening)|(?:next\s+|this\s+|on\s+)?%s)\b" % DAY_RX, re.I)),
]


def _strip(t, spans):
    for a, b in sorted(spans, reverse=True):
        t = t[:a] + " " + t[b:]
    t = re.sub(r"\s+", " ", t)
    t = re.sub(r"\b(?:at|on|in|by)\s*(?=[,.]|$)", "", t)
    t = re.sub(r"^\s*(?:please\s+)?(?:schedule|set up)\s*:?\s*", "", t, flags=re.I)
    return t.strip(" ,.;:-")


def _resolve(t, now):
    """(rule, next, spans) 또는 None."""
    spans, rule, nxt = [], None, None
    hm, tspan = _time_in(t)
    found = {}
    for kind, rx in _PATTERNS:
        m = rx.search(t)
        if m and kind not in found:
            found[kind] = m
    if "every" in found:
        m = found["every"]
        if m.group("u2") or "hourly" in m.group(0).lower():
            n = 30 if (m.group("u2") or "").lower().startswith("half") else 60
        else:
            n = _num(m.group("n")) or 0
            n = n * 60 if m.group("u").lower().startswith("h") else n
        if n < MIN_EVERY:
            return None
        return {"type": "every", "min": n}, (now + timedelta(minutes=n)).replace(second=0, microsecond=0), [m.span()]
    at = "%02d:%02d" % (hm or (8, 0))
    tsp = [tspan] if tspan else []
    for kind, days in (("weekday", [0, 1, 2, 3, 4]), ("weekend", [5, 6])):
        if kind in found:
            rule = {"type": "weekly", "days": days, "at": at}
            return rule, next_after(rule, now), [found[kind].span()] + tsp
    if "monthly" in found:
        m = found["monthly"]
        d = m.group("d") or m.group("d2") or m.group("d3")
        rule = {"type": "monthly", "day": int(d) if d else -1, "at": at}
        if rule["day"] != -1 and not 1 <= rule["day"] <= 31:
            return None
        return rule, next_after(rule, now), [m.span()] + tsp
    if "weekly" in found and found["weekly"].group(0).lower().startswith("every"):
        m = found["weekly"]
        days = sorted({_day_idx(w) for w in re.findall(DAY_RX, m.group("days"), re.I)} - {None})
        rule = {"type": "weekly", "days": days, "at": at}
        return rule, next_after(rule, now), [m.span()] + tsp
    if "daily" in found:
        m = found["daily"]
        w = m.group(0).lower()
        if not hm:
            for p, v in PART_AT.items():
                if p in w:
                    at = "%02d:%02d" % v
        rule = {"type": "daily", "at": at}
        return rule, next_after(rule, now), [m.span()] + tsp
    # 한 번
    if "in" in found:
        m = found["in"]
        if "half" in m.group(0).lower():
            delta = timedelta(minutes=30)
        else:
            n = _num(m.group("n"))
            if not n:
                return None
            u = m.group("u").lower()
            delta = timedelta(hours=n) if u.startswith("h") else timedelta(days=n) if u.startswith("d") else timedelta(minutes=n)
        return {"type": "once"}, (now + delta).replace(second=0, microsecond=0), [m.span()]
    base = None
    sp = []
    if "day" in found:
        m = found["day"]
        w = m.group("w").lower()
        sp.append(m.span())
        today = now.replace(second=0, microsecond=0)
        if w == "today" or w.startswith("this "):
            base = today
            if w.startswith("this ") and not hm:
                hm = PART_AT.get(w.split()[1])
        elif w == "tonight":
            base = today
            hm = hm or PART_AT["tonight"]
        elif w == "tomorrow":
            base = today + timedelta(days=1)
        elif w.startswith("day after"):
            base = today + timedelta(days=2)
        else:
            idx = _day_idx(w.split()[-1])
            if idx is None:
                return None
            ahead = (idx - now.weekday()) % 7
            if w.startswith("next ") and ahead == 0:
                ahead = 7
            if ahead == 0 and hm and (hm[0], hm[1]) <= (now.hour, now.minute):
                ahead = 7
            base = today + timedelta(days=ahead)
    if base is None and not hm:
        return None
    if base is None:
        base = now.replace(second=0, microsecond=0)
        cand = base.replace(hour=hm[0], minute=hm[1])
        if cand <= now:
            cand += timedelta(days=1)
        return {"type": "once"}, cand, tsp
    h, mi = hm or (8, 0)
    cand = base.replace(hour=h, minute=mi)
    if cand <= now:
        return None
    return {"type": "once"}, cand, sp + tsp


def find(text, now):
    t = " ".join(str(text).split())
    if len(t) < 4 or len(t) > 2000 or not re.search(r"[A-Za-z]{3}", t) or re.search(r"[가-힣]", t):
        return None
    got = _resolve(t, now)
    if not got:
        return None
    rule, nxt, spans = got
    if not nxt:
        return None
    cue = bool(re.search(r"\b(remind me|reminder|schedule|set (?:a|an) (?:alarm|reminder))\b", t, re.I))
    lead = min(a for a, b in spans) <= 2
    tail = len(t.rstrip(" .!?")) - max(b for a, b in spans) <= 2
    if len(t) > 300 and not cue:
        return None
    if rule["type"] == "once" and not cue:
        if not (re.search(r"\bin\s+(?:\d+|half)", t, re.I) and lead) and not (lead and re.match(r"^[^,]{3,40},", t)):
            return None
    if rule["type"] != "once" and not cue and not lead and not tail:
        return None      # 글 가운데 "every day" 는 꾸미는 말일 수 있음 ("people read news every day and …")
    rest = _strip(t, spans)
    if len(rest) < 2 or re.search(r"\b(?:yesterday|last\s+(?:week|night|month)|ago)\b", t, re.I):
        return None
    return {"rest": rest, "rule": rule, "next": nxt, "say": say(rule, nxt, now), "lenient": cue}


def read(phrase, now):
    t = " ".join(str(phrase).split())
    got = _resolve(t, now)
    if not got or not got[1]:
        return None
    rest = _strip(t, got[2])
    if rest and len(rest) > 3:
        return None
    return {"rule": got[0], "next": got[1], "say": say(got[0], got[1], now)}


def due(text, now=None):
    now = now or datetime.now()
    t = " ".join(str(text or "").split())
    if len(t) < 3 or len(t) > 300 or re.search(r"[가-힣]", t):
        return None
    if re.search(r"\b(?:every|daily|weekly|monthly|hourly)\b", t, re.I):
        return None
    m = re.search(r"\b(?:by|before|due|until)\s+(%s|today|tonight|tomorrow|end of (?:the )?(?:day|week))\b" % DAY_RX, t, re.I)
    if m:
        w = m.group(1).lower()
        if w.startswith("end of"):
            d = now if "day" in w else now + timedelta(days=(4 - now.weekday()) % 7)
        elif w in ("today", "tonight"):
            d = now
        elif w == "tomorrow":
            d = now + timedelta(days=1)
        else:
            idx = _day_idx(w)
            d = now + timedelta(days=(idx - now.weekday()) % 7 or 7)
        rest = re.sub(r"\s+", " ", t[:m.start()] + " " + t[m.end():]).strip(" ,.")
        return {"day": d.strftime("%Y-%m-%d"), "time": None, "phrase": m.group(0), "rest": rest}
    got = _resolve(t, now)
    if not got or not got[1] or got[0]["type"] != "once":
        return None
    hm, _ = _time_in(t)
    rest = _strip(t, got[2])
    return {"day": got[1].strftime("%Y-%m-%d"), "time": got[1].strftime("%H:%M") if hm or "in" in t.lower() else None,
            "phrase": " ".join(t[a:b].strip() for a, b in sorted(got[2])), "rest": rest}


# ---------------------------------------------------------------- 말
def _hm(h, m):
    if (h, m) == (12, 0):
        return "noon"
    if (h, m) == (0, 0):
        return "midnight"
    return "%d%s %s" % (12 if h % 12 == 0 else h % 12, (":%02d" % m) if m else "", "AM" if h < 12 else "PM")


def say_time(dt, now):
    days = (dt.date() - now.date()).days
    full = dt.strftime("%a, %b ") + str(dt.day)
    if dt.year != now.year:
        full += ", %d" % dt.year
    head = {0: "today", 1: "tomorrow (%s)" % full}.get(days, full)
    return "%s at %s" % (head, _hm(dt.hour, dt.minute))


def say_rule(rule):
    kind = rule.get("type")
    if kind == "every":
        n = int(rule["min"])
        if n % 60 == 0:
            return "every hour" if n == 60 else "every %d hours" % (n // 60)
        return "every %d minutes" % n
    at = _hm(*_at(rule))
    if kind == "daily":
        return "every day at " + at
    if kind == "weekly":
        days = sorted(rule.get("days") or [])
        if days == [0, 1, 2, 3, 4]:
            return "weekdays at " + at
        if days == [5, 6]:
            return "weekends at " + at
        return "every %s at %s" % (", ".join(DAYS[d][:3].title() for d in days), at)
    if kind == "monthly":
        d = rule["day"]
        if d == -1:
            return "on the last day of every month at " + at
        suf = "th" if 11 <= d % 100 <= 13 else {1: "st", 2: "nd", 3: "rd"}.get(d % 10, "th")
        return "on the %d%s of every month at %s" % (d, suf, at)
    return ""


def say(rule, nxt, now):
    return say_time(nxt, now) if rule.get("type") == "once" else say_rule(rule)
