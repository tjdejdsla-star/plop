# -*- coding: utf-8 -*-
"""사용량 집계.

- Claude 한도 비율(week, five)은 Claude Code 가 실행 중에 알려 주는 한도 안내(rate_limit_event)에서만 얻는다.
  안내에 비율이 없으면 지어내지 않고 null 로 둔다.
- gemini 는 플롭이 시킨 일에서 오늘 Gemini 도구를 부른 횟수.
- days 는 6일 전부터 오늘까지 끝낸 일 수.
"""
from __future__ import annotations
import oops  # c1-1210
import re
import time
from datetime import datetime, timedelta
import statistics, threading

STALE_SEC = 600  # 이보다 오래된 값은 est:true 로 표시

_TYPES = {"five_hour": "five", "5h": "five", "session": "five",
          "seven_day": "week", "weekly": "week", "7d": "week",
          "seven_day_opus": "week_opus", "seven_day_sonnet": "week_sonnet", "seven_day_fable": "week_fable"}


def _get(d, *names):
    for n in names:
        if isinstance(d, dict) and d.get(n) is not None:
            return d[n]
    return None


def limit_key(kind, engine="claude"):
    """엔진별 한도 저장 키. 기본 claude 는 기존 키(limit_five·limit_week) 그대로, 추가 계정은 :엔진이름."""
    base = "limit_" + str(kind)
    return base if (not engine or engine == "claude") else (base + ":" + str(engine))


def usage_cmd_key(base, engine="claude"):
    return base if (not engine or engine == "claude") else (base + ":" + str(engine))


def note_rate_limit(store, ev, engine="claude"):
    """claude 의 stream-json 에서 온 rate_limit_event 한 줄을 기록한다."""
    info = _get(ev, "rate_limit_info", "rateLimitInfo") or ev
    store.set("limit_raw", {"at": time.time(), "event": ev, "engine": engine})  # Mac 에서 실제 모양 확인용
    wins = _get(info, "unifiedWindows", "unified_windows")
    if isinstance(wins, dict) and wins:  # 실제 Claude Code(2.1.x)는 창별 비율을 여기에 담아 준다
        for name, w in wins.items():
            if isinstance(w, dict):
                _record(store, _TYPES.get(str(name)), w, engine=engine)
        return
    _record(store, _TYPES.get(str(_get(info, "rateLimitType", "rate_limit_type", "type") or "")), info, engine=engine)


def _record(store, kind, info, sure=False, engine="claude"):
    """sure=True 는 Claude Code 의 /usage 가 알려 준 값(공식 화면 그대로)이라 낮아져도 그대로 믿는다."""
    if not kind:
        return
    util = _get(info, "utilization", "used_percentage", "usedPercentage")
    reset = _get(info, "resetsAt", "resets_at")
    key = limit_key(kind, engine)
    rec = store.get(key, {}) or {}
    if isinstance(reset, (int, float)):
        reset = reset / 1000 if reset > 1e11 else reset
    else:
        reset = None
    status = _get(info, "status")
    if not sure and reset and (reset <= time.time() or (status != "rejected" and rec.get("reset") and reset < rec["reset"] - 300)):
        return   # usagefix-1203: 이미 끝난 지난 창의 안내(다시 읽은 옛 출력)는 지금 값을 덮지 않는다 (단, 방금 거절된 미래 리셋은 반영)
    if isinstance(util, (int, float)):
        pct = max(0, min(100, round(util * 100 if util <= 1 else util)))
        same = reset and rec.get("reset") and abs(reset - rec["reset"]) < 300 and rec["reset"] > time.time()
        # usagefix-1203: 다시 켤 때 돌던 AI 의 옛 출력을 처음부터 다시 읽으며 지난 한도 안내가 줄줄이 들어와
        # 같은 창 안에서 비율이 26→38→26… 으로 뒤로 갔다. 한 창 안의 사용량은 줄지 않으니 낮은 값은 버린다.
        if not sure and same and rec.get("pct") is not None and pct < rec["pct"]:
            return
        rec["pct"] = pct
        rec["seen"] = time.time()
    if reset:
        rec["reset"] = reset
    rec["status"] = _get(info, "status")
    store.set(key, rec)
    with oops.quiet():   # 한도 안내를 적어 둔다 (시작 전 어림이 "쓴 양 1 에 한도 몇 %"를 재는 데 쓴다)
        import estimate
        estimate.note_limit(store, kind, rec)


