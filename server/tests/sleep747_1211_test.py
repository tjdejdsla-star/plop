"""Mac 잠듦 구분 시험(747, 12-11). python3 tests/sleep747_1211_test.py"""
import os
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import awake  # noqa: E402

OK, BAD = 0, []


def check(n, c, info=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, info)


class St:
    def __init__(self):
        self.kv = {}

    def get(self, k, d=None):
        return self.kv.get(k, d)

    def set(self, k, v):
        self.kv[k] = v


st = St()
awake._W.update(store=st, wall=0.0, mono=0.0, since=1000.0)
awake._watch_sleep(1000.0, 50.0)
awake._watch_sleep(1010.0, 60.0)
check("안 잠들면 기록 없음", awake.slept() == [])
awake._watch_sleep(1020.0 + 3600, 70.0)   # 한 시간 잠듦
s = awake.slept()
check("잠든 기록", len(s) == 1 and s[0]["min"] == 60 and abs(s[0]["from"] - 1020.0) < 1 and s[0]["to"] == 4620.0, s)
check("깬 때", awake._W["since"] == 4620.0)
for i in range(7):
    w = awake._W["wall"]
    m = awake._W["mono"]
    awake._watch_sleep(w + 10 + 600, m + 10)
check("최근 5개만", len(awake.slept()) == 5 and all(x["min"] == 10 for x in awake.slept()), awake.slept())
p = awake.power()
check("power 칸", {"sleep_min", "awake_since", "holding", "last_sleep"} <= set(p) and p["last_sleep"]["min"] == 10, p)
v = awake.sleep_min()
check("pmset 값은 수나 None", v is None or isinstance(v, int), v)
check("status 에 power", "power" in awake.status())
awake._W["store"] = None
check("store 없어도 됨", awake.slept() == [] and "last_sleep" not in awake.power())
src = open(os.path.join(HERE, "server.py"), encoding="utf-8").read()
check("health 에 power", 'out["power"] = awake.power()' in src)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
