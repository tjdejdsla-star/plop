# -*- coding: utf-8 -*-
"""기억하는 DB 읽기(dbmemo.py): 언제나 새로 물은 것과 같은 답이어야 한다."""
import os
import _tools
check = _tools.Check(stop=False)
import random
import sqlite3
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _kit

tmp = _kit.temp_data()
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=os.path.join(tmp, "config.json"))
import dbmemo
from store import LockedDB, Store


SCHEMA = """
CREATE TABLE a(id INTEGER PRIMARY KEY AUTOINCREMENT, x INTEGER, t TEXT);
CREATE TABLE b(id INTEGER PRIMARY KEY AUTOINCREMENT, a INTEGER, n INTEGER);
CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE log(id INTEGER PRIMARY KEY AUTOINCREMENT, what TEXT);
CREATE VIEW v AS SELECT a.id, a.x, b.n FROM a LEFT JOIN b ON b.a=a.id;
CREATE TRIGGER tr AFTER INSERT ON a BEGIN INSERT INTO log(what) VALUES('a' || new.x); END;
"""


def conn(name):
    c = sqlite3.connect(os.path.join(tmp, name), check_same_thread=False, isolation_level=None, cached_statements=20)
    c.row_factory = sqlite3.Row
    c.execute("PRAGMA journal_mode=WAL")
    c.executescript(SCHEMA)
    return c


# 1. 아무 차례로 쓰고 읽어도 늘 새로 물은 것과 같다
one, two = conn("one.db"), conn("two.db")
db = LockedDB(one, threading.RLock())
READS = ["SELECT * FROM a ORDER BY id", "SELECT COUNT(*) FROM log", "SELECT * FROM v ORDER BY id, n", "SELECT x, COUNT(*) c FROM a GROUP BY x ORDER BY x",
         "SELECT * FROM a WHERE x=? ORDER BY id", "SELECT * FROM b WHERE a IN (SELECT id FROM a WHERE x>?) ORDER BY id", "SELECT v FROM kv WHERE k=?",
         "WITH big AS (SELECT * FROM a WHERE x>?) SELECT COUNT(*) FROM big"]
WRITES = [("INSERT INTO a(x,t) VALUES(?,?)", lambda r: (r.randrange(9), "글%d" % r.randrange(99))),
          ("INSERT INTO b(a,n) VALUES(?,?)", lambda r: (r.randrange(1, 40), r.randrange(9))),
          ("UPDATE a SET x=? WHERE id=?", lambda r: (r.randrange(9), r.randrange(1, 40))),
          ("DELETE FROM b WHERE id=?", lambda r: (r.randrange(1, 60),)),
          ("INSERT INTO kv(k,v) VALUES(?,?) ON CONFLICT(k) DO UPDATE SET v=excluded.v", lambda r: (str(r.randrange(5)), str(r.randrange(9)))),
          ("UPDATE b SET n=n+1 WHERE a IN (SELECT id FROM a WHERE x=?)", lambda r: (r.randrange(9),)),
          ("REPLACE INTO kv(k,v) VALUES(?,?)", lambda r: (str(r.randrange(5)), str(r.randrange(9))))]
rnd = random.Random(1223)
bad = 0
for step in range(6000):
    roll = rnd.random()
    if roll < 0.12:
        sql, make = rnd.choice(WRITES)
        args = make(rnd)
        r1, r2 = db.execute(sql, args), two.execute(sql, args)
        bad += (r1.rowcount, r1.lastrowid) != (r2.rowcount, r2.lastrowid)
    elif roll < 0.15:       # 되돌리기
        for d in (db, two):
            d.execute("SAVEPOINT s")
            d.execute("INSERT INTO a(x,t) VALUES(7,'되돌릴 것')")
            d.execute("SELECT * FROM a ORDER BY id").fetchall()
            d.execute("ROLLBACK TO s")
            d.execute("RELEASE s")
    elif roll < 0.16:       # 실패하는 쓰기
        for d in (db, two):
            try:
                d.execute("INSERT INTO a(id,x) VALUES(1,1)")
                d.execute("INSERT INTO a(id,x) VALUES(1,1)")
            except sqlite3.IntegrityError:
                pass
    else:
        sql = rnd.choice(READS)
        args = ((str(rnd.randrange(5)),) if "kv" in sql else (rnd.randrange(9),)) if "?" in sql else ()
        bad += [tuple(r) for r in db.execute(sql, args)] != [tuple(r) for r in two.execute(sql, args)]
check("6,000번 섞어 써도 새로 물은 답과 같음", bad == 0, bad)
check("되풀이된 물음은 기억한 답을 씀", db.memo.hits > 1500, (db.memo.hits, db.memo.asks))

# 2. 다른 프로그램이 쓴 것도 바로 보인다
other = sqlite3.connect(os.path.join(tmp, "one.db"), isolation_level=None)
before = db.execute("SELECT COUNT(*) FROM a").fetchone()[0]
db.execute("SELECT COUNT(*) FROM a").fetchone()
other.execute("INSERT INTO a(x) VALUES(3)")
time.sleep(0.004)
check("다른 연결이 쓴 줄이 바로 보임", db.execute("SELECT COUNT(*) FROM a").fetchone()[0] == before + 1)

