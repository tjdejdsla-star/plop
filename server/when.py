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
import oops
from contextlib import suppress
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
_DOT = r"\s*[,·ㆍ/]\s*"      # "월·수요일", "월, 수, 금"처럼 앞의 요일을 한 글자로 줄여 늘어놓는 말
_P_WEEKLY = re.compile(r"(?:매주|주마다)(?:\s*([월화수목금토일](?:(?:%s|\s*)[월화수목금토일]){1,6})(?:요일)?(?=\s|마다|에|$))?" % _DOT)
_P_MONTHLY = re.compile(r"(?:매달|매월|달마다)(?:\s*(?:(\d{1,2})\s*일|(말일|마지막\s*날)))?")
_WDS = r"(?:[월화수목금토일]%s)*[월화수목금토일]요일"
_P_WDLIST = re.compile((_WDS + r"(?:\s*(?:[,·ㆍ/]|이랑|랑|하고|와|과|및)?\s*" + _WDS + ")*") % (_DOT, _DOT))
_P_REL = re.compile(r"(?:(\d{1,3})\s*시간\s*(\d{1,2})\s*분|(\d{1,3}|%s)\s*(분|시간|일|주))\s*(뒤|후|있다가|이따가|있다)" % _KN)
_P_DAYWORD = re.compile(r"(오늘|내일모레|내일|모레|글피)")
_P_WEEKREF = re.compile(r"(이번\s*주|다음\s*주|담주)\s*([월화수목금토일])요일")
_P_DATE = re.compile(r"(?:(20\d\d)\s*년\s*)?(?:(\d{1,2})\s*월\s*|(다음\s*달)\s*)(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|째|(?:간|치)(?=\s|$|[을를의은는이가도만에,.])))")   # "5일치·5일간"은 기간, "5일 치과·5일 간담회"는 날짜
_P_DAYNUM = re.compile(r"(\d{1,2})\s*일(?!\s*(?:뒤|후|동안|째|(?:간|치)(?=\s|$|[을를의은는이가도만에,.])|마다|에\s*한))(?=\s|에|$|,|[(（][월화수목금토일])")
_P_YMD = re.compile(r"(20\d\d)\s?([-./])\s?(\d{1,2})\s?\2\s?(\d{1,2})\.?(?!\d)")   # "2026-12-26", "2026. 12. 26."
_P_WDMARK = re.compile(r"\s*[(（]\s*[월화수목금토일](?:요일)?\s*[)）]|\s*[월화수목금토일]요일(?!\s*마다)|"
                       r"\s+[월화수목금토일](?=\s+(?:오전|오후|아침|점심|낮|저녁|밤|새벽|\d{1,2}\s*(?:시|:)))")   # 날짜 뒤에 덧붙인 요일: "12월 26일(토) 오후 3시"
_P_PART = re.compile(r"(오전|오후|아침|점심|낮|저녁|밤|새벽)")
_P_NOON = re.compile(r"(정오|자정)")
_P_CLOCK = re.compile(r"(\d{1,2}):(\d{2})(?!\d)")
_P_HOUR = re.compile(r"(?:(\d{1,2})|(%s))\s*시(?!간)(?:\s*(?:(\d{1,2})\s*분(?!\s*(?:뒤|후|마다|동안|간|짜리|안))|(반)))?" % _KN)
_P_BETWEEN = re.compile(r"(에는|엔|에|은|는)\s+")
_P_CLOSE = re.compile(r"\s*(쯤)?\s*(에는|에|엔|마다|부터|까지)?")
_START = re.compile(r"매일|매주|매달|매월|매\s*시간|날마다|달마다|주마다|평일|주중|주말|오늘|내일|모레|글피|이번\s*주|다음\s*주|담주|다음\s*달|"
                    r"오전|오후|아침|점심|낮|저녁|밤|새벽|정오|자정|\d|(?:%s)\s*시|(?:[월화수목금토일]\s*[·ㆍ/]\s*)*[월화수목금토일]요일" % _KN)

# 때 바로 뒤에 이런 말이 오면 때가 내용을 꾸미는 것 ("3시에 있는 회의", "내일 8시에 할 발표")
_CLAUSE = re.compile(r"\s*\S*(있는|있을|있던|있었던|없는|하는|할|한|했던|되는|될|된|열리는|열릴|시작하는|끝나는|끝날|가는|갈|오는|올|보는|볼|본|쓰는|쓸|먹는|먹을|읽는|읽을|입을|마실|"
                     r"만나는|만날|내는|낼|보낼|드릴|줄|배울|들을|잡힌|예정된|예정인)(?=\s|$)")
