# -*- coding: utf-8 -*-
"""한국어 때 표현 읽기 (v1.13 예약과 반복).

"내일 아침 8시에 …", "매주 월요일마다 …", "30분 뒤에 …" 같은 말에서 언제(한 번 또는 되풀이)와 맡길 글을 가른다.
계산만 한다: 저장소도 시계도 건드리지 않고, 지금 시각은 받아서 쓴다(시험하기 쉽게).

- find(text, now)       글에서 때를 찾아 {"rest", "rule", "next", "say"} 또는 None. 확실할 때만 찾는다.
- read(phrase, now)     글 전체가 때 표현일 때 {"rule", "next", "say"} 또는 None ("저녁 9시", "매주 월요일 8시").
- next_after(rule, t)   되풀이 규칙에서 t 다음 차례 (한 번짜리는 None).
- say_rule / say_time   사람이 읽는 말.

규칙(rule): {"type": "once"} | {"type": "daily", "at": "08:00"} | {"type": "weekly", "days": [0..6 월=0], "at": "08:00"}
          | {"type": "monthly", "day": 1..31 또는 -1(말일), "at": "09:00"} | {"type": "every", "min": 30}

확실할 때만이라는 뜻: 때가 내용을 꾸미는 말일 수 있으면("내일 9시 회의 자료 만들어 줘", "3시에 있는 회의",
"8시까지 써 줘") 예약으로 보지 않는다. 글에 "예약해 줘"가 있으면 너그럽게 읽는다.
"""
from __future__ import annotations
import calendar, re
from datetime import date, datetime, timedelta

WD = "월화수목금토일"
MIN_EVERY = 30          # "N분마다"의 가장 짧은 간격(분). 이보다 잦으면 한도를 빨리 쓴다
MORNING = (8, 0)        # 때 없이 날만 말했을 때("예약해 줘"와 함께)의 시각
PART_AT = {"새벽": (6, 0), "아침": (8, 0), "오전": (9, 0), "점심": (12, 0), "낮": (13, 0), "오후": (14, 0), "저녁": (18, 0), "밤": (21, 0)}
_KNUM = {"한": 1, "두": 2, "세": 3, "네": 4, "다섯": 5, "여섯": 6, "일곱": 7, "여덟": 8, "아홉": 9, "열": 10, "열한": 11, "열두": 12}
_KN = r"열한|열두|한|두|세|네|다섯|여섯|일곱|여덟|아홉|열"

# ---- 조각 (모두 text 의 한 자리에서 .match 로 맞춰 본다)
_P_EVERY = re.compile(r"(?:(\d{1,3})\s*(분|시간)\s*마다|(%s)\s*시간\s*마다|매\s*시간(?:마다)?)" % _KN)
_P_DAILY = re.compile(r"(?:매일매일|매일|날마다)")
_P_WEEKDAYS = re.compile(r"(평일|주중|주말)(마다)?")
_P_WEEKLY = re.compile(r"(?:매주|주마다)(?:\s*([월화수목금토일]{2,5})(?:요일)?(?=\s|마다|에|$))?")
_P_MONTHLY = re.compile(r"(?:매달|매월|달마다)(?:\s*(?:(\d{1,2})\s*일|(말일|마지막\s*날)))?")
_P_WDLIST = re.compile(r"([월화수목금토일])요일((?:\s*(?:,|·|이랑|랑|하고|와|과|및)?\s*[월화수목금토일]요일)*)")
_P_REL = re.compile(r"(?:(\d{1,3})\s*시간\s*(\d{1,2})\s*분|(\d{1,3}|%s)\s*(분|시간|일|주))\s*(뒤|후|있다가|이따가|있다)" % _KN)
_P_DAYWORD = re.compile(r"(오늘|내일모레|내일|모레|글피)")
_P_WEEKREF = re.compile(r"(이번\s*주|다음\s*주|담주)\s*([월화수목금토일])요일")
_P_DATE = re.compile(r"(?:(\d{1,2})\s*월\s*|(다음\s*달)\s*)(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|간|째|치))")
_P_DAYNUM = re.compile(r"(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|간|째|치|마다|에\s*한))(?=\s|에|$|,)")
_P_PART = re.compile(r"(오전|오후|아침|점심|낮|저녁|밤|새벽)")
_P_NOON = re.compile(r"(정오|자정)")
_P_CLOCK = re.compile(r"(\d{1,2}):(\d{2})(?!\d)")
_P_HOUR = re.compile(r"(?:(\d{1,2})|(%s))\s*시(?!간)(?:\s*(?:(\d{1,2})\s*분(?!\s*(?:뒤|후|마다|동안|간|짜리|안))|(반)))?" % _KN)
_P_BETWEEN = re.compile(r"(에는|엔|에|은|는)\s+")
_P_CLOSE = re.compile(r"\s*(쯤)?\s*(에는|에|엔|마다|부터|까지)?")
_START = re.compile(r"매일|매주|매달|매월|매\s*시간|날마다|달마다|주마다|평일|주중|주말|오늘|내일|모레|글피|이번\s*주|다음\s*주|담주|다음\s*달|"
                    r"오전|오후|아침|점심|낮|저녁|밤|새벽|정오|자정|\d|(?:%s)\s*시|[월화수목금토일]요일" % _KN)

