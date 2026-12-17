# -*- coding: utf-8 -*-
"""시작 전에 걸릴 시간과 사용 한도 어림.

AI 를 부르지 않는다. 이 플롭에 쌓인 기록(runs, jobs, 한도 안내)만으로 셈하므로 어림하는 데 한도를 쓰지 않는다.

  시간   비슷한 일(같은 AI · 같은 종류 · 같은 크기)이 끝나는 데 걸린 시간의 가운데 범위(25%~80%).
         비슷한 기록이 3개가 안 되면 조건을 하나씩 풀고(같은 AI 와 크기 → 같은 종류와 크기 → 같은 크기), 그래도 없으면 보통 값을 쓴다.
         확인 카드의 답을 기다린 시간은 뺀다. 미션으로 나눈 일은 순서(after)를 따라 가장 긴 길을 더한다.
  한도   Claude Code 가 일할 때마다 알려 주는 한도 비율(5시간, 이번 주)을 적어 두었다가(limit_log),
         두 안내 사이에 비율이 얼마나 올랐는지와 그 사이에 플롭이 쓴 양을 견줘 "쓴 양 1 에 한도 몇 %"인지를 잰다.
         같은 Mac 의 다른 Claude 세션도 같은 한도를 쓰므로 이 값은 "많아야 이만큼"이다(기록이 쌓일수록 실제에 가까워진다).
         견줄 기록이 3쌍이 안 되면 지어내지 않고 한도 어림을 비워 둔다. 한도를 알려 주지 않는 AI(Gemini 등)와
         내 컴퓨터에서 도는 AI 는 시간만 어림한다.

설정(data/config.json 의 "estimate"):
  on            false 면 어림하지 않는다 (기본 true)
  ask           never(기본, 보여 주기만) | over(남은 한도를 넘길 것 같을 때만 시작 전에 묻기) | big(큰 일은 늘 묻기)
  five_per_usd  직접 정한 값: 쓴 양 1 에 5시간 한도 몇 %  (적으면 잰 값 대신 쓴다)
  week_per_usd  직접 정한 값: 쓴 양 1 에 이번 주 한도 몇 %
"""
from __future__ import annotations
import oops  # c1-1210
import bisect, json, threading, time

import config
import engines

MIN_N = 3              # 이만큼은 있어야 그 묶음의 기록을 믿는다
KEEP_DAYS = 60         # 이보다 오래된 기록은 보지 않는다
MIN_COST = 0.3         # 한도를 잴 때, 두 안내 사이에 플롭이 이만큼은 썼어야 견준다
MIN_PAIRS = 3          # 견준 쌍이 이만큼은 있어야 한도를 어림한다
WINDOW = {"five": 5 * 3600, "week": 48 * 3600}   # 이보다 멀리 떨어진 두 안내는 견주지 않는다
DEFAULT = {            # 기록이 없을 때의 보통 값(초): (짧게, 가운데, 길게)
    "light": (30, 75, 150), "normal": (90, 210, 420), "heavy": (420, 840, 1500),
    "review": (60, 120, 240), "talk": (5, 15, 40)}
BASIS = {"same": "같은 AI 가 한 비슷한 일 %d개의 기록으로 어림했어요.", "engine": "같은 AI 가 한 같은 크기의 일 %d개의 기록으로 어림했어요.",
         "kind": "같은 종류의 일 %d개의 기록으로 어림했어요.", "size": "같은 크기의 일 %d개의 기록으로 어림했어요.",
         "default": "아직 비슷한 기록이 없어 보통 값으로 어림했어요."}

_lock = threading.Lock()
_cache = {"at": 0, "rows": None, "calib": {}}


def forget():
    """기억해 둔 기록을 버린다 (시험용, 설정을 바꾼 뒤)."""
    with _lock:
        _cache.update(at=0, rows=None, calib={})