# ---------------------------------------------------------------- usagefix-1203: Claude Code /usage
# rate_limit_event 는 plop 이 Claude 를 돌릴 때만 오고, 지금 Claude Code(2.1.3xx)는 가장 빠듯한 창 하나(이번 주)만 담아 준다.
# 그래서 plop 이 쉬는 동안이나 다른 곳(Claude 앱·다른 세션)에서 쓴 몫은 숫자에 늦게 들어오고, 5시간·모델별 한도는 아예 안 보였다.
# `claude -p` 에 "/usage" 를 주면 모델을 부르지 않고(토큰 0, 1초쯤) 공식 사용량 화면 글을 돌려준다. 그 글을 읽는다.
_USAGE_LINE = re.compile(r"^\s*Current (session|week)(?:\s*\(([^)]+)\))?\s*:\s*(\d+(?:\.\d+)?)\s*%\s*used\b(.*)$", re.I | re.M)
_USAGE_RESET = re.compile(r"\bresets?\s+([^·|]+)", re.I)   # "used" 뒤에는 "day 7 of 7" 같은 말이 끼기도 해서 풀리는 때만 따로 찾는다
FULL_KEEP = 3600   # 공식 글로 확인하지 못한 "꽉 참"을 믿는 시간(초). 정말 꽉 찼으면 다음에 쓸 때 다시 거절되며 새로 적힌다
_MONTHS = {m: i + 1 for i, m in enumerate(("jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"))}
_RESET = re.compile(r"^(?:(?:[A-Za-z]+,?\s+)?([A-Za-z]{3})[a-z]*\.?\s+(\d{1,2})(?:,?\s*\d{4})?\s+at\s+)?(\d{1,2})(?::(\d{2}))?\s*(am|pm)?\s*(?:\(([^)]+)\))?\s*$", re.I)


def parse_reset(s, now=None):
    """'Dec 10 at 1am (Asia/Seoul)' · '3:30pm (Asia/Seoul)' → 초. 모르면 None."""
    m = _RESET.match(str(s or "").strip())
    if not m:
        return None
    mon, day, hh, mm, ap, tz = m.groups()
    try:
        from zoneinfo import ZoneInfo
        zone = ZoneInfo(tz) if tz else None
    except Exception:
        zone = None
    h = int(hh) % 12 + (12 if (ap or "").lower() == "pm" else 0) if ap else int(hh)
    base = datetime.fromtimestamp(now or time.time(), zone) if zone else datetime.fromtimestamp(now or time.time()).astimezone()
    try:
        if mon:
            t = base.replace(month=_MONTHS[mon.lower()[:3]], day=int(day), hour=h, minute=int(mm or 0), second=0, microsecond=0)
            if t.timestamp() < base.timestamp() - 86400 * 2:   # 해를 넘긴 날짜 (12월에 본 'Jan 2')
                t = t.replace(year=t.year + 1)
        else:
            t = base.replace(hour=h, minute=int(mm or 0), second=0, microsecond=0)
            if t.timestamp() <= base.timestamp():
                t = t + timedelta(days=1)
    except (KeyError, ValueError):
        return None
    return t.timestamp()


def parse_usage_text(text, now=None):
    """/usage 글 → [(kind, pct, reset 초|None)]. kind: five | week | week_<모델 이름 소문자>"""
    out = []
    for which, scope, pct, rest in _USAGE_LINE.findall(str(text or "")):
        reset = _USAGE_RESET.search(rest)
        if which.lower() == "session":
            kind = "five"
        else:
            s = (scope or "").strip().lower()
            kind = "week" if not s or s.startswith("all") else "week_" + re.sub(r"[^a-z0-9]+", "_", s).strip("_")
        out.append((kind, float(pct), parse_reset(reset.group(1), now) if reset else None))
    return out


def is_full(rec, now=None):
    """이 한도 창이 지금 꽉 차 있는가 (거절됐거나 100%, 아직 새로 시작하지 않음)."""
    rec = rec or {}
    return (rec.get("reset") or 0) > (now or time.time()) and (rec.get("status") == "rejected" or (rec.get("pct") or 0) >= 100)


def _forget(store, key):
    """창의 비율만 모르는 것으로 되돌린다. 거절 표시가 남으면 풀린 뒤에도 쉬게 되므로 함께 지운다."""
    rec = store.get(key) or {}
    if rec.get("pct") is not None or rec.get("status"):
        store.set(key, dict(rec, pct=None, status=None, seen=time.time()))