# 지난 일을 묻는 말 ("오늘 3시에 뭐 했어?")
_PAST = re.compile(r"(었|았|였|했|됐|왔|갔)(어|지|나|니|는지|던가|더라|습니까|어요|나요|을까)?[?？.!~\s]*$")
# "예약해 줘"라는 말 (있으면 너그럽게 읽고, 글에서는 뗀다)
_CUE_HEAD = re.compile(r"^\s*예약\s*[:：]\s*")
_CUE_TAIL = re.compile(r"\s*(?:으로|로|에)?\s*예약\s*(?:해|해서|걸어|잡아)?\s*(?:줘|주세요|줄래|놔|놔\s*줘|둬|둬\s*줘)[.!~\s]*$")
_PUNCT_END = re.compile(r"[\s.!?？~,]*$")


# ---- sched2-1211(475·476) 격주·n째 주·시간 구간·다른 나라 시각: 바탕 읽기가 아는 말로 바꿔 읽고 규칙에 칸을 더한다
_TZ = {"서울": "Asia/Seoul", "한국": "Asia/Seoul", "도쿄": "Asia/Tokyo", "일본": "Asia/Tokyo", "베이징": "Asia/Shanghai",
       "중국": "Asia/Shanghai", "상하이": "Asia/Shanghai", "홍콩": "Asia/Hong_Kong", "싱가포르": "Asia/Singapore",
       "시드니": "Australia/Sydney", "런던": "Europe/London", "영국": "Europe/London", "파리": "Europe/Paris",
       "베를린": "Europe/Berlin", "독일": "Europe/Berlin", "뉴욕": "America/New_York", "미국 동부": "America/New_York",
       "시카고": "America/Chicago", "LA": "America/Los_Angeles", "로스앤젤레스": "America/Los_Angeles",
       "샌프란시스코": "America/Los_Angeles", "시애틀": "America/Los_Angeles", "미국 서부": "America/Los_Angeles",
       "UTC": "UTC", "GMT": "UTC", "세계 표준시": "UTC"}
_P_TZ = re.compile(r"(%s)\s*(?:시간|시각|기준|표준시)(?:\s*(?:기준으로|기준|으로|로))?\s*"
                   % "|".join(sorted((re.escape(k) for k in _TZ), key=len, reverse=True)), re.I)
_ORD = {"첫째": 1, "첫": 1, "둘째": 2, "두째": 2, "셋째": 3, "세째": 3, "넷째": 4, "네째": 4, "다섯째": 5, "마지막": -1}
_ORD_SAY = {1: "첫째", 2: "둘째", 3: "셋째", 4: "넷째", 5: "다섯째", -1: "마지막"}
_P_NTH = re.compile(r"(?:(?:매달|매월|달마다)\s*)?(첫째|둘째|두째|셋째|세째|넷째|네째|다섯째|마지막|첫)\s*주\s*([월화수목금토일])요일")
_P_BIWEEK = re.compile(r"격주(?:로)?|(\d|두|세|네)\s*주\s*(?:마다|에\s*한\s*번(?:씩)?)")
_HM1 = r"(?:(오전|오후|아침|낮|저녁|밤)\s*)?(\d{1,2})\s*(?:시(?:\s*(\d{1,2})\s*분(?!\s*마다)|\s*(반))?|:(\d{2}))"
_P_RANGE = re.compile(_HM1 + r"\s*(?:부터|~|-|에서)\s*" + _HM1 + r"\s*(?:까지|사이)?(?:에는|에|엔)?\s*")
_P_DAYSW = re.compile(r"(?:(평일|주중|주말)|매주\s*(%s))(?:에는|에|엔|마다)?\s*" % _P_WDLIST.pattern)


@oops.give(None)
def _zone(name):
    from zoneinfo import ZoneInfo
    return ZoneInfo(name)


def _hm_of(part, h, m, half, colon):
    h, m = int(h), int(colon or m or 0) + (30 if half else 0)
    if part in ("오후", "저녁", "밤") and h < 12:
        h += 12
    return h, m


