"""pace (new1-1210): 지금 속도면 한도에 언제 닿는지.

Paseo 사용량 화면의 '지금 속도면 금요일 오후 8:36 에 한도에 닿음'을 plop 에. 한도 창(5시간·이번 주 등)마다
받은 % 를 시각과 함께 적어 두고(store kv, 48시간), 같은 창 안에서 지난 몇 시간 오른 속도로 100% 에 닿는 때를 셈한다.
다시 채워지는 때가 먼저 오면 닿지 않는 것으로 친다. state.usage.plans[].windows[] 에 hit(시각)·hitSay(한 줄)를,
plans[] 에 say(초보 화면용 한 줄, 가장 먼저 닿는 창)를 더한다. 덧붙이기만 해서 옛 앱은 그대로.
"""
import time
from datetime import datetime

KEY = "pace:%s:%s:%s"
KEEP = 48 * 3600
MIN_SPAN = 30 * 60          # 이보다 짧은 기록으로는 셈하지 않는다
LOOK = 6 * 3600             # 속도는 최근 6시간(창이 그보다 짧으면 창 안)으로
WEEK = ("월", "화", "수", "목", "금", "토", "일")


def _ts(v):
    if v is None:
        return None
    if isinstance(v, (int, float)):
        return float(v)
    try:
        return datetime.fromisoformat(str(v)).timestamp()
    except ValueError:
        return None


def _part(h):
    return "새벽" if h < 6 else "아침" if h < 11 else "낮" if h < 17 else "저녁" if h < 21 else "밤"


def say_when(hit, now):
    """닿는 때 → 쉬운 한 줄."""
    left = hit - now
    if left < 3600:
        return "이대로면 %d분 뒤에 다 써요" % max(1, int(left // 60))
    if left < 4 * 3600:
        return "이대로면 %d시간쯤 뒤에 다 써요" % round(left / 3600)
    a, b = datetime.fromtimestamp(now), datetime.fromtimestamp(hit)
    days = (b.date() - a.date()).days
    day = "오늘" if days == 0 else "내일" if days == 1 else "모레" if days == 2 else WEEK[b.weekday()] + "요일"
    return "이대로면 %s %s에 다 써요" % (day, _part(b.hour))


def eta(samples, now, pct, reset):
    """samples [[t, pct, reset]] (오래된 것부터). → 닿는 시각 또는 None."""
    if pct is None or pct >= 100:
        return None
    pts = [s for s in samples if now - s[0] <= LOOK and (reset is None or s[2] in (None, reset))]
    if not pts:
        return None
    t0, p0 = pts[0][0], pts[0][1]
    if now - t0 < MIN_SPAN or pct <= p0:
        return None
    rate = (pct - p0) / (now - t0)          # % / 초
    hit = now + (100.0 - pct) / rate
    if reset and hit >= reset:
        return None
    return hit


def _note(store, key, now, pct, reset):
    rows = [r for r in (store.get(key) or []) if now - r[0] <= KEEP]
    if rows and rows[-1][1] == pct and rows[-1][2] == reset and now - rows[-1][0] < 3600:
        return rows                          # 같은 값이면 한 시간에 한 번만 적는다
    if rows and rows[-1][2] != reset and reset is not None and rows[-1][2] is not None:
        rows = []                            # 창이 새로 시작함
    rows.append([now, pct, reset])
    store.set(key, rows)
    return rows


def decorate(store, plans, now=None):
    now = now or time.time()
    for d in plans or []:
        best = None
        for w in d.get("windows") or []:
            pct = w.get("pct")
            if pct is None:
                continue
            try:
                pct = float(pct)
            except (TypeError, ValueError):
                continue
            reset = _ts(w.get("reset"))
            key = KEY % (d.get("ai"), w.get("name"), w.get("group") or "")
            try:
                rows = _note(store, key, now, pct, reset)
            except Exception:
                continue
            hit = eta(rows[:-1] + [[now, pct, reset]], now, pct, reset) if len(rows) > 1 else None
            if hit:
                w["hit"] = datetime.fromtimestamp(hit).astimezone().isoformat(timespec="minutes")
                w["hitSay"] = say_when(hit, now)
                if best is None or hit < best[0]:
                    best = (hit, w["hitSay"])
        if best:
            d["say"] = best[1]
    return plans


def reach(plans):
    """가장 먼저 닿는 창 하나 → state.usage.reach {"ai","name","window","at","say"}. 없으면 None (웹·앱 초보 화면 한 줄)."""
    best = None
    for d in plans or []:
        for w in d.get("windows") or []:
            if w.get("hit") and (best is None or w["hit"] < best["at"]):
                best = {"ai": d.get("ai"), "name": d.get("name"), "window": w.get("name"), "at": w["hit"], "say": w.get("hitSay")}
    return best
