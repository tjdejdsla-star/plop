"""사용량 장 내 통계 한 줄 시험(737, 12-11). python3 tests/week737_1211_test.py"""
import json
import os
import sqlite3
import sys
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import usage  # noqa: E402


class S:
    def __init__(self):
        self.c = sqlite3.connect(":memory:")
        self.c.row_factory = sqlite3.Row
        self.c.executescript("CREATE TABLE jobs(id INTEGER PRIMARY KEY, created REAL, parent INTEGER, status TEXT, kind TEXT);"
                             "CREATE TABLE runs(id INTEGER PRIMARY KEY, job_id INTEGER, started REAL, finished REAL, duration_ms INTEGER DEFAULT 0);")

    def q(self, sql, args=()):
        return self.c.execute(sql, args).fetchall()


OK, BAD = 0, []


def check(n, c, info=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, info)


now = time.time()
wk0 = now - 7 * 86400
st = S()
r = usage.week_mine(st, wk0)
check("빈 주", r == {"jobs": 0, "secs": 0, "say": "이번 주 맡긴 일은 아직 없어요"}, r)

ins = st.c.execute
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 100, None, "done", "work"))
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 200, None, "running", None))
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 300, 1, "done", "work"))       # 하위 일
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 300, None, "canceled", "work"))  # 취소
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 300, None, "done", "quick"))    # 대화 답
ins("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 9 * 86400, None, "done", "work"))  # 지난주
ins("INSERT INTO runs(job_id,started,finished,duration_ms) VALUES (1,?,?,?)", (now - 100, now - 50, 3600 * 1000))
ins("INSERT INTO runs(job_id,started,finished,duration_ms) VALUES (2,?,?,?)", (now - 900, now - 0, 0))       # 15분, 걸린 때로
ins("INSERT INTO runs(job_id,started,finished,duration_ms) VALUES (2,?,?,?)", (now - 9 * 86400, now - 9 * 86400 + 99, 99000))
r = usage.week_mine(st, wk0)
check("일 수", r["jobs"] == 2, r)
check("일한 시간", 4490 <= r["secs"] <= 4510, r)
check("말", r["say"] == "이번 주 맡긴 일 2개 · AI 가 일한 시간 1시간 15분", r)

st2 = S()
st2.c.execute("INSERT INTO jobs(created,parent,status,kind) VALUES (?,?,?,?)", (now - 10, None, "done", "work"))
st2.c.execute("INSERT INTO runs(job_id,started,finished,duration_ms) VALUES (1,?,?,?)", (now - 10, now - 5, 20000))
r = usage.week_mine(st2, wk0)
check("1분 아래도 1분", r["say"] == "이번 주 맡긴 일 1개 · AI 가 일한 시간 1분", r)

src = open(os.path.join(HERE, "usage.py"), encoding="utf-8").read()
check("build 에 붙음", 'out["mine"] = week_mine(store, wk0)' in src)
en = json.load(open(os.path.join(HERE, "locales", "en.json"), encoding="utf-8"))["strings"]
check("en 틀", "이번 주 맡긴 일 {1}개 · AI 가 일한 시간 {2}시간 {3}분" in en)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