# 때 바로 뒤에 이런 말이 오면 때가 내용을 꾸미는 것 ("3시에 있는 회의", "내일 8시에 할 발표")
_CLAUSE = re.compile(r"\s*\S*(있는|있을|있던|있었던|없는|하는|할|한|했던|되는|될|된|열리는|열릴|시작하는|끝나는|끝날|가는|갈|오는|올|보는|볼|본|쓰는|쓸|먹는|먹을|읽는|읽을|입을|마실|"
                     r"만나는|만날|내는|낼|보낼|드릴|줄|배울|들을|잡힌|예정된|예정인)(?=\s|$)")
# 지난 일을 묻는 말 ("오늘 3시에 뭐 했어?")
_PAST = re.compile(r"(었|았|였|했|됐|왔|갔)(어|지|나|니|는지|던가|더라|습니까|어요|나요|을까)?[?？.!~\s]*$")
# "예약해 줘"라는 말 (있으면 너그럽게 읽고, 글에서는 뗀다)
_CUE_HEAD = re.compile(r"^\s*예약\s*[:：]\s*")
_CUE_TAIL = re.compile(r"\s*(?:으로|로|에)?\s*예약\s*(?:해|해서|걸어|잡아)?\s*(?:줘|주세요|줄래|놔|놔\s*줘|둬|둬\s*줘)[.!~\s]*$")
_PUNCT_END = re.compile(r"[\s.!?？~,]*$")


def _int(v):
    return _KNUM[v] if v in _KNUM else int(v)


class _Slots:
    """때 표현 한 덩어리에서 읽은 것."""

    def __init__(self):
        self.rep = None       # {"type": "daily"|"weekly"|"monthly"|"every", ...} (시각은 뒤에 붙임)
        self.rel = None       # timedelta
        self.soft = False     # "30분 뒤"처럼 조사 없이는 내용일 수도 있는 말 ("30분 뒤 회의")
        self.day = None       # ("offset", n) | ("wd", 요일, 주) | ("date", 월|None, 일, 다음달) | ("num", 일)
        self.part = None
        self.hm = None        # (시, 분, 24시 표기로 적었는가)
        self.close = None     # 뒤에 붙은 조사: 에 | 마다 | 부터 | 까지
        self.about = False    # "쯤"

    def any(self):
        return bool(self.rep or self.rel or self.day or self.part or self.hm)


def _days_of(m):
    return sorted(set(WD.index(c) for c in re.findall(r"([월화수목금토일])요일", m.group(0))))


