# -*- coding: utf-8 -*-
"""알림 카드와 오늘 자료의 모양을 다듬는다 (2026-11-30, "plop 알림과 오늘 화면" 스레드).

에이전트(학교·Mac 정리·plop)는 글(text) 은 그대로 보내고(옛 화면·잠금 알림용), 카드(card) 를 덧붙일 수 있다.
화면은 card 가 있으면 글 대신 카드를 그린다. 색은 쓰지 않고(plop 은 무채색) tone 은 강조 세기만 뜻한다.

card (POST /agent/send 의 card)
  {"v":1, "title":"메모리가 빠듯해요", "sub":"32GB 중 2.6GB 남음", "tone":""|"warn"|"bad",
   "big":{"value":"8","unit":"%","label":"여유"},
   "stats":[{"label":"끝난 일","value":"9","unit":""}]            # 3개까지
   "rows":[{"time":"09:10","end":"09:55","title":"1-4 과학","sub":"과학실","tag":"1교시","tone":""}]   # 12개까지
   "meter":{"label":"메모리 여유","value":8,"note":"2.6GB","tone":"bad"},   # value 0~100
   "note":"한 줄 덧말", "open":{"label":"자세히","path":"/today"},
   "sections":[{"title":"요점","sub":"","lines":["한 줄", ...]},                       # addons-1210 sections: 6개까지
               {"title":"새로 넣은 일정","rows":[{"tag":"12/15 화","title":"수행평가 입력 마감","sub":"과학 · 꼭 할 일","tone":"warn"}]}]}
  sections 는 요약·일정·안내처럼 제목 있는 묶음. 묶음마다 lines(글 줄, 12개까지)나 rows(위 rows 와 같은 모양, 20개까지).
  단추는 지금처럼 options 로 보낸다. 누르면 카드가 한 줄 결과로 바뀌는 것은 화면 몫.

오늘 자료 (POST /agent/today, 같은 날 다시 보내면 그 에이전트 몫만 바뀐다)
  {"agent":"classroom", "day":"2026-11-30", "title":"학교",
   "weather":{"temp":4,"low":3,"high":14,"text":"구름 조금"},
   "line":[{"time":"09:10","end":"09:55","title":"1-4 과학","sub":"과학실","tag":"1교시"}],   # 오늘 세로 줄에 끼는 시간
   "due":[{"title":"독서기록장 제출","day":"2026-11-30","time":null,"sub":"봉사상"}],        # 챙길 것
   "facts":[{"label":"급식","value":"삼겹모듬구이","more":["쌀밥","미역국"]},{"label":"메모리 여유","value":"35%","tone":""}],
   "note":"시간표 바뀜: 5교시 → 6교시"}
"""
import re

TIME = re.compile(r"^([01]\d|2[0-3]):[0-5]\d$")
DAY = re.compile(r"^\d{4}-\d{2}-\d{2}$")
TONES = ("", "warn", "bad")


def _s(v, n):
    if v is None or isinstance(v, (dict, list, bool)):
        return None
    s = str(v).strip()
    return s[:n] if s else None


def _t(v):
    return v if isinstance(v, str) and TIME.match(v) else None


def _tone(v):
    return v if v in TONES and v else None


def _put(d, k, v):
    if v not in (None, "", [], {}):
        d[k] = v


def _row(r):
    if not isinstance(r, dict):
        return None
    o = {}
    _put(o, "time", _t(r.get("time")))
    _put(o, "end", _t(r.get("end")))
    _put(o, "title", _s(r.get("title"), 80))
    _put(o, "sub", _s(r.get("sub"), 120))
    _put(o, "tag", _s(r.get("tag"), 20))
    _put(o, "tone", _tone(r.get("tone")))
    return o if o.get("title") else None


