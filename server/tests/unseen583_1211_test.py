"""다시 안 읽음 → /inbox new 시험(583 덧붙이, 12-11). python3 tests/unseen583_1211_test.py"""
import os
import sqlite3
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import notifseen  # noqa: E402


class S:
    def __init__(self):
        self.c = sqlite3.connect(":memory:")
        self.c.row_factory = sqlite3.Row
        self.c.executescript(
            "CREATE TABLE threads(id INTEGER PRIMARY KEY, seen_at REAL);"
            "CREATE TABLE thread_items(thread INTEGER, kind TEXT, ref INTEGER);"
            "CREATE TABLE done(id INTEGER PRIMARY KEY, job_id INTEGER, at REAL, fresh INTEGER);"
            "CREATE TABLE jobs(id INTEGER PRIMARY KEY, parent INTEGER);")
        self.kv, self.n = {}, 0

    def q(self, sql, a=()):
        return self.c.execute(sql, a).fetchall()

    def x(self, sql, a=()):
        self.c.execute(sql, a)

    def get(self, k, d=None):
        return self.kv.get(k, d)

    def set(self, k, v):
        self.kv[k] = v

    def changed(self):
        self.n += 1


OK, BAD = 0, []


def check(n, c, info=""):
    global OK
    if c:
        OK += 1
    else:
        BAD.append(n)
        print("실패:", n, info)


st = S()
st.x("INSERT INTO threads VALUES (5, 1000)")
st.x("INSERT INTO thread_items VALUES (5,'job',10),(5,'job',11)")
st.x("INSERT INTO jobs VALUES (10,NULL),(11,NULL),(12,11)")
st.x("INSERT INTO done(job_id,at,fresh) VALUES (10,500,NULL),(11,900,NULL)")

r = notifseen.unseen(st, "thread:5")
check("줄 열쇠", r["inbox"] is True and r["changed"] and "thread:5" in r["unread"], r)
check("seen_at 비움", st.q("SELECT seen_at FROM threads WHERE id=5")[0][0] is None)
check("마지막 끝난 일 fresh", st.q("SELECT fresh FROM done WHERE job_id=11")[0][0] == 1 and st.q("SELECT fresh FROM done WHERE job_id=10")[0][0] is None)

st.x("UPDATE threads SET seen_at=2000")
st.x("UPDATE done SET fresh=NULL")
r = notifseen.unseen(st, "done:12")   # 하위 일 → 부모 줄
check("하위 일 열쇠도 줄로", r["inbox"] is True and st.q("SELECT seen_at FROM threads WHERE id=5")[0][0] is None, r)

st.x("UPDATE threads SET seen_at=3000")
n0 = st.n
r = notifseen.unseen(st, "done:12")   # 이미 unread 에 있어도 줄은 다시
check("이미 안 읽음이어도 줄은 다시", r["inbox"] is True and r["changed"] is True and st.n == n0 + 1, r)

r = notifseen.unseen(st, "ask:3")
check("다른 열쇠는 줄 안 건드림", r["inbox"] is False and "ask:3" in r["unread"], r)
r = notifseen.unseen(st, "done:999")
check("모르는 일", r["inbox"] is False, r)
r = notifseen.unseen(st, "thread:77")
check("끝난 일 없는 줄", r["inbox"] is False, r)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