def _scan(text, pos):
    """pos 에서 때 조각을 차례로 읽는다. (읽은 것, 끝난 자리). 아무것도 못 읽으면 (None, pos)."""
    s = _Slots()
    i = pos
    while True:
        j = i
        while j < len(text) and text[j] in " \t,":
            j += 1
        m = _P_EVERY.match(text, j)
        if m and not s.rep:
            n = 60 if not (m.group(1) or m.group(3)) else (int(m.group(1)) * (60 if m.group(2) == "시간" else 1) if m.group(1) else _KNUM[m.group(3)] * 60)
            s.rep, i = {"type": "every", "min": n}, m.end()
            s.close = "마다"
            continue
        m = _P_REL.match(text, j)
        if m and not s.rel and not s.rep:
            if m.group(1):
                s.rel = timedelta(hours=int(m.group(1)), minutes=int(m.group(2)))
            else:
                n, unit = _int(m.group(3)), m.group(4)
                s.rel = timedelta(**{{"분": "minutes", "시간": "hours", "일": "days", "주": "weeks"}[unit]: n})
            s.soft = m.group(5) in ("뒤", "후")
            i = m.end()
            continue
        m = _P_DAILY.match(text, j)
        if m and not s.rep:
            s.rep, i = {"type": "daily"}, m.end()
            continue
        m = _P_WEEKDAYS.match(text, j)
        if m and not s.rep and not s.day:
            s.rep, i = {"type": "weekly", "days": [5, 6] if m.group(1) == "주말" else [0, 1, 2, 3, 4]}, m.end()
            if m.group(2):
                s.close = "마다"
            continue
        m = _P_WEEKLY.match(text, j)
        if m and not s.rep:
            s.rep = {"type": "weekly", "days": sorted(set(WD.index(c) for c in m.group(1))) if m.group(1) else None}
            i = m.end()
            continue
        m = _P_MONTHLY.match(text, j)
        if m and not s.rep:
            s.rep = {"type": "monthly", "day": -1 if m.group(2) else (int(m.group(1)) if m.group(1) else None)}
            i = m.end()
            continue
        m = _P_WEEKREF.match(text, j)
        if m and not s.day and not s.rep:
            s.day, i = ("wd", WD.index(m.group(2)), 0 if m.group(1).startswith("이번") else 1), m.end()
            continue
        m = _P_WDLIST.match(text, j)
        if m and not s.day:
            days = _days_of(m)
            if s.rep and s.rep["type"] == "weekly" and s.rep.get("days") is None:
                s.rep["days"], i = days, m.end()
                continue
            if not s.rep and text.startswith("마다", m.end()):   # "월요일마다", "화요일이랑 목요일마다"
                s.rep, i, s.close = {"type": "weekly", "days": days}, m.end() + 2, "마다"
                continue
            if not s.rep and len(days) == 1:
                s.day, i = ("wd", days[0], None), m.end()
                continue
        m = _P_DAYWORD.match(text, j)
        if m and not s.day and not s.rep:
            s.day, i = ("offset", {"오늘": 0, "내일": 1, "모레": 2, "내일모레": 2, "글피": 3}[m.group(1)]), m.end()
            continue
        m = _P_DATE.match(text, j)
        if m and not s.day and not s.rep:
            s.day, i = ("date", int(m.group(1)) if m.group(1) else None, int(m.group(3)), bool(m.group(2))), m.end()
            continue
        m = _P_DAYNUM.match(text, j)
        if m and not s.day and not s.hm:
            if s.rep and s.rep["type"] == "monthly" and s.rep.get("day") is None:
                s.rep["day"], i = int(m.group(1)), m.end()
                continue
            if not s.rep:
                s.day, i = ("num", int(m.group(1))), m.end()
                continue
        m = _P_NOON.match(text, j)
        if m and not s.hm:
            s.hm, i = ((12, 0, True) if m.group(1) == "정오" else (0, 0, True)), m.end()
            continue
        m = _P_PART.match(text, j)
        if m and not s.part and not s.hm:
            s.part, i = m.group(1), m.end()
            continue
        m = _P_CLOCK.match(text, j)
        if m and not s.hm:
            s.hm, i = (int(m.group(1)), int(m.group(2)), True), m.end()
            continue
        m = _P_HOUR.match(text, j)
        if m and not s.hm:
            h = _int(m.group(1) or m.group(2))
            mi = int(m.group(3)) if m.group(3) else (30 if m.group(4) else 0)
            s.hm, i = (h, mi, False), m.end()
            continue
        m = _P_BETWEEN.match(text, i) if s.any() else None
        if m and _START.match(text, m.end()):
            i = m.end()
            continue
        break
    if not s.any():
        return None, pos
    m = _P_CLOSE.match(text, i)
    if m and (m.group(1) or m.group(2)):
        got = {"에는": "에", "엔": "에"}.get(m.group(2), m.group(2))
        if not (s.close == "마다" and got in ("까지", "부터")):   # "월요일마다 8시에"의 "에"까지 읽는다
            s.about, i = bool(m.group(1)), m.end()
            s.close = "마다" if s.close == "마다" else got
    return s, i