def clean_card(c):
    """받은 card 를 화면이 믿고 그릴 수 있는 모양으로. 쓸 것이 없으면 None."""
    if not isinstance(c, dict):
        return None
    o = {"v": 1}
    _put(o, "title", _s(c.get("title"), 80))
    _put(o, "sub", _s(c.get("sub"), 160))
    _put(o, "tone", _tone(c.get("tone")))
    b = c.get("big")
    if isinstance(b, dict) and _s(b.get("value"), 12):
        big = {"value": _s(b.get("value"), 12)}
        _put(big, "unit", _s(b.get("unit"), 8))
        _put(big, "label", _s(b.get("label"), 60))
        o["big"] = big
    if isinstance(c.get("stats"), list):
        st = []
        for x in c["stats"][:3]:
            if isinstance(x, dict) and _s(x.get("label"), 20) and _s(x.get("value"), 12):
                y = {"label": _s(x["label"], 20), "value": _s(x["value"], 12)}
                _put(y, "unit", _s(x.get("unit"), 8))
                st.append(y)
        _put(o, "stats", st)
    if isinstance(c.get("rows"), list):
        _put(o, "rows", [r for r in (_row(x) for x in c["rows"][:12]) if r])
    m = c.get("meter")
    if isinstance(m, dict) and isinstance(m.get("value"), (int, float)) and not isinstance(m.get("value"), bool):
        me = {"value": max(0, min(100, round(float(m["value"]), 1)))}
        _put(me, "label", _s(m.get("label"), 40))
        _put(me, "note", _s(m.get("note"), 60))
        _put(me, "tone", _tone(m.get("tone")))
        o["meter"] = me
    if isinstance(c.get("sections"), list):   # addons-1210 sections 제목 있는 묶음(요약·일정·안내)
        secs = []
        for x in c["sections"][:6]:
            if not isinstance(x, dict):
                continue
            s = {}
            _put(s, "title", _s(x.get("title"), 40))
            _put(s, "sub", _s(x.get("sub"), 80))
            if isinstance(x.get("lines"), list):
                _put(s, "lines", [y for y in (_s(v, 160) for v in x["lines"][:12]) if y])
            if isinstance(x.get("rows"), list):
                _put(s, "rows", [r for r in (_row(v) for v in x["rows"][:20]) if r])
            if s.get("lines") or s.get("rows"):
                secs.append(s)
        _put(o, "sections", secs)
    _put(o, "note", _s(c.get("note"), 300))
    op = c.get("open")
    if isinstance(op, dict) and isinstance(op.get("path"), str) and op["path"].startswith("/") and len(op["path"]) <= 200:
        o["open"] = {"label": _s(op.get("label"), 20) or "자세히", "path": op["path"]}
    return o if len(o) > 1 else None


def clean_today(d):
    """POST /agent/today 의 몸에서 화면에 보일 것만 남긴다."""
    o = {}
    _put(o, "title", _s(d.get("title"), 20))
    w = d.get("weather")
    if isinstance(w, dict):
        ww = {}
        for k in ("temp", "low", "high"):
            if isinstance(w.get(k), (int, float)) and not isinstance(w.get(k), bool):
                ww[k] = round(float(w[k]))
        _put(ww, "text", _s(w.get("text"), 30))
        _put(o, "weather", ww)
    if isinstance(d.get("line"), list):
        _put(o, "line", [r for r in (_row(x) for x in d["line"][:16]) if r and r.get("time")])
    if isinstance(d.get("due"), list):
        due = []
        for x in d["due"][:12]:
            if isinstance(x, dict) and _s(x.get("title"), 80):
                y = {"title": _s(x["title"], 80)}
                _put(y, "day", x.get("day") if isinstance(x.get("day"), str) and DAY.match(x["day"]) else None)
                _put(y, "time", _t(x.get("time")))
                _put(y, "sub", _s(x.get("sub"), 80))
                _put(y, "key", _s(x.get("key"), 200))   # 끝냄 표시 열쇠(duedone.py): 구글 일정 id, 제 할 일 "todo:N"
                _put(y, "cal", _s(x.get("cal"), 200))   # 그 일정이 든 캘린더(에이전트가 되돌려 받아 고칠 때)
                due.append(y)
        _put(o, "due", due)
    if isinstance(d.get("facts"), list):
        fs = []
        for x in d["facts"][:6]:
            if isinstance(x, dict) and _s(x.get("label"), 20) and _s(x.get("value"), 40):
                y = {"label": _s(x["label"], 20), "value": _s(x["value"], 40)}
                _put(y, "tone", _tone(x.get("tone")))
                if isinstance(x.get("more"), list):
                    _put(y, "more", [s for s in (_s(m, 40) for m in x["more"][:12]) if s])
                fs.append(y)
        _put(o, "facts", fs)
    if isinstance(d.get("events"), list):   # 플롭-537: 하루의 일정(학사일정·캘린더 일정). 시각이 없으면 하루 종일, off 는 쉬는 날
        ev = []
        for x in d["events"][:30]:
            y = _row(x)
            if y:
                if x.get("off") is True:
                    y["off"] = True
                ev.append(y)
        _put(o, "events", ev[:20])
    s = d.get("school")   # 플롭-537: 에이전트가 알려 주는 학교(나이스 교육청·학교 번호). plop 이 학사일정을 받을 때 쓴다(haksa.py)
    if isinstance(s, dict) and isinstance(s.get("office"), str) and re.match(r"^[A-Z]\d{2}$", s["office"]) and re.match(r"^\d{7,10}$", str(s.get("code") or "")):
        o["school"] = {"office": s["office"], "code": str(s["code"])}
        _put(o["school"], "name", _s(s.get("name"), 40))
    _put(o, "note", _s(d.get("note"), 300))
    return o