def _special(t):
    """바탕 읽기가 모르는 말을 아는 말로 바꿔 두고, 바꾼 것을 {칸} 으로 돌려준다."""
    ex = {}
    m = _P_TZ.search(t)
    if m:
        key = next((k for k in _TZ if k.lower() == m.group(1).lower()), None)
        if key and _zone(_TZ[key]):
            ex["tz"], ex["tz_say"] = _TZ[key], key
            t = (t[:m.start()] + t[m.end():]).strip()
    m = _P_NTH.search(t)
    if m:
        ex["nth"], ex["wd"] = _ORD[m.group(1)], WD.index(m.group(2))
        t = t[:m.start()] + "매주 %s요일" % m.group(2) + t[m.end():]
    else:
        m = _P_BIWEEK.search(t)
        if m:
            n = 2 if m.group(0).startswith("격주") else (_KNUM.get(m.group(1)) or int(m.group(1)))
            if 2 <= n <= 8:
                ex["every_w"] = n
                t = t[:m.start()] + "매주" + t[m.end():]
    if _P_EVERY.search(t):
        m = _P_RANGE.search(t)
        if m:
            g = m.groups()
            a, b = _hm_of(*g[:5]), _hm_of(*g[5:])
            if not g[5] and b <= a and b[0] < 12:
                b = (b[0] + 12, b[1])
            if a < b and b[0] < 24 and a[1] < 60 and b[1] < 60:
                ex["win"] = ["%02d:%02d" % a, "%02d:%02d" % b]
                t = t[:m.start()] + t[m.end():]
        m = _P_DAYSW.search(t)
        if m:
            ex["days"] = _days_of(m.group(2)) if m.group(2) else [5, 6] if m.group(1) == "주말" else [0, 1, 2, 3, 4]
            t = t[:m.start()] + t[m.end():]
    return " ".join(t.split()), ex


def _apply(rule, nxt, ex, now):
    """_special 이 적어 둔 것을 읽은 규칙에 더한다. (규칙, 다음 차례) 또는 None."""
    rule = dict(rule)
    if "nth" in ex:
        if rule.get("type") != "weekly":
            return None
        rule = {"type": "monthly", "nth": ex["nth"], "wd": ex["wd"], "at": rule.get("at", "09:00")}
    if ex.get("every_w"):
        if rule.get("type") != "weekly":
            return None
        rule["every"], rule["anchor"] = ex["every_w"], (nxt or now).date().isoformat()
    if "win" in ex or "days" in ex:
        if rule.get("type") != "every":
            return None
        for k in ("win", "days"):
            if k in ex:
                rule[k] = ex[k]
    if ex.get("tz"):
        rule["tz"], rule["tz_say"] = ex["tz"], ex["tz_say"]
        if rule.get("type") == "once":
            z = _zone(rule["tz"])
            nxt = nxt.replace(tzinfo=z).astimezone().replace(tzinfo=None) if (z and nxt) else None
            return (rule, nxt) if nxt and nxt > now else None
    if rule.get("type") != "once":
        nxt = next_after(rule, now)
    return (rule, nxt) if nxt else None


def _wk(d, a):
    return ((d - timedelta(days=d.weekday())) - (a - timedelta(days=a.weekday()))).days // 7


def _nth_day(y, mo, nth, wd):
    last = calendar.monthrange(y, mo)[1]
    if nth == -1:
        return last - (calendar.weekday(y, mo, last) - wd) % 7
    d = 1 + (wd - calendar.weekday(y, mo, 1)) % 7 + 7 * (nth - 1)
    return d if d <= last else None


def _in_win(rule, c):
    """시간 구간·요일 안의 첫 때 (c 부터)."""
    a, b = (rule.get("win") or ["00:00", "23:59"])
    ah, am = [int(x) for x in a.split(":")]
    bh, bm = [int(x) for x in b.split(":")]
    days = rule.get("days")
    for _ in range(9):
        lo, hi = c.replace(hour=ah, minute=am), c.replace(hour=bh, minute=bm)
        if not days or c.weekday() in days:
            if c < lo:
                return lo
            if c <= hi:
                return c
        c = (c + timedelta(days=1)).replace(hour=ah, minute=am)
    return None


def _num(v):
    return int(v) if v else None


def _past_weekday(text, i):
    m = _P_WDMARK.match(text, i)
    return m.end() if m else i


def _int(v):
    return _KNUM[v] if v in _KNUM else int(v)


