# -*- coding: utf-8 -*-
"""하루 정리 (v1.13). 저녁에 한 번, 오늘 끝난 일과 기다리는 것, 남은 한도, 내일 예약을 한 장으로 알린다.

AI 를 쓰지 않는다(한도 0). 저장소에 있는 것만 모아 글과 한 장짜리 화면(HTML)으로 만든다.
- 보내는 때: 예약(schedule.py)의 한 줄(kind=daily, 기본 매일 21:00). 그래서 "예약 목록"에 보이고 같은 방법으로 멈추거나 때를 바꾼다.
- 보내는 곳: 메신저의 "플롭"(화면과 앱이 알림을 띄우는 길). 한 장은 data/daily/날짜.html 에 두고 GET /daily/날짜 로 연다.
- 알릴 것이 하나도 없는 날은 보내지 않는다.
- 말로: "하루 정리"(지금 보기), "하루 정리 저녁 8시로 바꿔 줘", "하루 정리 꺼 줘", "하루 정리 켜 줘".
받은 글의 원문과 결과물의 내용은 적지 않는다(제목과 요약 한 줄까지만. status.py 와 같은 기준).
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import html, json, os, re, time
from datetime import datetime, timedelta

import config
import when

DEFAULT_AT = "21:00"
WD = "월화수목금토일"
_END = r"[\s.!~?？요]*$"
_C_NOW = re.compile(r"^(오늘\s*)?하루\s*정리(\s*지금)?(\s*(해|보여|알려)\s*(줘|주세요))?" + _END)
_C_OFF = re.compile(r"^하루\s*정리\s*(는|은|를|을)?\s*(이제\s*)?(꺼|끄|그만|그만해|멈춰|보내지\s*마)\s*(줘|주세요)?" + _END)
_C_ON = re.compile(r"^하루\s*정리\s*(는|은|를|을)?\s*(다시\s*)?(켜|시작해|보내)\s*(줘|주세요)?" + _END)
_C_AT = re.compile(r"^하루\s*정리\s*(?:는|은|를|을)?\s*(?:시간\s*)?(?:을|를)?\s*(.{2,40}?)\s*(?:으로|로|에)\s*(?:바꿔|옮겨|해|맞춰|보내|받을래|받고\s*싶어)\s*(?:줘|주세요)?" + _END)


def _one(s, n):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1] + "…"


def day_of(now):
    """정리할 날. 새벽 5시 전에 만들면 어제를 정리한다."""
    return (now - timedelta(hours=5)).date() if now.hour < 5 else now.date()


def build(store, sch=None, now=None):
    """오늘의 정리 자료. 화면과 글이 같은 자료를 쓴다."""
    now = now or datetime.now()
    day = day_of(now)
    a = datetime(day.year, day.month, day.day).timestamp()
    b = a + 86400
    done = [{"at": datetime.fromtimestamp(r["at"]).strftime("%H:%M"), "title": _one(r["title"], 60), "summary": _one(r["summary"], 140), "id": r["job_id"]}
            for r in store.q("SELECT * FROM done WHERE at>=? AND at<? ORDER BY at", (a, b))]
    st = store.state()
    jobs = st.get("jobs") or []
    wait = {
        "asks": [_one(x["title"], 60) for x in st.get("asks") or []],
        "mine": [_one(m["title"], 60) for m in st.get("mine") or [] if not m.get("done")],
        "failed": [_one(j["title"], 60) for j in jobs if j.get("failed")],
        "agents": sum(x.get("waiting") or 0 for x in st.get("agents") or [] if x.get("id") != "plop"),
        "open": len([j for j in jobs if not j.get("failed") and j.get("step", 0) < 4]),
    }
    u = st.get("usage") or {}
    usage = {"five": u.get("five"), "week": u.get("week"), "fiveReset": u.get("fiveReset"), "weekReset": u.get("weekReset"), "engines": []}
    for name, v in sorted((u.get("engines") or {}).items(), key=lambda kv: -kv[1].get("runs", 0)):
        label = name
        try:
            import engines
            e = engines.get(name)
            label = e.label if e else name
        except Exception as _oops_e:
            oops.note(_oops_e)
        usage["engines"].append({"name": label, "runs": v.get("runs", 0)})
    ahead = []
    if sch:
        end = datetime(day.year, day.month, day.day) + timedelta(days=2)
        for r in sch.rows("status='on' AND next IS NOT NULL AND kind!='daily'"):
            t = datetime.fromtimestamp(r["next"])
            if now < t < end:
                ahead.append({"when": when.say_time(t, now), "text": _one(r["text"], 60), "remind": r["kind"] == "remind"})
    n_wait = len(wait["asks"]) + len(wait["mine"]) + len(wait["failed"]) + wait["agents"]
    news = news_counts(store, a, b, {x["id"]: x.get("label") or x["id"] for x in st.get("agents") or []})
    brief = _brief()
    return {"day": day.strftime("%Y-%m-%d"), "title": "%d월 %d일 %s요일" % (day.month, day.day, WD[day.weekday()]), "made": now.strftime("%H:%M"),
            "done": done, "wait": wait, "n_wait": n_wait, "usage": usage, "ahead": ahead, "news": news, "brief": brief,
            "empty": not (done or n_wait or ahead or wait["open"] or (brief and news))}


def _brief():
    try:
        import notifkey
        return notifkey.news_view() == "brief"
    except Exception as _oops_e:
        oops.note(_oops_e)
        return False


def news_counts(store, a, b, labels):
    """notif-1217: 그날 소식 칸에 든 글 수를 보낸 곳별로, 많은 순. [(이름, 수), ...]"""
    import notifkey
    n = {}
    for m in store.msg_list(n=1000):
        t = notifkey._ts(m)
        if a <= t < b and not notifkey.is_brief(m) and notifkey.msg_place(m, "group") == "news":
            k = labels.get(m.get("agent")) or m.get("agent") or "?"
            n[k] = n.get(k, 0) + 1
    return sorted(n.items(), key=lambda kv: -kv[1])


def news_line(news, top=5):
    """'소식: 학교 44, Claude Code 21 외 3곳'. 없으면 ''."""
    if not news:
        return ""
    head = ", ".join("%s %d" % (k, v) for k, v in news[:top])
    return "소식: " + head + (" 외 %d곳" % (len(news) - top) if len(news) > top else "")


def _left(pct):
    return None if pct is None else max(0, 100 - int(pct))


def _reset(iso, now=None):
    try:
        t = datetime.fromisoformat(iso).astimezone().replace(tzinfo=None)
    except (TypeError, ValueError):
        return ""
    return when.say_time(t, now or datetime.now()) + "에 풀림"


def text(d):
    """메신저로 보내는 글."""
    out = ["하루 정리 · %s" % d["title"], ""]
    out.append("끝난 일 %d개" % len(d["done"]))
    for x in d["done"][:10]:
        out.append("- %s %s" % (x["at"], x["title"]))
    if len(d["done"]) > 10:
        out.append("- 외 %d개" % (len(d["done"]) - 10))
    if d.get("news"):
        out += ["", news_line(d["news"])]
    w = d["wait"]
    if d["n_wait"] or w["open"]:
        out += ["", "기다리는 것"]
        for key, name in (("asks", "확인 카드"), ("mine", "확인할 것"), ("failed", "멈춘 일")):
            if w[key]:
                out.append("- %s %d개: %s" % (name, len(w[key]), ", ".join(w[key][:3]) + (" 외" if len(w[key]) > 3 else "")))
        if w["agents"]:
            out.append("- 에이전트가 답을 기다리는 물음 %d개" % w["agents"])
        if w["open"]:
            out.append("- 아직 하는 중이거나 차례를 기다리는 일 %d개" % w["open"])
    u = d["usage"]
    five, week = _left(u["five"]), _left(u["week"])
    out += ["", "남은 한도"]
    out.append("- 5시간 %s, 이번 주 %s" % ("%d%%" % five if five is not None else "아직 모름", "%d%%" % week if week is not None else "아직 모름"))
    if u["engines"]:
        out.append("- 오늘 한 몫: " + ", ".join("%s %d번" % (e["name"], e["runs"]) for e in u["engines"][:4]))
    if d["ahead"]:
        out += ["", "내일까지 예약"]
        out += ["- %s %s%s" % (x["when"], "알림 " if x["remind"] else "", x["text"]) for x in d["ahead"][:8]]
    return "\n".join(out)


CSS = """
:root{--paper:#f2f2f2;--white:#fff;--ink:#0b0b0b;--ink2:#3b3b3b;--mute:#8b8b8b;--fill:#e6e6e6;--line:#e4e4e4;
--font:"Inter Tight","Pretendard Variable",Pretendard,-apple-system,"Apple SD Gothic Neo",system-ui,sans-serif}
@media (prefers-color-scheme:dark){:root{--paper:#060606;--white:#141414;--ink:#f4f4f4;--ink2:#cfcfcf;--mute:#8d8d8d;--fill:#222;--line:#242424;color-scheme:dark}}
*{box-sizing:border-box;margin:0}
html{-webkit-text-size-adjust:100%}
body{background:var(--paper);color:var(--ink);font:400 14px/1.55 var(--font);letter-spacing:-.005em;padding:28px 16px 48px;font-variant-numeric:tabular-nums}
main{max-width:560px;margin:0 auto}
.k{font-size:11px;font-weight:500;letter-spacing:.06em;color:var(--mute)}
h1{font-size:30px;font-weight:400;letter-spacing:-.025em;line-height:1.15;margin:6px 0 24px;text-wrap:balance}
.nums{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;margin-bottom:12px}
.num{background:var(--white);border:1px solid var(--line);border-radius:16px;padding:14px 16px 16px}
.num b{display:block;font-size:44px;font-weight:300;letter-spacing:-.04em;line-height:1.05;margin-top:6px}
.num b.zero{color:var(--mute)}
section{background:var(--white);border:1px solid var(--line);border-radius:16px;padding:16px 16px 6px;margin-top:8px}
section h2{font-size:11px;font-weight:500;letter-spacing:.06em;color:var(--mute);margin-bottom:6px}
.row{display:grid;grid-template-columns:52px 1fr;gap:0 8px;padding:10px 0;border-top:1px solid var(--line)}
.row:first-of-type{border-top:0}
.row.wide{grid-template-columns:76px 1fr}
.row .t{color:var(--mute);font-size:13px;padding-top:1px}
.row .s{grid-column:2;color:var(--mute);font-size:13px;line-height:1.5;margin-top:2px;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
.none{color:var(--mute);padding:6px 0 12px}
.bar{padding:10px 0 12px;border-top:1px solid var(--line)}
.bar:first-of-type{border-top:0}
.bar .top{display:flex;justify-content:space-between;align-items:baseline;gap:12px}
.bar .top b{font-size:22px;font-weight:400;letter-spacing:-.03em}
.bar .top span{color:var(--mute);font-size:13px}
.bar i{display:block;height:4px;border-radius:2px;background:var(--fill);margin-top:8px;overflow:hidden}
.bar i u{display:block;height:100%;background:var(--ink);border-radius:2px}
.note{color:var(--mute);font-size:13px;padding:0 0 12px}
footer{color:var(--mute);font-size:12px;margin-top:16px;text-align:center}
@media (max-width:360px){.num b{font-size:36px}.num{padding:12px}}
"""
FONT = "https://cdn.jsdelivr.net/gh/orioncactus/pretendard/dist/web/variable/pretendardvariable-dynamic-subset.min.css"
# 스크립트는 없다. 바깥에서 받는 것은 글꼴뿐이고, 어디로도 보내지 못한다.
CSP = ("default-src 'none'; style-src 'unsafe-inline' https://cdn.jsdelivr.net; font-src data: https://cdn.jsdelivr.net; "
       "img-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'")


def page(d):
    """한 장짜리 화면. 들어가는 값은 모두 escape 한다."""
    e = html.escape
    w, u = d["wait"], d["usage"]

    def num(label, n):
        return '<div class="num"><span class="k">%s</span><b%s>%d</b></div>' % (e(label), ' class="zero"' if not n else "", n)

    out = ['<!doctype html><html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">',
           '<title>하루 정리 %s</title><link rel="stylesheet" href="%s"><style>%s</style></head><body><main>' % (e(d["day"]), FONT, CSS),
           '<span class="k">하루 정리</span><h1>%s</h1>' % e(d["title"]),
           '<div class="nums">%s%s%s</div>' % (num("끝난 일", len(d["done"])), num("기다리는 것", d["n_wait"]), num("내일까지 예약", len(d["ahead"])))]
    out.append("<section><h2>끝난 일</h2>")
    if d["done"]:
        for x in d["done"]:
            out.append('<div class="row"><span class="t">%s</span><span>%s</span>%s</div>' % (e(x["at"]), e(x["title"]), '<span class="s">%s</span>' % e(x["summary"]) if x["summary"] else ""))
    else:
        out.append('<p class="none">오늘 끝난 일은 없어요.</p>')
    out.append("</section>")
    if d.get("news"):
        out.append('<section><h2>소식</h2><p class="note">%s</p></section>' % e(news_line(d["news"], top=12)[4:]))
    if d["n_wait"] or w["open"]:
        out.append("<section><h2>기다리는 것</h2>")
        for key, name in (("asks", "확인 카드"), ("mine", "확인할 것"), ("failed", "멈춘 일")):
            for t in w[key]:
                out.append('<div class="row wide"><span class="t">%s</span><span>%s</span></div>' % (name, e(t)))
        if w["agents"]:
            out.append('<div class="row wide"><span class="t">에이전트</span><span>답을 기다리는 물음 %d개</span></div>' % w["agents"])
        if w["open"]:
            out.append('<div class="row wide"><span class="t">하는 중</span><span>아직 하는 중이거나 차례를 기다리는 일 %d개</span></div>' % w["open"])
        out.append('<div style="height:6px"></div></section>')
    out.append("<section><h2>남은 한도</h2>")
    for key, name in (("five", "5시간"), ("week", "이번 주")):
        left = _left(u[key])
        if left is None:
            out.append('<div class="bar"><div class="top"><span>%s</span><span>아직 모름</span></div><i></i></div>' % name)
        else:
            out.append('<div class="bar"><div class="top"><b>%d%%</b><span>%s%s</span></div><i><u style="width:%d%%"></u></i></div>'
                       % (left, name, e(" · " + _reset(u.get(key + "Reset")) if u.get(key + "Reset") else ""), left))
    if u["engines"]:
        out.append('<p class="note">오늘 한 몫: %s</p>' % e(", ".join("%s %d번" % (x["name"], x["runs"]) for x in u["engines"][:4])))
    out.append("</section>")
    if d["ahead"]:
        out.append("<section><h2>내일까지 예약</h2>")
        for x in d["ahead"]:
            out.append('<div class="row wide" style="grid-template-columns:1fr"><span>%s%s</span><span class="s" style="grid-column:1">%s</span></div>'
                       % ("알림 · " if x["remind"] else "", e(x["text"]), e(x["when"])))
        out.append('<div style="height:6px"></div></section>')
    out.append("<footer>plop 이 %s에 모은 정리</footer></main></body></html>" % e(d["made"]))
    return "".join(out)


def _dir():
    p = os.path.join(config.DATA, "daily")
    os.makedirs(p, exist_ok=True)
    return p


def card(d):
    """plop 이 글 대신 그리는 카드 (card.py 모양). 정해진 보고라 조용히 보내고, 오늘 화면에 붙는다."""
    return {"v": 1, "title": d["title"], "sub": "하루 정리",
            "stats": [{"label": "끝난 일", "value": str(len(d["done"]))}, {"label": "기다림", "value": str(d["n_wait"])},
                      {"label": "내일 예약", "value": str(len(d["ahead"]))}],
            "rows": [{"time": x["at"], "title": x["title"]} for x in d["done"][-3:]],
            "open": {"label": "자세히", "path": "/daily/" + d["day"]}}


def send(store, sch, now=None):
    """오늘 정리를 만들어 저장하고 메신저로 보낸다. 알릴 것이 없으면 보내지 않는다. 돌려주는 것: (적어 둘 말, 참고)."""
    d = build(store, sch, now)
    if d["empty"]:
        return "오늘은 알릴 것이 없어 보내지 않음", {}
    path = os.path.join(_dir(), d["day"] + ".html")
    safefile.write_text(path, page(d))
    body = text(d)
    # notif-1217: 소식 보기가 '하루 한 장'(brief)이면 이 카드가 그날의 소식 한 줄(소식 칸, 푸시 없음). 아니면 예전처럼 조용히
    if d.get("brief"):
        mid = store.msg_send("plop", body, kind="report", label="플롭", card=card(d), nid="brief-" + d["day"])
    else:
        mid = store.msg_send("plop", body, kind="report", label="플롭", card=card(d), quiet=True)
    store.set("daily_last", {"day": d["day"], "title": d["title"], "at": d["made"], "url": "/daily/" + d["day"], "text": body,
                             "done": len(d["done"]), "waiting": d["n_wait"], "ahead": len(d["ahead"]), "msg": mid})
    store.changed()
    return "", {"msg": mid, "day": d["day"]}


def install(store, sch, routes, bad):
    """예약 조각(sch)에 하루 정리를 붙인다: 매일 한 번 돌 줄, 알아듣는 말, state.daily, 주소."""
    conf = config.get().get("daily") if isinstance(config.get().get("daily"), dict) else {}

    def row():
        r = store.q("SELECT * FROM sched WHERE kind='daily' AND status IN ('on','paused') ORDER BY id LIMIT 1")
        return dict(r[0]) if r else None

    def make(at):
        rule = {"type": "daily", "at": at}
        return sch.add("하루 정리", rule, when.next_after(rule, sch.now()), when.say_rule(rule), kind="daily", src="plop")

    if not store.get("daily_made") and not conf.get("off") and not row():   # 처음 한 번만 만든다 (지운 것을 되살리지 않는다)
        at = conf.get("at") if isinstance(conf.get("at"), str) and re.match(r"^([01]\d|2[0-3]):[0-5]\d$", conf.get("at")) else DEFAULT_AT
        make(at)
        store.set("daily_made", 1)

    sch.extra["daily"] = lambda r, late: send(store, sch, sch.now())

    def command(t):
        if _C_NOW.match(t):
            d = build(store, sch, sch.now())
            return text(d) if not d["empty"] else "오늘은 아직 끝난 일도, 기다리는 것도, 내일 예약도 없어요."
        if _C_OFF.match(t):
            r = row()
            if r and r["status"] == "on":
                sch.set_status(r["id"], "paused")
            return "하루 정리를 보내지 않을게요. \"하루 정리 켜 줘\"라고 하면 다시 보내요."
        if _C_ON.match(t):
            r = row()
            r = sch.set_status(r["id"], "on") if r else make(DEFAULT_AT)
            return "하루 정리를 %s에 보낼게요." % r["say"]
        m = _C_AT.match(t)
        if m:
            got = when.read(m.group(1), sch.now())
            if not got or got["rule"].get("type") not in ("once", "daily"):
                return "하루 정리를 받을 때를 알아듣지 못했어요. \"하루 정리 저녁 8시로 바꿔 줘\"처럼 말해 주세요."
            at = got["rule"]["at"] if got["rule"]["type"] == "daily" else got["next"].strftime("%H:%M")
            rule = {"type": "daily", "at": at}
            r = row()
            if not r:
                r = make(at)
            else:
                store.x("UPDATE sched SET rule=?, say=?, next=?, status='on', updated=? WHERE id=?",
                        (json.dumps(rule), when.say_rule(rule), when.next_after(rule, sch.now()).timestamp(), time.time(), r["id"]))
                store.changed()
            return "하루 정리를 이제 %s에 보낼게요." % when.say_rule(rule)
        return None

    sch.commands.append(command)

    def extra():
        last = store.get("daily_last")
        r = row()
        out = {"on": bool(r and r["status"] == "on")}
        if r:
            out["at"] = json.loads(r["rule"]).get("at")
        if isinstance(last, dict):
            out["last"] = {k: last[k] for k in ("day", "title", "at", "url", "done", "waiting", "ahead", "msg") if k in last}
        return {"daily": out}

    if hasattr(store, "state_fns"):
        store.state_fns.append(extra)
    else:
        def state_plus(out):
            try:
                out.update(extra())
            except Exception as _oops_e:
                oops.note(_oops_e)
        hooks.post(store, "state", state_plus, by="daily")

    def send_html(h, body):
        raw = body.encode("utf-8")
        h.send_response(200)
        h.send_header("Content-Type", "text/html; charset=utf-8")
        h.send_header("Content-Length", str(len(raw)))
        h.send_header("Cache-Control", "no-store")
        h.send_header("Content-Security-Policy", CSP)
        h.send_header("X-Content-Type-Options", "nosniff")
        h.send_header("Referrer-Policy", "no-referrer")
        h.end_headers()
        h.wfile.write(raw)

    def r_today(h, qs):
        send_html(h, page(build(store, sch, sch.now())))

    def r_day(h, qs, day):
        p = os.path.join(_dir(), day + ".html")     # day 는 주소 규칙이 숫자와 - 만 받는다
        if not os.path.isfile(p):
            raise bad(404, "그날의 하루 정리는 없어요.")
        with open(p, encoding="utf-8") as f:
            send_html(h, f.read())

    def r_txt(h, qs):
        h.send_plain(text(build(store, sch, sch.now())) + "\n")

    def r_json(h, qs):
        return build(store, sch, sch.now())

    routes += [(r"/daily", "GET", r_today), (r"/daily/(\d{4}-\d{2}-\d{2})", "GET", r_day),
               (r"/daily\.txt", "GET", r_txt), (r"/daily\.json", "GET", r_json)]