def settings():
    e = config.get().get("estimate")
    e = e if isinstance(e, dict) else {}
    num = lambda v: float(v) if isinstance(v, (int, float)) and not isinstance(v, bool) and v > 0 else None
    return {"on": e.get("on") is not False, "ask": e.get("ask") if e.get("ask") in ("never", "over", "big") else "never",
            "five_per_usd": num(e.get("five_per_usd")), "week_per_usd": num(e.get("week_per_usd"))}


# ---------------------------------------------------------------- 저장소
def ensure(store):
    """한도 안내를 적어 둘 표. 없으면 만든다 (여러 번 불러도 된다)."""
    with store.lock:
        store.db.execute("CREATE TABLE IF NOT EXISTS limit_log(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, kind TEXT, pct REAL, reset REAL)")
        store.db.execute("CREATE INDEX IF NOT EXISTS limit_log_kind ON limit_log(kind, at)")
        if "est" not in [r[1] for r in store.db.execute("PRAGMA table_info(jobs)").fetchall()]:
            store.db.execute("ALTER TABLE jobs ADD COLUMN est TEXT")


def note_limit(store, kind, rec):
    """한도 안내 한 번을 적는다 (usage._record 가 부른다). 값이 그대로면 5분에 한 번만."""
    try:
        pct, reset = rec.get("pct"), rec.get("reset")
        if kind not in ("five", "week") or not isinstance(pct, (int, float)):
            return
        now = time.time()
        last = store.q("SELECT at, pct, reset FROM limit_log WHERE kind=? ORDER BY id DESC LIMIT 1", (kind,))
        if last and last[0]["pct"] == pct and abs((last[0]["reset"] or 0) - (reset or 0)) < 120 and now - last[0]["at"] < 300:
            return
        store.x("INSERT INTO limit_log(at,kind,pct,reset) VALUES(?,?,?,?)", (now, kind, float(pct), reset))
        if now % 50 < 1:   # 가끔 옛 기록을 치운다
            store.x("DELETE FROM limit_log WHERE at<?", (now - KEEP_DAYS * 86400,))
        with _lock:
            _cache["calib"] = {}
    except Exception as _oops_e:
        oops.note(_oops_e)


# ---------------------------------------------------------------- 기록 읽기
def _size(j):
    if j.get("kind") == "review":
        return "review"
    return j.get("size") if j.get("size") in ("light", "heavy") else "normal"


def history(store, fresh=False):
    """끝난 일마다 한 줄: {"engine", "need", "size", "sec", "cost"}. 1분 동안 기억해 둔다."""
    now = time.time()
    with _lock:
        if not fresh and _cache["rows"] is not None and now - _cache["at"] < 60:
            return _cache["rows"]
    since = now - KEEP_DAYS * 86400
    waits = {r["job_id"]: r["w"] or 0 for r in store.q(
        "SELECT job_id, SUM(decided-created) w FROM asks WHERE blocking=1 AND decided IS NOT NULL AND job_id IS NOT NULL AND created>? GROUP BY job_id", (since,))}
    rows = []
    for r in store.q(
            "SELECT j.id, j.engine, j.need, j.size, j.kind, "
            "SUM(CASE WHEN r.duration_ms>0 THEN r.duration_ms/1000.0 ELSE r.finished-r.started END) sec, COALESCE(SUM(r.cost),0) cost "
            "FROM jobs j JOIN runs r ON r.job_id=j.id WHERE j.status='done' AND j.finished>? AND IFNULL(j.kind,'')!='project' "
            "AND r.kind='work' GROUP BY j.id", (since,)):
        sec = (r["sec"] or 0) - waits.get(r["id"], 0)
        if sec <= 0:
            continue
        rows.append({"engine": r["engine"], "need": r["need"], "size": _size(dict(r)), "sec": sec, "cost": r["cost"] or 0})
    with _lock:
        _cache["rows"], _cache["at"] = rows, now
    return rows


def _q(vals, p):
    """정렬된 값들의 p(0~1) 자리 값 (사이는 잇는다)."""
    if len(vals) == 1:
        return vals[0]
    x = p * (len(vals) - 1)
    i = int(x)
    return vals[i] if i + 1 >= len(vals) else vals[i] + (vals[i + 1] - vals[i]) * (x - i)