# 3. 표 모양이 바뀌어도
db.execute("ALTER TABLE a ADD COLUMN more TEXT")
check("칸을 더하면 새 칸이 보임", "more" in db.execute("SELECT * FROM a LIMIT 1").fetchone().keys())
db.execute("CREATE TRIGGER tr2 AFTER UPDATE ON a BEGIN INSERT INTO log(what) VALUES('고침'); END")
n = db.execute("SELECT COUNT(*) FROM log").fetchone()[0]
db.execute("UPDATE a SET x=? WHERE id=?", (1, 2))
check("나중에 붙은 트리거가 쓴 표도 다시 읽음", db.execute("SELECT COUNT(*) FROM log").fetchone()[0] == n + 1)
db.execute("CREATE TABLE IF NOT EXISTS a(id INTEGER)")   # 있는 표라 모양은 그대로
db.execute("SELECT COUNT(*) FROM a").fetchone()
h = db.memo.hits
db.execute("SELECT COUNT(*) FROM a").fetchone()
check("표를 다시 만들라고 한 뒤에도 다시 기억함", db.memo.hits == h + 1)
for i in range(3):   # 모양이 바뀔 때마다 이미 준비해 둔 문장도 어느 표를 읽는지 다시 알아낸다
    db.execute("ALTER TABLE a ADD COLUMN extra%d TEXT" % i)
    db.execute("SELECT COUNT(*) FROM a").fetchone()
h = db.memo.hits
db.execute("SELECT COUNT(*) FROM a").fetchone()
check("모양이 여러 번 바뀐 뒤에도 다시 기억함", db.memo.hits == h + 1)
db.executescript("CREATE TABLE IF NOT EXISTS a(id INTEGER); CREATE INDEX IF NOT EXISTS a_x ON a(x);")
db.execute("SELECT COUNT(*) FROM a").fetchone()
h, known = db.memo.hits, len(db.memo.known)
db.executescript("CREATE TABLE IF NOT EXISTS a(id INTEGER); CREATE INDEX IF NOT EXISTS a_x ON a(x);")
db.execute("SELECT COUNT(*) FROM a").fetchone()
check("바뀐 것이 없는 스크립트는 기억을 지우지 않음", db.memo.hits == h + 1 and len(db.memo.known) == known)
db.executemany("INSERT INTO b(a,n) VALUES(?,?)", [(1, 1), (2, 2)])
m = db.execute("SELECT COUNT(*) FROM b").fetchone()[0]
db.executescript("DELETE FROM b;")
check("executemany·executescript 뒤에도 새 답", (m >= 2, db.execute("SELECT COUNT(*) FROM b").fetchone()[0]) == (True, 0))

# 4. 때마다 달라지는 물음은 기억하지 않는다
check("지금 시각·무작위는 늘 새로", len({db.execute("SELECT random()").fetchone()[0] for _ in range(5)}) == 5
      and not db.memo.known["SELECT random()"][0])
got = db.execute("SELECT id FROM a ORDER BY id").fetchall()
got.clear()
check("받은 목록을 지워도 기억은 그대로", len(db.execute("SELECT id FROM a ORDER BY id").fetchall()) > 5)

# 5. 저장소의 kv
s = Store(os.path.join(tmp, "plop.db"))
s.set("a", {"n": 1})
v = s.get("a")
v["n"] = 9
check("꺼낸 값을 고쳐도 저장된 값은 그대로", s.get("a") == {"n": 1}, s.get("a"))
s.set("b", None)
check("없는 이름과 빈 값", (s.get("none", 3), s.get("b", 3)) == (3, None), (s.get("none", 3), s.get("b", 3)))
s.x("DELETE FROM kv WHERE k='a'")
check("다른 문장으로 지운 kv 도 바로", s.get("a", "없음") == "없음")
x = sqlite3.connect(os.path.join(tmp, "plop.db"), isolation_level=None)
x.execute("UPDATE kv SET v='5' WHERE k='b'")
time.sleep(0.004)
check("다른 프로그램이 바꾼 kv 도 바로", s.get("b") == 5, s.get("b"))
at = s.db.stamp()
s.get("b"), s.q("SELECT * FROM jobs")
check("읽기만 하면 바뀐 표시가 그대로", s.db.stamp() == at)
s.set("b", 6)
check("쓰면 바뀐 표시가 달라짐", s.db.stamp() != at)

s.db.execute("CREATE VIEW kvs AS SELECT k FROM kv")
s.set("새", 1)
n = s.q("SELECT COUNT(*) n FROM kvs")[0]["n"]
s.q("SELECT COUNT(*) n FROM kvs")
x.executescript("DROP VIEW kvs; CREATE VIEW kvs AS SELECT id AS k FROM entries;")
time.sleep(0.004)
s.q("SELECT COUNT(*) n FROM kvs")
s.x("INSERT INTO entries(text) VALUES('가')")
check("다른 프로그램이 뷰를 바꿔도 새 표를 따라감", n > 0 and s.q("SELECT COUNT(*) n FROM kvs")[0]["n"] == 1, s.q("SELECT COUNT(*) n FROM kvs")[0]["n"])

# 6. 여러 스레드가 함께
errs = []


def busy(i):
    try:
        for k in range(200):
            s.set("t%d" % i, k)
            if s.get("t%d" % i) != k:
                errs.append((i, k))
            s.q("SELECT COUNT(*) FROM kv")
    except Exception as e:
        errs.append(repr(e))


ts = [threading.Thread(target=busy, args=(i,)) for i in range(6)]
[t.start() for t in ts]
[t.join() for t in ts]
check("여섯 스레드가 함께 써도 제 값", not errs, errs[:3])

# 7. 끄기
os.environ["PLOP_DBMEMO"] = "0"
off = LockedDB(conn("off.db"), threading.RLock())
off.execute("INSERT INTO a(x) VALUES(1)")
check("PLOP_DBMEMO=0 이면 기억하지 않음", off.execute("SELECT COUNT(*) FROM a").fetchone()[0] == 1 and off.memo.hits == 0 and off.stamp() is None)
print("\n%s" % ("모두 통과" if not check.bad else "실패 %d개: %s" % (len(check.bad), check.bad)))
sys.exit(1 if check.bad else 0)