def _clock(s, today_like, now):
    """읽은 시각을 (시, 분)으로. 오전·오후를 말하지 않았으면 가까운 쪽으로 어림한다. 틀리면 None."""
    if not s.hm:
        return PART_AT[s.part] if s.part else None
    h, mi, exact = s.hm
    if not (0 <= h <= 24 and 0 <= mi <= 59) or (h == 24 and mi):
        return None
    p = s.part
    if exact and not p:
        return (h % 24, mi)
    if h > 12:
        return (h % 24, mi)
    if p in ("오전", "아침", "새벽"):
        return (0 if h == 12 else h, mi)
    if p in ("오후", "저녁"):
        return (h if h == 12 else h + 12, mi)
    if p == "밤":
        return (0 if h == 12 else (h + 12 if h >= 6 else h), mi)
    if p in ("낮", "점심"):
        return (h + 12 if h <= 6 else h, mi)
    if h == 12:
        return (12, mi)
    if h <= 6:
        return (h + 12, mi)
    # 7~11시: 보통은 오전. 오늘인데 오전이 이미 지났고 오후가 남았으면 오후로 본다
    if today_like and (now.hour, now.minute) >= (h, mi) and (now.hour, now.minute) < (h + 12, mi):
        return (h + 12, mi)
    return (h, mi)


def _day(s, now):
    """읽은 날을 date 로. 틀린 날짜면 None."""
    d, today = s.day, now.date()
    try:
        if d[0] == "offset":
            return today + timedelta(days=d[1])
        if d[0] == "wd":
            monday = today - timedelta(days=today.weekday())
            if d[2] == 1:
                return monday + timedelta(days=7 + d[1])
            if d[2] == 0:
                hit = monday + timedelta(days=d[1])
                return hit if hit >= today else hit + timedelta(days=7)
            return today + timedelta(days=(d[1] - today.weekday()) % 7)
        if d[0] == "date":
            if d[3]:
                y, mo = (today.year + 1, 1) if today.month == 12 else (today.year, today.month + 1)
                return date(y, mo, d[2])
            hit = date(today.year, d[1], d[2])
            return hit if hit >= today else date(today.year + 1, d[1], d[2])
        if d[0] == "num":
            if d[1] >= today.day:
                return date(today.year, today.month, d[1])
            y, mo = (today.year + 1, 1) if today.month == 12 else (today.year, today.month + 1)
            return date(y, mo, d[1])
    except ValueError:
        return None
    return None