def _band(vals):
    v = sorted(vals)
    return (_q(v, 0.25), _q(v, 0.5), _q(v, 0.8))


def _eng(name):
    try:
        return engines.get(name) if name else None
    except Exception:
        return None


def _same_kind(a, b):
    """cardinfo-1210: 같은 Claude Code 를 구독으로 쓰든 열쇠로 쓰든 한 번에 쓰는 양은 같다(열쇠 엔진은 기록이 적어 돈 어림이 늘 비던 것)."""
    ea, eb = _eng(a or "claude"), _eng(b)
    return ea is not None and eb is not None and ea.type == eb.type == "claude_code"


def one(store, j, engine=None):
    """일 하나(미션, 검토 포함)의 어림. → {"sec": (짧게, 가운데, 길게), "cost": (…)|None, "n", "by", "engine"}"""
    name = engine or (j.get("pick") or {}).get("engine") or j.get("engine")
    size, need = _size(j), j.get("need")
    rows = history(store)
    tries = []
    if name and need:
        tries.append(("same", lambda r: r["engine"] == name and r["need"] == need and r["size"] == size))
    if name:
        tries.append(("engine", lambda r: r["engine"] == name and r["size"] == size))
    if need:
        tries.append(("kind", lambda r: r["need"] == need and r["size"] == size))
    tries.append(("size", lambda r: r["size"] == size))
    for by, f in tries:
        hit = [r for r in rows if f(r)]
        if len(hit) >= MIN_N:
            cost = [r["cost"] for r in hit if r["cost"] > 0 and (not name or r["engine"] == name or _same_kind(r["engine"], name))]
            return {"sec": _band([r["sec"] for r in hit]), "cost": _band(cost) if len(cost) >= MIN_N else None, "n": len(hit), "by": by, "engine": name}
    return {"sec": DEFAULT[size], "cost": None, "n": 0, "by": "default", "engine": name}


# ---------------------------------------------------------------- 한도 재기
def calib(store, kind):
    """쓴 양 1 에 한도(kind: five|week) 몇 % 인가. → {"k", "n", "src": "measured"|"user"} 또는 None(아직 모름)"""
    st = settings()
    if st[kind + "_per_usd"]:
        return {"k": st[kind + "_per_usd"], "n": 0, "src": "user"}
    with _lock:
        hit = _cache["calib"].get(kind)
        if hit and time.time() - hit[0] < 120:
            return hit[1]
    out = _measure(store, kind)
    with _lock:
        _cache["calib"][kind] = (time.time(), out)
    return out


def _measure(store, kind):
    since = time.time() - 14 * 86400
    logs = [dict(r) for r in store.q("SELECT at, pct, reset FROM limit_log WHERE kind=? AND at>? ORDER BY at DESC LIMIT 300", (kind, since))][::-1]
    if len(logs) < 2:
        return None
    # 한도를 알려 주는 엔진(Claude Code)이 쓴 것만 센다. 시작과 끝이 두 안내 사이에 온전히 든 실행만.
    names = [n for n, c in engines.confs().items() if c.get("type") == "claude_code"] or ["claude"]
    runs = store.q("SELECT started, finished, cost FROM runs WHERE cost>0 AND finished>? AND IFNULL(engine,'claude') IN (%s) ORDER BY finished"
                   % ",".join("?" * len(names)), (since,) + tuple(names))
    ratios = list(_window_ratios(logs, runs, WINDOW[kind]))
    if len(ratios) < MIN_PAIRS:
        return None
    ratios.sort()
    k = ratios[int(len(ratios) * 0.1)] if len(ratios) >= 10 else ratios[0]   # 다른 세션이 함께 쓴 사이는 값이 커지므로 작은 쪽을 믿는다
    return {"k": round(k, 4), "n": len(ratios), "src": "measured"}