def full_windows(store, engine="claude"):
    """지금 꽉 찬 창 이름들. five·week 는 AI 전체, week_<모델> 은 그 모델만의 한도."""
    kinds = {"five", "week", "week_opus", "week_sonnet", "week_fable"} | set(store.get(usage_cmd_key("usage_cmd_kinds", engine)) or [])
    return {k for k in kinds if is_full(store.get(limit_key(k, engine)))}


def note_usage_text(store, text, engine="claude"):
    """/usage 글을 읽어 한도를 적는다. 이번 주 줄을 읽었으면 True.
    글에 없는 5시간·모델별 창은 지금 그 한도가 없거나 안 쓴 것이라 옛 값을 지운다(지어내지 않음).
    이번 주 줄을 못 읽으면(글 모양이 바뀜) 옛 값을 두되, 오래된 "꽉 참"은 버린다. 한도가 일찍 풀려도 그 AI 를 며칠씩 안 쓰게 되기 때문이다."""
    got = parse_usage_text(text)
    seen = set()
    for kind, pct, reset in got:
        seen.add(kind)
        info = {"utilization": pct / 100.0}   # _record 는 1 이하를 비율로 읽으니 늘 비율로 넘김 (1% 가 100% 로 읽히지 않게)
        if reset:
            info["resetsAt"] = reset
        _record(store, kind, info, sure=True, engine=engine)
    k_kinds = usage_cmd_key("usage_cmd_kinds", engine)
    if "week" not in seen:
        oops.note(ValueError("usage text"))
        for kind in full_windows(store, engine) - seen:
            lk = limit_key(kind, engine)
            if time.time() - (store.get(lk).get("seen") or 0) > FULL_KEEP:
                _forget(store, lk)
        return False
    for kind in ({"five"} | set(store.get(k_kinds) or []) | full_windows(store, engine)) - seen:
        _forget(store, limit_key(kind, engine))
    store.set(k_kinds, sorted(k for k in seen if k.startswith("week_")))
    store.set(usage_cmd_key("usage_cmd_at", engine), time.time())
    return True


def set_manual(store, data):
    """다른 조각이 안쪽 통로(/internal/usage)로 값을 써넣을 때."""
    now = time.time()
    for kind in ("five", "week"):
        if kind in data:
            rec = store.get("limit_" + kind, {}) or {}
            v = data[kind]
            rec["pct"] = None if v is None else max(0, min(100, round(float(v))))
            rec["seen"] = now
            if data.get(kind + "Reset"):
                rec["reset"] = float(data[kind + "Reset"])
            store.set("limit_" + kind, rec)
    if "gemini_add" in data:
        store.x("INSERT INTO runs(job_id,kind,started,finished,gemini,ok) VALUES(NULL,'gemini',?,?,?,1)",
                (now, now, int(data["gemini_add"])))


def _iso(ts):
    return datetime.fromtimestamp(ts).astimezone().isoformat(timespec="minutes")