def _resolve(s, now, lenient=False):
    """읽은 것을 {"rule", "next"} 로. 뜻이 안 서면 None."""
    if s.rep:
        rule = dict(s.rep)
        if rule["type"] == "every":
            if rule["min"] < MIN_EVERY or rule["min"] > 24 * 60:
                return None
        else:
            hm = _clock(s, False, now)
            if not hm:
                if s.close != "마다" and not lenient:
                    return None       # "매일 일기 쓰는 법"처럼 때가 없으면 되풀이로 보지 않는다
                hm = MORNING
            rule["at"] = "%02d:%02d" % hm
            if rule["type"] == "weekly" and not rule.get("days"):
                rule["days"] = [now.weekday()]
            if rule["type"] == "monthly":
                if rule.get("day") is None:
                    rule["day"] = now.day
                if rule["day"] != -1 and not 1 <= rule["day"] <= 31:
                    return None
        nxt = next_after(rule, now)
        return {"rule": rule, "next": nxt} if nxt else None
    if s.part and not s.hm and not s.day and not s.rel and s.close == "마다":   # "아침마다"
        rule = {"type": "daily", "at": "%02d:%02d" % PART_AT[s.part]}
        return {"rule": rule, "next": next_after(rule, now)}
    if s.close == "마다" and s.hm and not s.day and not s.rel:                  # "아침 8시마다"
        hm = _clock(s, False, now)
        if not hm:
            return None
        rule = {"type": "daily", "at": "%02d:%02d" % hm}
        return {"rule": rule, "next": next_after(rule, now)}
    if s.rel:
        if s.day:
            return None
        base = now + s.rel
        if s.hm or s.part:
            if s.rel < timedelta(days=1):
                return None
            hm = _clock(s, False, now)
            if not hm:
                return None
            base = base.replace(hour=hm[0], minute=hm[1])
        nxt = base.replace(second=0, microsecond=0)
        return {"rule": {"type": "once"}, "next": nxt} if nxt > now else None
    day = _day(s, now) if s.day else None
    if s.day and not day:
        return None
    todayish = day is None or day == now.date()
    hm = _clock(s, todayish, now)
    if (s.hm or s.part) and not hm:
        return None
    if not hm:
        if not (lenient and day):
            return None
        hm = MORNING
    nxt = datetime(*(day or now.date()).timetuple()[:3], hm[0], hm[1])
    if s.part == "밤" and s.hm and s.hm[0] == 12:     # "오늘 밤 12시"는 다음 날 0시
        nxt += timedelta(days=1)
    if nxt <= now:
        if not s.day:
            nxt += timedelta(days=1)          # "3시에"라고 했는데 오늘 3시가 지났으면 내일
        elif s.day[0] == "wd" and s.day[2] is None:
            nxt += timedelta(days=7)          # 금요일 저녁에 말한 "금요일 3시"는 다음 주
        else:
            return None                       # "오늘 3시"가 이미 지났으면 예약할 수 없다
    return {"rule": {"type": "once"}, "next": nxt}


def _sure(s, at_start, at_end, after):
    """이 때 표현이 '언제 할지'를 말한 것이 확실한가 (내용을 꾸미는 말이 아닌가)."""
    if s.close in ("까지", "부터"):
        return False                       # 마감("8시까지", "매일 8시까지")이나 내용("3시부터 5시까지 회의")
    if _CLAUSE.match(after):
        return False                       # "3시에 있는 회의", "내일 아침에 먹을 것"
    if s.rep or s.close == "마다":
        return True                        # 되풀이는 글 어디에 있어도 (때가 없으면 _resolve 가 거른다)
    if s.rel:
        return s.close == "에" or not s.soft or at_end
    if at_start:
        return s.close == "에" and bool(s.hm or (s.day and s.part))
    if at_end:
        return bool(s.hm) or bool(s.part and s.day) or (bool(s.part) and s.close == "에")
    return False


def find(text, now):
    """글에서 때를 찾는다. {"rest": 때를 뗀 글, "rule", "next": datetime, "say": 읽은 말} 또는 None."""
    t = " ".join(str(text).split())
    if len(t) < 4 or len(t) > 2000:
        return None
    lenient = False
    for cue in (_CUE_HEAD, _CUE_TAIL):
        new = cue.sub("", t, count=1)
        if new != t:
            t, lenient = new.strip(), True
    best = None
    for m in _START.finditer(t):
        a = m.start()
        if a and t[a - 1] not in " ,(":
            continue
        s, b = _scan(t, a)
        if not s:
            continue
        at_start = a == 0
        at_end = bool(_PUNCT_END.fullmatch(t[b:]))
        if not (lenient or _sure(s, at_start, at_end, t[b:])):
            continue
        got = _resolve(s, now, lenient)
        if not got:
            continue
        rest = (t[:a] + " " + t[b:]).strip(" ,·")
        rest = re.sub(r"\s+", " ", rest)
        rest = re.sub(r"^(은|는|에는|엔)\s+", "", rest)
        if len(rest) < 2 or _PAST.search(rest):
            continue
        cand = {"rest": rest, "rule": got["rule"], "next": got["next"], "say": say(got["rule"], got["next"], now), "span": b - a, "lenient": lenient}
        if not best or cand["span"] > best["span"]:
            best = cand
    if best:
        best.pop("span")
    return best