class _Slots:
    """때 표현 한 덩어리에서 읽은 것."""

    def __init__(self):
        self.rep = None       # {"type": "daily"|"weekly"|"monthly"|"every", ...} (시각은 뒤에 붙임)
        self.rel = None       # timedelta
        self.soft = False     # "30분 뒤"처럼 조사 없이는 내용일 수도 있는 말 ("30분 뒤 회의")
        self.day = None       # ("offset", n) | ("wd", 요일, 주) | ("date", 월|None, 일, 다음달, 해|None) | ("num", 일)
        self.part = None
        self.hm = None        # (시, 분, 24시 표기로 적었는가)
        self.close = None     # 뒤에 붙은 조사: 에 | 마다 | 부터 | 까지
        self.about = False    # "쯤"

    def any(self):
        return bool(self.rep or self.rel or self.day or self.part or self.hm)


def _days_of(w):
    return sorted({WD.index(c) for c in w.replace("요일", "") if c in WD})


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
            s.rep = {"type": "weekly", "days": _days_of(m.group(1)) if m.group(1) else None}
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
            days = _days_of(m.group(0))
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
            s.day = ("date", _num(m.group(2)), int(m.group(4)), bool(m.group(3)), _num(m.group(1)))
            i = _past_weekday(text, m.end())
            continue
        m = _P_YMD.match(text, j)
        if m and not s.day and not s.rep:
            s.day, i = ("date", int(m.group(3)), int(m.group(4)), False, int(m.group(1))), _past_weekday(text, m.end())
            continue
        m = _P_DAYNUM.match(text, j)
        if m and not s.day and not s.hm:
            if s.rep and s.rep["type"] == "monthly" and s.rep.get("day") is None:
                s.rep["day"], i = int(m.group(1)), m.end()
                continue
            if not s.rep:
                s.day, i = ("num", int(m.group(1))), _past_weekday(text, m.end())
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
            if d[4]:
                hit = date(d[4], d[1], d[2])
                return hit if hit >= today else None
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


def past_year(s, now):
    """해까지 적은 지난 날인가. "2025년 12월 26일 3시"에서 해를 떼고 올해의 그날로 읽지 않게 한다."""
    return bool(s.day and s.day[0] == "date" and s.day[4] and not _day(s, now))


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
    t, _ex = _special(t)   # sched2-1211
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
            if past_year(s, now):
                return None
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
        if _ex:   # sched2-1211
            got = _apply(best["rule"], best["next"], _ex, now)
            if not got:
                return None
            best["rule"], best["next"] = got
            best["say"] = say(got[0], got[1], now)
    return best


def read(phrase, now):
    """글 전체가 때 표현일 때 읽는다 (설정이나 API 의 when). {"rule", "next", "say"} 또는 None."""
    t = " ".join(str(phrase).split())
    with suppress(ValueError):   # 2026-11-29T08:00 처럼 적은 것도 받는다
        dt = datetime.fromisoformat(t)
        if dt.tzinfo:
            dt = dt.astimezone().replace(tzinfo=None)
        return {"rule": {"type": "once"}, "next": dt, "say": say_time(dt, now)} if dt > now else None
    t, _ex = _special(t)   # sched2-1211
    s, b = _scan(t, 0)
    if not s or not _PUNCT_END.fullmatch(t[b:]) or s.close in ("까지", "부터"):
        return None
    got = _resolve(s, now, lenient=True)
    if not got:
        return None
    if _ex:   # sched2-1211
        two = _apply(got["rule"], got["next"], _ex, now)
        if not two:
            return None
        got = {"rule": two[0], "next": two[1]}
    return {"rule": got["rule"], "next": got["next"], "say": say(got["rule"], got["next"], now)}


# ---- 다음 차례
def _at(rule):
    h, m = rule.get("at", "08:00").split(":")
    return int(h), int(m)


def _next_weekly(rule, base, after):
    """기준 주와의 간격으로 해당 주를 정하고, 그 주에서 가장 이른 예약 요일을 고른다."""
    every = int(rule.get("every") or 1)
    days = [int(d) for d in rule.get("days") or [] if 0 <= d <= 6 and d == int(d)]
    if not days or every < 0:
        return None
    if every == 0:  # 옛 입력에서 문자열 "0"은 오늘 남은 시각만 살폈다.
        return base if base.weekday() in days and base > after else None
    weeks_ahead = 0
    if every > 1 and rule.get("anchor"):
        anchor = date.fromisoformat(rule["anchor"])
        weeks_ahead = -_wk(base.date(), anchor) % every
    else:
        every = 1  # 기준 날짜가 없는 예전 예약은 매주 되풀이했다.
    weekday = base.weekday()
    if weeks_ahead == 0:
        first = weekday if base > after else weekday + 1
        remaining = [d for d in days if d >= first]
        if remaining:
            return base + timedelta(days=min(remaining) - weekday)
        weeks_ahead = every
    return base + timedelta(days=7 * weeks_ahead + min(days) - weekday)


