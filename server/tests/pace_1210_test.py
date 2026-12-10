"""new1-1210 시험: 한도에 닿는 때(pace.py). 서버 없이 가짜 store 로."""
import os
import sys
import time
from datetime import datetime

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import pace

ok = bad = 0


def check(name, cond):
    global ok, bad
    if cond:
        ok += 1
        print("  통과", name)
    else:
        bad += 1
        print("  실패", name)


class S:
    def __init__(self):
        self.kv = {}

    def get(self, k, default=None):
        return self.kv.get(k, default)

    def set(self, k, v):
        self.kv[k] = v


now = datetime(2026, 12, 10, 21, 0).timestamp()   # 목요일 밤
check("한 시간 안", pace.say_when(now + 1800, now) == "이대로면 30분 뒤에 다 써요")
check("몇 시간 뒤", pace.say_when(now + 3 * 3600, now) == "이대로면 3시간쯤 뒤에 다 써요")
check("내일 낮", pace.say_when(datetime(2026, 12, 11, 14, 0).timestamp(), now) == "이대로면 내일 낮에 다 써요")
check("요일 저녁", pace.say_when(datetime(2026, 12, 14, 19, 0).timestamp(), now) == "이대로면 월요일 저녁에 다 써요")

reset = now + 5 * 86400
check("기록이 짧으면 셈 안 함", pace.eta([[now - 600, 40, reset]], now, 41, reset) is None)
check("오르지 않으면 없음", pace.eta([[now - 7200, 40, reset]], now, 40, reset) is None)
hit = pace.eta([[now - 3600, 40, reset]], now, 50, reset)          # 한 시간에 10% → 5시간 뒤
check("속도로 셈", hit is not None and abs(hit - (now + 5 * 3600)) < 1)
check("다시 채워지는 때가 먼저면 없음", pace.eta([[now - 3600, 40, now + 3600]], now, 50, now + 3600) is None)
check("다른 창의 기록은 안 씀", pace.eta([[now - 3600, 10, reset - 999]], now, 50, reset) is None)

st = S()
plans = [{"ai": "claude", "windows": [{"name": "이번 주", "pct": 40, "reset": datetime.fromtimestamp(reset).astimezone().isoformat(timespec="minutes")}]}]
pace.decorate(st, plans, now=now - 3600)
check("처음엔 한 줄 없음", "say" not in plans[0] and "hit" not in plans[0]["windows"][0])
plans = [{"ai": "claude", "windows": [{"name": "이번 주", "pct": 60, "reset": datetime.fromtimestamp(reset).astimezone().isoformat(timespec="minutes")}]}]
pace.decorate(st, plans, now=now)
w = plans[0]["windows"][0]
check("두 번째엔 닿는 때", bool(w.get("hit")) and w.get("hitSay") == "이대로면 2시간쯤 뒤에 다 써요")
check("초보 한 줄", plans[0].get("say") == w.get("hitSay"))
check("같은 값이면 덜 적음", len(pace._note(st, pace.KEY % ("claude", "이번 주", ""), now + 60, 60.0, pace._ts(w["reset"]))) == 2)
r = pace.reach([{"ai": "claude", "name": "Claude", "windows": [dict(w)]}, {"ai": "g", "windows": [{"name": "5시간", "hit": "2099-01-01T00:00+09:00", "hitSay": "늦음"}]}])
check("가장 먼저 닿는 창 하나", r and r["ai"] == "claude" and r["say"] == w["hitSay"] and r["window"] == "이번 주")
check("없으면 None", pace.reach([{"ai": "x", "windows": [{"name": "a", "pct": 3}]}]) is None)
plans = [{"ai": "gemini", "windows": [{"name": "하루", "pct": None}]}, {"ai": "x"}]
check("값 없는 창은 그대로", pace.decorate(st, plans, now=now) == plans and "say" not in plans[0])

print("통과 %d, 실패 %d" % (ok, bad))
sys.exit(1 if bad else 0)