def _window_ratios(logs, runs, window):
    """시작 안내마다 실행을 한 번씩 읽고, 끝 안내가 바뀌면 해당 비용까지 합산한다."""
    if not runs:
        return
    ends = [r["finished"] for r in runs]
    for i, start in enumerate(logs):
        at = start["at"]
        next_run = bisect.bisect_left(ends, at)
        earliest = at - 60
        eligible = []
        cost = 0
        for j in range(i + 1, len(logs)):
            end = logs[j]
            if end["at"] - at > window:
                break
            if abs((start["reset"] or 0) - (end["reset"] or 0)) > 120 or end["pct"] < start["pct"]:
                continue
            if next_run < len(runs) and ends[next_run] <= end["at"]:
                stop = bisect.bisect_right(ends, end["at"], next_run)
                eligible.extend(r["cost"] for r in runs[next_run:stop] if r["started"] >= earliest)
                next_run = stop
                # sum의 소수 합산은 파이썬 판마다 다르다. 경계에서 기존 판정과 같은 방식으로 더한다.
                cost = sum(eligible)
            if cost >= MIN_COST:
                # 한도 안내가 정수로 반올림되어 올라간 몫에 1을 더한다.
                yield (end["pct"] - start["pct"] + 1.0) / cost


def remaining(store, kind):
    """지금 남은 한도(%)와 풀리는 시각. 모르거나 오래된 값이면 (None, None)."""
    rec = store.get("limit_" + kind) or {}
    now = time.time()
    if rec.get("pct") is None or not rec.get("seen") or not rec.get("reset") or rec["reset"] <= now:
        return None, None
    return max(0, 100 - rec["pct"]), rec["reset"]