def read(phrase, now):
    """글 전체가 때 표현일 때 읽는다 (설정이나 API 의 when). {"rule", "next", "say"} 또는 None."""
    t = " ".join(str(phrase).split())
    try:   # 2026-11-29T08:00 처럼 적은 것도 받는다
        dt = datetime.fromisoformat(t)
        if dt.tzinfo:
            dt = dt.astimezone().replace(tzinfo=None)
        return {"rule": {"type": "once"}, "next": dt, "say": say_time(dt, now)} if dt > now else None
    except ValueError:
        pass
    s, b = _scan(t, 0)
    if not s or not _PUNCT_END.fullmatch(t[b:]) or s.close in ("까지", "부터"):
        return None
    got = _resolve(s, now, lenient=True)
    if not got:
        return None
    return {"rule": got["rule"], "next": got["next"], "say": say(got["rule"], got["next"], now)}


# ---- 다음 차례
def _at(rule):
    h, m = rule.get("at", "08:00").split(":")
    return int(h), int(m)


def next_after(rule, after):
    """되풀이 규칙에서 after 보다 뒤인 첫 차례. 한 번짜리이거나 규칙이 틀리면 None."""
    kind = rule.get("type")
    try:
        if kind == "every":
            n = int(rule["min"])
            return (after + timedelta(minutes=n)).replace(second=0, microsecond=0) if n >= 1 else None
        h, m = _at(rule)
        base = after.replace(hour=h, minute=m, second=0, microsecond=0)
        if kind == "daily":
            return base if base > after else base + timedelta(days=1)
        if kind == "weekly":
            days = [d for d in rule.get("days") or [] if 0 <= d <= 6]
            for i in range(8):
                c = base + timedelta(days=i)
                if c.weekday() in days and c > after:
                    return c
            return None
        if kind == "monthly":
            y, mo = after.year, after.month
            for _ in range(14):
                last = calendar.monthrange(y, mo)[1]
                d = last if rule["day"] == -1 else min(int(rule["day"]), last)   # 31일을 골랐는데 30일까지인 달은 말일에
                c = datetime(y, mo, d, h, m)
                if c > after:
                    return c
                y, mo = (y + 1, 1) if mo == 12 else (y, mo + 1)
    except (KeyError, ValueError, TypeError):
        return None
    return None


# ---- 사람이 읽는 말
def _hm_text(h, m):
    part = "오전" if h < 12 else "오후"
    h12 = 12 if h % 12 == 0 else h % 12
    if (h, m) == (0, 0):
        return "밤 12시"
    if (h, m) == (12, 0):
        return "낮 12시"
    return "%s %d시" % (part, h12) + (" %d분" % m if m else "")


def say_time(dt, now):
    """한 번짜리 때: "오늘 오후 3시", "내일(11월 29일 일요일) 오전 8시", "12월 3일 목요일 오전 10시 30분"."""
    days = (dt.date() - now.date()).days
    full = "%d월 %d일 %s요일" % (dt.month, dt.day, WD[dt.weekday()])
    if dt.year != now.year:
        full = "%d년 %s" % (dt.year, full)
    head = {0: "오늘", 1: "내일(%s)" % full, 2: "모레(%s)" % full}.get(days, full)
    return "%s %s" % (head, _hm_text(dt.hour, dt.minute))


def say_rule(rule):
    """되풀이 규칙: "매일 오전 8시", "평일 오전 7시 30분", "매주 월·수요일 오전 8시", "매달 1일 오전 9시", "30분마다"."""
    kind = rule.get("type")
    if kind == "every":
        n = int(rule["min"])
        return ("%d시간마다" % (n // 60)) if n % 60 == 0 else ("%d분마다" % n)
    at = _hm_text(*_at(rule))
    if kind == "daily":
        return "매일 " + at
    if kind == "weekly":
        days = sorted(rule.get("days") or [])
        if days == [0, 1, 2, 3, 4]:
            return "평일 " + at
        if days == [5, 6]:
            return "주말 " + at
        return "매주 %s요일 %s" % ("·".join(WD[d] for d in days), at)
    if kind == "monthly":
        return "매달 %s %s" % ("말일" if rule["day"] == -1 else "%d일" % rule["day"], at)
    return ""


def say(rule, nxt, now):
    return say_time(nxt, now) if rule.get("type") == "once" else say_rule(rule)