def build(store):
    now = time.time()
    out = {"week": None, "five": None}
    est = False
    for kind in ("five", "week"):
        rec = store.get("limit_" + kind) or {}
        reset = rec.get("reset")
        if reset and reset > now:
            out[kind + "Reset"] = _iso(reset)
        pct = rec.get("pct")
        if pct is None or not rec.get("seen"):
            continue
        if reset and reset <= now:
            continue  # 한도가 새로 시작됐으니 옛 값은 버림 (지어내지 않음)
        out[kind] = pct
        if now - rec["seen"] > STALE_SEC:
            est = True
    t = datetime.now()
    day0 = datetime(t.year, t.month, t.day).timestamp()
    out["gemini"] = store.q("SELECT COALESCE(SUM(gemini),0) c FROM runs WHERE started>=?", (day0,))[0]["c"]
    out["days"] = store.done_days(7)
    # 오늘 엔진별로 쓴 몫 (플롭이 시킨 것만): {이름: {runs, tokens}}
    out["engines"] = {r["engine"]: {"runs": r["n"], "tokens": r["t"]} for r in store.q(
        "SELECT engine, COUNT(*) n, COALESCE(SUM(input_tokens+output_tokens),0) t FROM runs WHERE started>=? AND engine IS NOT NULL GROUP BY engine", (day0,))}
    # v1.5: 이번 주(7일) 엔진별 몫, 그리고 Claude 말고 다른 엔진이 대신 한 몫(= 아낀 Claude 사용, 어림)
    wk0 = day0 - 6 * 86400
    out["enginesWeek"] = {r["engine"]: {"runs": r["n"], "tokens": r["t"]} for r in store.q(
        "SELECT engine, COUNT(*) n, COALESCE(SUM(input_tokens+output_tokens),0) t FROM runs WHERE started>=? AND engine IS NOT NULL GROUP BY engine", (wk0,))}
    def _saved(d):
        o = [v for k, v in d.items() if k != "claude"]
        return {"runs": sum(v["runs"] for v in o), "tokens": sum(v["tokens"] for v in o)}
    out["saved"] = {"today": _saved(out["engines"]), "week": _saved(out["enginesWeek"]), "est": True}
    with oops.quiet():
        import engines as _eng
        active = set(_eng.confs().keys())
        out["engines"] = {k: v for k, v in out["engines"].items() if k in active}
        out["enginesWeek"] = {k: v for k, v in out["enginesWeek"].items() if k in active}
    with oops.quiet():   # 2026-11-30 #256: 아낀 몫을 "일 수"가 아니라 "Claude 주간 한도 몇 %"로
        lim = saved_limit(store, day0, wk0)
        if lim:
            out["saved"]["limit"] = lim
    with oops.quiet():   # 737-1211: 사용량 장 한 줄 "이번 주 맡긴 일 N개 · AI 가 일한 시간"
        out["mine"] = week_mine(store, wk0)
    if est:
        out["est"] = True
    with oops.quiet():   # use2-1211(398·399) 선불 잔액·읽기 끔
        import aiusage, keylend
        if aiusage.read_off(store):
            out["read_off"] = True
        bal = keylend.balances()
        if bal:
            out["balances"] = bal
    with oops.quiet():   # plopfix-337: AI마다 요금제에 맞는 사용량 (aiusage.py)
        import aiusage
        out["plans"] = aiusage.public(store, out, datetime(t.year, t.month, 1).timestamp(), wk0)
        with oops.quiet():   # new1-1210: 가장 먼저 닿는 한도 한 줄(state.usage.reach.say)
            import pace
            out["reach"] = pace.reach(out["plans"])
    return out



def week_mine(store, since):
    """이번 주(7일) 내가 맡긴 일 수와 AI 가 일한 시간(737-1211). 나눠 돈 하위 일·대화 답·취소한 일은 세지 않음."""
    n = store.q("SELECT COUNT(*) c FROM jobs WHERE created>=? AND parent IS NULL AND status!='canceled' "
                "AND COALESCE(kind,'')!='quick'", (since,))[0]["c"]
    r = store.q("SELECT COALESCE(SUM(CASE WHEN duration_ms>0 THEN duration_ms/1000.0 "
                "WHEN finished>started THEN MIN(finished-started, 21600) ELSE 0 END),0) s FROM runs WHERE started>=?",
                (since,))[0]["s"]
    secs = int(r or 0)
    if not n and not secs:
        return {"jobs": 0, "secs": 0, "say": "이번 주 맡긴 일은 아직 없어요"}
    h, m = secs // 3600, (secs % 3600) // 60
    took = ("%d시간 %d분" % (h, m)) if h else ("%d분" % max(m, 1))
    return {"jobs": int(n), "secs": secs, "say": "이번 주 맡긴 일 %d개 · AI 가 일한 시간 %s" % (n, took)}

# ---------------------------------------------------------------- 아낀 Claude 한도 (#256)
# 예전 "아낀 사용량"은 Claude 말고 다른 AI 가 한 실행 수의 몫이었다. 대화 한 줄, 일을 나누는 짧은 계획까지 일 하나로 세어
# 크게 부풀었다(대화·계획이 몫의 대부분). 새 기준: 다른 AI 가 대신 한 것을 Claude 가 했다면 Claude 주간 한도를 몇 % 썼을지.
#   일(작업)    같은 종류·크기의 일을 Claude 가 했을 때 쓴 양의 가운데 값 (estimate.one, 없으면 Claude 작업 한 번의 가운데 값)
#   이어 시키기·대화·계획   Claude 가 같은 종류를 한 번 할 때 쓴 양의 가운데 값
#   쓴 양 → 한도 %   estimate.calib (Claude 가 알려 준 한도 비율과 플롭이 쓴 양을 견줘 잰 값)
# 견줄 기록이 모자라면 지어내지 않고 None.
_SAVED_CACHE = {"at": 0, "out": None}
_SAVED_KINDS = ("work", "followup", "talk", "plan")