def next_after(rule, after):
    """되풀이 규칙에서 after 보다 뒤인 첫 차례. 한 번짜리이거나 규칙이 틀리면 None."""
    kind = rule.get("type")
    try:
        if rule.get("tz"):   # sched2-1211(476) 그 나라 시각으로 셈하고 이 Mac 시각으로
            z = _zone(rule["tz"])
            sub = {k: v for k, v in rule.items() if k not in ("tz", "tz_say")}
            if not z or kind == "once":
                return None
            n = next_after(sub, after.astimezone(z).replace(tzinfo=None))
            return n.replace(tzinfo=z).astimezone().replace(tzinfo=None) if n else None
        if kind == "every":
            n = int(rule["min"])
            if n < 1:
                return None
            c = (after + timedelta(minutes=n)).replace(second=0, microsecond=0)
            return _in_win(rule, c) if (rule.get("win") or rule.get("days")) else c   # sched2-1211(475) 시간 구간
        h, m = _at(rule)
        base = after.replace(hour=h, minute=m, second=0, microsecond=0)
        if kind == "daily":
            return base if base > after else base + timedelta(days=1)
        if kind == "weekly":
            return _next_weekly(rule, base, after)
        if kind == "monthly" and rule.get("nth"):   # sched2-1211(475) 매달 n째 주 무슨 요일
            y, mo = after.year, after.month
            for _ in range(14):
                d = _nth_day(y, mo, int(rule["nth"]), int(rule["wd"]))
                c = datetime(y, mo, d, h, m) if d else None
                if c and c > after:
                    return c
                y, mo = (y + 1, 1) if mo == 12 else (y, mo + 1)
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
    if rule.get("tz"):   # sched2-1211(476)
        sub = {k: v for k, v in rule.items() if k not in ("tz", "tz_say")}
        return "%s (%s 시간)" % (say_rule(sub), rule.get("tz_say") or rule["tz"])
    if kind == "every":
        n = int(rule["min"])
        base = ("%d시간마다" % (n // 60)) if n % 60 == 0 else ("%d분마다" % n)
        days = sorted(rule.get("days") or [])   # sched2-1211(475) 시간 구간
        pre = {(0, 1, 2, 3, 4): "평일 ", (5, 6): "주말 "}.get(tuple(days), ("매주 %s요일 " % "·".join(WD[d] for d in days)) if days else "")
        if rule.get("win"):
            pre += "%s~%s " % tuple(_hm_text(*[int(x) for x in w.split(":")]) for w in rule["win"])
        return pre + base
    at = _hm_text(*_at(rule))
    if kind == "daily":
        return "매일 " + at
    if kind == "weekly":
        days = sorted(rule.get("days") or [])
        if days == [0, 1, 2, 3, 4]:
            return "평일 " + at
        if days == [5, 6]:
            return "주말 " + at
        if int(rule.get("every") or 1) > 1:   # sched2-1211(475)
            n = int(rule["every"])
            return "%s %s요일 %s" % ("격주" if n == 2 else "%d주마다" % n, "·".join(WD[d] for d in days), at)
        return "매주 %s요일 %s" % ("·".join(WD[d] for d in days), at)
    if kind == "monthly" and rule.get("nth"):   # sched2-1211(475)
        return "매달 %s 주 %s요일 %s" % (_ORD_SAY.get(int(rule["nth"]), ""), WD[int(rule["wd"])], at)
    if kind == "monthly":
        return "매달 %s %s" % ("말일" if rule["day"] == -1 else "%d일" % rule["day"], at)
    return ""


def say(rule, nxt, now):
    if rule.get("type") == "once" and rule.get("tz") and _zone(rule["tz"]):   # sched2-1211(476)
        there = nxt.astimezone(_zone(rule["tz"]))
        return "%s (%s 시간 %s)" % (say_time(nxt, now), rule.get("tz_say") or rule["tz"], _hm_text(there.hour, there.minute))
    return say_time(nxt, now) if rule.get("type") == "once" else say_rule(rule)
