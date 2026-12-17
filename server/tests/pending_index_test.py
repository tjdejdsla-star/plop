"""Check the state, thread and choice lookups on a database with a long decision history."""
from pathlib import Path
import sqlite3
import sys

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root))
import store


def test_pending_index():
    db = sqlite3.connect(':memory:')
    db.executescript(store.SCHEMA)
    # An older database has the same columns but no pending index.
    db.execute('DROP INDEX IF EXISTS asks_pending')
    db.executemany("INSERT INTO asks(job_id, kind, status) VALUES(?, 'choice', 'decided')",
                   ((i % 30,) for i in range(18000)))
    db.executemany("INSERT INTO asks(job_id,kind,status,blocking) VALUES(?,?,'pending',?)",
                   [(7, 'choice', 1), (2, 'ship', 0), (4, 'choice', 1),
                    (None, 'other', 0), (2, 'choice', 1)])
    queries = [
        "SELECT * FROM asks WHERE status='pending' ORDER BY id",
        "SELECT job_id FROM asks WHERE status='pending' AND blocking=1",
        "SELECT * FROM asks WHERE status='pending' AND job_id IN (2,7,4) ORDER BY id",
        "SELECT * FROM asks WHERE kind='choice' AND status='pending' AND job_id IN (2,7,4) ORDER BY id",
    ]
    before = [db.execute(q).fetchall() for q in queries]
    db.executescript(store.SCHEMA)
    db.executescript(store.SCHEMA)
    assert [db.execute(q).fetchall() for q in queries] == before
    for q in queries:
        plan = db.execute('EXPLAIN QUERY PLAN ' + q).fetchall()
        assert any('asks_pending' in row[-1] for row in plan), plan
    db.execute("UPDATE asks SET status='expired' WHERE id=18001")
    db.execute("UPDATE asks SET status='decided' WHERE id=18003")
    db.execute("INSERT INTO asks(job_id,kind) VALUES(7,'choice')")
    assert [r[0] for r in db.execute(queries[0])] == [18002, 18004, 18005, 18006]
    assert [r[0] for r in db.execute(queries[3])] == [18005, 18006]
    assert db.execute('PRAGMA integrity_check').fetchone() == ('ok',)
    db.close()


if __name__ == '__main__':
    test_pending_index()
    print("Pending index OK, upgrade twice, four matching plans, order and decision transitions")