# ---------------------------------------------------------------- 쉬운 말
def dur(sec):
    sec = max(0, sec)
    if sec < 45:
        return "1분 안쪽"
    m = sec / 60.0
    if m < 10:
        return "%d분" % max(1, round(m))
    if m < 55:
        return "%d분" % (int(round(m / 5.0)) * 5)
    m = int(round(m / 10.0)) * 10
    return "%d시간" % (m // 60) + (" %d분" % (m % 60) if m % 60 else "")


def span(lo, hi):
    a, b = dur(lo), dur(hi)
    if a == b:
        return a if a.endswith("안쪽") else "약 " + a
    if a.endswith("안쪽"):
        return b + " 안쪽"
    if a.endswith("분") and b.endswith("분") and "시간" not in a + b:
        return "%s~%s" % (a[:-1], b)
    return "%s~%s" % (a, b)


def pct_text(lo, hi):
    if hi < 1:
        return "1% 안쪽"
    a, b = int(round(lo)), max(1, int(round(hi)))
    return "약 %d%%" % b if a >= b or a < 1 else "%d~%d%%" % (a, b)


# ---------------------------------------------------------------- 일의 어림
def _limit(store, cost, name):
    """쓴 양의 범위를 한도 비율로. → (limit 또는 None, 한도를 비운 까닭 또는 None)"""
    eng = _eng(name)
    if eng is not None and eng.auth == "local":
        return None, "내 컴퓨터에서 도는 AI 라 한도를 쓰지 않아요."
    if eng is not None and eng.type != "claude_code":
        return None, "%s 는 한도를 알려 주지 않아 시간만 어림했어요." % eng.label
    if eng is not None and eng.auth == "key":   # cardinfo-1210 종량제 열쇠: 한도가 아니라 실제로 낼 돈
        if not cost:
            return None, "쓸 돈은 기록이 조금 더 쌓이면 보여 줄게요."
        lo, hi = round(cost[0], 2), round(cost[2], 2)
        txt = ("$%.2f 안쪽" % max(hi, 0.01)) if lo < 0.01 or lo == hi else "$%.2f~%.2f" % (lo, hi)
        return {"money": {"min": lo, "max": hi}, "text": "종량제 " + txt}, None
    if not cost:
        return None, "한도 어림은 기록이 조금 더 쌓이면 보여 줄게요."
    out = {}
    for kind in ("five", "week"):
        c = calib(store, kind)
        if c:
            out[kind] = {"min": round(cost[0] * c["k"], 1), "max": round(cost[2] * c["k"], 1)}
    if "five" not in out:
        return None, "한도 어림은 기록이 조금 더 쌓이면 보여 줄게요."
    out["text"] = "5시간 한도의 " + pct_text(out["five"]["min"], out["five"]["max"])
    return out, None


def _sum(costs):
    costs = [c for c in costs if c]
    return tuple(sum(c[i] for c in costs) for i in range(3)) if costs else None


def for_job(store, j):
    """줄에 선 일 하나(프로젝트면 미션을 모아서)의 어림. 화면에 보일 모양으로 돌려준다."""
    kids = [k for k in store.children(j["id"]) if k["status"] != "canceled"] if j.get("kind") == "project" else []
    if kids:
        est = {k["id"]: one(store, k) for k in kids}
        ends = {}
        for k in kids:   # 먼저 끝나야 하는 미션을 따라 가장 긴 길
            after = [int(a) for a in str(k.get("after") or "").split(",") if a.strip().isdigit()]
            start = [max([ends[a][i] for a in after if a in ends] or [0]) for i in range(3)]
            ends[k["id"]] = [start[i] + est[k["id"]]["sec"][i] for i in range(3)]
        sec = tuple(max(e[i] for e in ends.values()) for i in range(3))
        if any(k.get("kind") == "review" for k in kids):   # 검토에서 고칠 것이 나오면 한 번 더 고친다
            last = [k for k in kids if k.get("kind") != "review"][-1]
            sec = (sec[0], sec[1], sec[2] + est[last["id"]]["sec"][1])
        by_eng = {}
        for k in kids:
            by_eng.setdefault(est[k["id"]]["engine"], []).append(est[k["id"]]["cost"])
        n = min(e["n"] for e in est.values())
        by = "default" if any(e["by"] == "default" for e in est.values()) else "size"
        limit, note = None, None
        for name, costs in by_eng.items():   # 한도를 알려 주는 AI 가 맡은 미션만 한도에 든다
            got, why = _limit(store, _sum(costs) if all(costs) else None, name)
            limit, note = limit or got, note or why
        basis = "미션 %d개를 따로 어림해 더했어요." % len([k for k in kids if k.get("kind") != "review"])
        name = None
    else:
        e = one(store, j)
        sec, n, by, name = e["sec"], e["n"], e["by"], e["engine"]
        limit, note = _limit(store, e["cost"], name)
        basis = BASIS[by] % n if by != "default" else BASIS[by]
    out = {"time": {"min": int(sec[0]), "max": int(sec[2]), "text": span(sec[0], sec[2])}, "limit": limit,
           "basis": basis, "sure": "low" if by == "default" or n < 5 else ("high" if by in ("same", "engine") and n >= 10 else "mid"),
           "big": bool(kids) or _size(j) == "heavy", "at": int(time.time())}
    if note and not limit:
        out["limit_note"] = note
    if limit and limit.get("five"):
        left, reset = remaining(store, "five")
        if left is not None and limit["five"]["max"] > left:
            out["over"] = True
            out["warn"] = ("남은 5시간 한도(%d%%)보다 많이 쓸 수 있어요. 도중에 한도에 닿으면 멈췄다가 %s에 풀리면 스스로 이어서 해요."
                           % (left, time.strftime("%H:%M", time.localtime(reset))))
    out["text"] = out["time"]["text"] + ((" · " + limit["text"]) if limit else "")
    return out


def attach(worker, jid):
    """줄에 선 일에 어림을 적어 둔다 (딸린 미션에는 적지 않는다). 실패해도 일은 그대로 간다."""
    try:
        store = worker.store
        if not settings()["on"]:
            return None
        j = store.job(jid)
        if not j or j.get("parent") or j["status"] not in ("planning", "queued"):
            return None
        est = for_job(store, j)
        store.update_job(jid, quiet=True, est=json.dumps(est, ensure_ascii=False))
        return est
    except Exception:
        return None


def refresh(worker, jid):
    """cardinfo-1210: 일을 실제로 맡을 AI 가 정해진 뒤(시작할 때, 이어서 시킬 때) 어림을 그 AI 기준으로 다시 적는다.
    줄에 설 때 미리 적은 어림은 그때 짐작한 AI 기준이라, 한도로 다른 AI 가 맡거나 이어서 시키면 맞지 않았다. 물은 기록(asked)은 지킨다."""
    try:
        if not settings()["on"]:
            return None
        store = worker.store
        j = store.job(jid)
        if not j or j.get("parent"):
            return None
        est = for_job(store, j)
        try:
            old = json.loads(j["est"]) if j.get("est") else {}
        except (ValueError, TypeError):
            old = {}
        if isinstance(old, dict) and old.get("asked"):
            est["asked"] = old["asked"]
        if j.get("followup"):
            est["basis"] = "이어서 시킨 차례예요. " + est.get("basis", "")
        store.update_job(jid, quiet=True, est=json.dumps(est, ensure_ascii=False))
        return est
    except Exception:
        return None


def attach_entry(worker, eid):
    """글 하나에서 나온 일들에 어림을 적는다 (나누기가 끝난 뒤, 줄에 서기 전에)."""
    try:
        for r in worker.store.q("SELECT id FROM jobs WHERE entry_id=? AND parent IS NULL AND status='planning'", (eid,)):
            attach(worker, r["id"])
    except Exception as _oops_e:
        oops.note(_oops_e)


def public(j):
    """화면용: 일에 적어 둔 어림 (없으면 None)."""
    try:
        d = json.loads(j.get("est")) if j.get("est") else None
    except (ValueError, TypeError):
        return None
    if not isinstance(d, dict):
        return None
    return {k: d[k] for k in ("text", "time", "limit", "limit_note", "basis", "sure", "big", "warn", "over", "asked") if d.get(k) is not None}


# ---------------------------------------------------------------- 시작 전에 묻기
def hold(worker, j):
    """이 일을 시작 전에 물어야 하면 카드를 올리고 True(그동안 줄에 세워 둔다). 설정 estimate.ask 가 never 면 늘 False.

    over: 남은 5시간 한도를 넘길 것 같을 때만.  big: 큰 일(미션으로 나눈 일, 크다고 본 일)은 늘.
    답이 "허용"이거나 기다리는 시간 안에 답이 없으면 시작하고, "거절"이면 그 일을 그만둔다. 한 일에 한 번만 묻는다.
    미션과 검토는 속한 큰 일의 어림을 따른다."""
    try:
        ask = settings()["ask"]
        try:
            import permissions
            if permissions.allow_every():   # 모두 맡기기: 시작 전에도 묻지 않는다 (2026-11-30)
                return False
        except Exception as _oops_e:
            oops.note(_oops_e)
        if ask == "never" or j.get("followup"):
            return False
        store = worker.store
        top = store.job(j["parent"]) if j.get("parent") else j
        if not top or not top.get("est") or top.get("followup"):
            return False
        est = json.loads(top["est"])
        asked = est.get("asked")
        if asked:   # 이미 물었다: 답을 본다
            a = store.ask(asked)
            if a and a["status"] == "pending":
                return True
            if a and a["status"] == "denied":
                if top["status"] not in ("canceled", "done"):
                    store.note(top["id"], "어림을 보고 시작하지 않기로 했어요.", quiet=True)
                    worker.cancel(top["id"])
                return True
            return False
        if not (est.get("over") if ask == "over" else est.get("big")):
            return False
        what = "걸릴 시간 %s" % est["time"]["text"] + (", %s쯤 쓸 것 같아요." % est["limit"]["text"] if est.get("limit") else "쯤으로 보여요.")
        more = {"say": est.get("warn") or est.get("basis") or "", "if_yes": "지금 시작해요.",
                "if_no": "이 일을 그만둬요. 나중에 다시 맡길 수 있어요.", "does": [what]}
        wait = max(60, int(float(config.get().get("ask_wait_min") or 60) * 60))
        aid = store.add_ask("estimate", "시작해도 될까요?", what, top["title"], job_id=top["id"], blocking=True, timeout=wait,
                            why="어림이 %s 시작 전에 여쭤봐요." % ("남은 한도보다 커서" if est.get("over") else "큰 일이라"), more=more)
        est["asked"] = aid
        store.update_job(top["id"], quiet=True, est=json.dumps(est, ensure_ascii=False))
        return True
    except Exception:
        return False


# ---------------------------------------------------------------- 바로 답하기(같이 묻기)의 어림
def for_talk(store, names):
    """물음 하나에 names 의 AI 들이 따로 답할 때의 어림 (답은 함께 오므로 시간은 가장 느린 쪽, 한도는 더한다)."""
    since = time.time() - KEEP_DAYS * 86400
    secs, costs, limit = [], [], None
    for name in names:
        rows = store.q("SELECT CASE WHEN duration_ms>0 THEN duration_ms/1000.0 ELSE finished-started END sec, cost FROM runs "
                       "WHERE kind='talk' AND ok=1 AND IFNULL(engine,'claude')=? AND started>? ORDER BY id DESC LIMIT 60", (name, since))
        secs.append(_band([r["sec"] for r in rows]) if len(rows) >= MIN_N else DEFAULT["talk"])
        cost = [r["cost"] for r in rows if r["cost"] and r["cost"] > 0]
        eng = _eng(name)
        if eng is not None and eng.type == "claude_code":
            costs.append(_band(cost) if len(cost) >= MIN_N else None)
    sec = tuple(max(s[i] for s in secs) for i in range(3)) if secs else DEFAULT["talk"]
    if costs and all(costs):
        limit, _ = _limit(store, _sum(costs), next((n for n in names if (_eng(n) is not None and _eng(n).type == "claude_code")), None))
    out = {"time": {"min": int(sec[0]), "max": int(sec[2]), "text": span(sec[0], sec[2])}, "limit": limit}
    out["text"] = out["time"]["text"] + ((" · " + limit["text"]) if limit else "")
    return out


def summary(store):
    """GET /estimate: 어림이 무엇을 바탕으로 하는지 (설정 화면, 점검용)."""
    rows = history(store, fresh=True)
    out = {"settings": settings(), "jobs": len(rows), "limit": {}}
    for kind in ("five", "week"):
        c = calib(store, kind)
        left, reset = remaining(store, kind)
        d = {"known": bool(c), "left": left}
        if c:
            d.update(per_unit=c["k"], pairs=c["n"], src=c["src"])
        if reset:
            d["reset"] = time.strftime("%Y-%m-%dT%H:%M", time.localtime(reset))
        d["notes"] = store.q("SELECT COUNT(*) c FROM limit_log WHERE kind=?", (kind,))[0]["c"]
        out["limit"][kind] = d
    # 지난 어림이 얼마나 맞았나: 어림을 적어 둔 끝난 일 가운데, 실제 시간이 어림한 범위(위쪽에 절반의 여유) 안에 든 비율
    hit = total = 0
    for r in store.q("SELECT j.est, SUM(CASE WHEN r.duration_ms>0 THEN r.duration_ms/1000.0 ELSE r.finished-r.started END) sec "
                     "FROM jobs j JOIN runs r ON r.job_id=j.id WHERE j.status='done' AND j.est IS NOT NULL AND IFNULL(j.kind,'')!='project' "
                     "AND r.kind='work' GROUP BY j.id ORDER BY j.id DESC LIMIT 100"):
        try:
            t = json.loads(r["est"])["time"]
        except (ValueError, TypeError, KeyError):
            continue
        total += 1
        hit += 1 if (r["sec"] or 0) <= t["max"] * 1.5 else 0
    out["checked"] = {"jobs": total, "within": hit}
    return out