def _typical_costs(store, since):

    samples = {kind: [] for kind in _SAVED_KINDS}
    placeholders = ",".join("?" for _ in _SAVED_KINDS)
    rows = store.q(f"""SELECT kind, cost FROM runs WHERE kind IN ({placeholders})
                       AND IFNULL(engine,'claude')='claude' AND cost>0 AND started>?""",
                   (*_SAVED_KINDS, since))
    for row in rows:
        samples[row["kind"]].append(row["cost"])
    return {kind: statistics.median(costs) for kind, costs in samples.items() if len(costs) >= 3}


def saved_limit(store, day0, wk0):
    now = time.time()
    if _SAVED_CACHE["out"] is not None and now - _SAVED_CACHE["at"] < 120:
        return _SAVED_CACHE["out"]
    import estimate
    cal = estimate.calib(store, "week")
    out = None
    if cal and cal.get("k"):
        k = float(cal["k"])
        typical = _typical_costs(store, now - 14 * 86400)
        # 한 번의 집계에서 종류·요구·크기가 같은 일은 같은 비교 표본을 쓴다.
        work_costs = {}
        rows = store.q("SELECT r.engine, r.kind, r.job_id, r.started, j.need, j.size, j.kind jkind FROM runs r LEFT JOIN jobs j ON j.id=r.job_id "
                       "WHERE r.started>=? AND IFNULL(r.engine,'claude')!='claude' AND IFNULL(r.ok,1)=1", (wk0,))
        by, week, today, jobs, talks = {}, 0.0, 0.0, set(), 0
        for r in rows:
            kind = r["kind"] if r["kind"] in _SAVED_KINDS else None
            if not kind:
                continue
            cost = None
            if kind == "work" and r["job_id"]:
                need, size, job_kind = r["need"], r["size"], r["jkind"]
                profile = (need, size, job_kind)
                if profile not in work_costs:
                    e = estimate.one(store, {"need": need, "size": size, "kind": job_kind}, engine="claude")
                    work_costs[profile] = e["cost"][1] if e.get("cost") and e.get("engine") == "claude" else None
                cost = work_costs[profile]
            if cost is None:
                cost = typical.get(kind) or (typical.get("work") if kind == "followup" else None)
            if not cost:
                continue
            pct = cost * k
            week += pct
            if r["started"] >= day0:
                today += pct
            b = by.setdefault(r["engine"], {"week": 0.0, "jobs": 0, "talks": 0})
            b["week"] += pct
            if kind in ("work", "followup") and r["job_id"]:
                if (r["engine"], r["job_id"]) not in jobs:
                    b["jobs"] += 1
                jobs.add((r["engine"], r["job_id"]))
            elif kind == "talk":
                b["talks"] += 1
                talks += 1
        for b in by.values():
            b["week"] = round(b["week"], 1)
        out = {"week": round(week, 1), "today": round(today, 1), "jobs": len({j for _, j in jobs}), "talks": talks, "by": by,
               "basis": "다른 AI 가 대신 한 일을 Claude 가 했다면 쓴 이번 주 한도(어림)"}
    _SAVED_CACHE.update(at=now, out=out)
    return out


_RUN_TOTALS = """COUNT(*) runs,
    COALESCE(SUM(input_tokens),0) input_tokens, COALESCE(SUM(output_tokens),0) output_tokens,
    COALESCE(SUM(cache_read),0) cache_read_tokens, COALESCE(SUM(cache_write),0) cache_write_tokens,
    COALESCE(SUM(duration_ms),0) duration_ms, ROUND(COALESCE(SUM(cost),0),4) cost_usd_equiv,
    COALESCE(SUM(gemini),0) gemini"""


def _daily_runs(store, start, days):
    # 상세 화면의 하루는 시작 시각부터 24시간이다. 비어 있는 날도 한 줄을 돌려준다.
    if days == 1:
        row = store.q(f"SELECT {_RUN_TOTALS} FROM runs WHERE started >= ? AND started < ?",
                      (start, start + 86400))[0]
        return [dict(row, date=datetime.fromtimestamp(start).strftime("%Y-%m-%d"))]
    rows = store.q(f"""SELECT CAST((started - ?) / 86400 AS INTEGER) AS day_index, {_RUN_TOTALS}
                       FROM runs WHERE started >= ? AND started < ? GROUP BY day_index""",
                   (start, start, start + days * 86400))
    by_day = {}
    for row in rows:
        totals = dict(row)
        index = totals.pop("day_index")
        by_day[index] = totals
    empty = dict(runs=0, input_tokens=0, output_tokens=0, cache_read_tokens=0,
                 cache_write_tokens=0, duration_ms=0, cost_usd_equiv=0.0, gemini=0)
    return [dict(by_day.get(i, empty), date=datetime.fromtimestamp(start + i * 86400).strftime("%Y-%m-%d"))
            for i in range(days)]


def detail(store, days=7):
    """일별·일감별 사용 기록 (GET /usage/detail)."""
    days = max(1, min(90, int(days)))
    t = datetime.now()
    day0 = datetime(t.year, t.month, t.day).timestamp()
    start = day0 - 86400 * (days - 1)
    out_days = _daily_runs(store, start, days)
    totals = dict(store.q(f"SELECT {_RUN_TOTALS} FROM runs WHERE started>=?", (start,))[0])
    top = [dict(r) for r in store.q(
        "SELECT r.job_id, j.title, COALESCE(SUM(r.output_tokens),0) output_tokens, COALESCE(SUM(r.input_tokens),0) input_tokens, ROUND(COALESCE(SUM(r.cost),0),4) cost_usd_equiv, COALESCE(SUM(r.duration_ms),0) duration_ms FROM runs r LEFT JOIN jobs j ON j.id=r.job_id WHERE r.started>=? AND r.job_id IS NOT NULL GROUP BY r.job_id ORDER BY output_tokens DESC LIMIT 20", (start,))]
    raw = store.get("limit_raw")
    by_engine = [dict(r) for r in store.q(
        f"SELECT COALESCE(engine,'claude') engine, COALESCE(model,'') model, kind, {_RUN_TOTALS} FROM runs WHERE started>=? GROUP BY 1,2,3 ORDER BY output_tokens DESC", (start,))]
    return {"days": out_days, "totals": totals, "top_jobs": top, "by_engine": by_engine, "limit_last_seen": raw}


def install_refresh(store, worker, routes, Bad):
    """POST /usage/refresh — 쿨다운(엔진·모델·한도 대기)을 풀고 aiusage.refresh() 를 강제로 실행한다."""
    import engines

    def _run_refresh():
        import aiusage
        try:
            aiusage.refresh(store, force_account=True)
        except TypeError:
            aiusage.refresh(store)

    def r_usage_refresh(self, qs):
        d = self.body()
        clear = d.get("clear_cooldown", True) is not False
        engine = str(d.get("engine") or "").strip() or None
        if engine and not engines.get(engine):
            raise Bad(400, "모르는 엔진이에요: %s" % engine)
        cleared = worker.clear_cooldown(engine) if clear else {"engines": [], "models": [], "paused": False}
        import aiusage
        refreshed = False
        refreshing = False
        if d.get("sync"):
            _run_refresh()
            refreshed = True
        elif aiusage._busy.locked():
            if hasattr(aiusage, "_force_pending"):
                aiusage._force_pending.set()
            refreshing = True
        else:
            t = threading.Thread(target=_run_refresh, daemon=True)
            t.start()
            t.join(timeout=8)
            refreshed = not t.is_alive()
            refreshing = t.is_alive()
        store.changed()
        return {"ok": True, "cleared": cleared, "refreshed": refreshed, "refreshing": refreshing, "usage": build(store)}

    def r_usage_settings(self, qs):   # use2-1211(399) 사용량 읽기 켜고 끄기
        import aiusage
        if getattr(self, "command", "GET") == "POST":
            d = self.body()
            if not isinstance(d.get("read"), bool):
                raise Bad(400, "read 는 true 나 false 예요.")
            aiusage.set_read(store, d["read"])
        return {"read": not aiusage.read_off(store),
                "say": "사용량을 읽어요." if not aiusage.read_off(store) else "사용량을 읽지 않아요. 한도 예측과 AI 나누기는 어림으로 해요."}

    with oops.quiet():   # use2-1211(398) 모자란 잔액은 문제 줄로
        import diag, keylend
        if keylend.balance_problems not in diag.EXTRA:
            diag.EXTRA.append(keylend.balance_problems)
    routes[:0] = [(r"/usage/settings", "GET", r_usage_settings), (r"/usage/settings", "POST", r_usage_settings)]   # use2-1211
    routes[:0] = [(r"/usage/refresh", "POST", r_usage_refresh)]
