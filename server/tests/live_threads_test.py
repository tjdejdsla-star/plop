"""진행 중인 대화가 프로젝트 표시 개수나 늦게 끝난 조회에 좌우되지 않는지 검사한다."""
import os
from pathlib import Path
import sys
import tempfile
import time
from unittest.mock import patch

root = Path(tempfile.mkdtemp(prefix="plop-running-"))
(root / "config.json").write_text("{}")
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / "config.json"), PLOP_PROBE="0", PLOP_SITE_FETCH="0", PLOP_LINK="0")
sys.path.insert(0, os.getenv("PLOP_DIR") or str(Path(__file__).resolve().parents[1]))
import dispatch, flow, lineopt, workbench
from store import Store

s = Store(str(root / "test.db"), owner=True)
dispatch.ensure(s)
flow.ensure(s)
s.listeners.append(flow.bump)
for i in range(7):
    lineopt.pin(s, dispatch.new_thread(s, "고정", "사진"))

def attach(tid, status):
    job = s.add_job(None, "같은 제목", "자료", "work", [], status=status)
    dispatch.attach(s, "job", job, tid, at=time.time())
    return job

tids = []
for i, kind in enumerate(["running", "queued", "planning", "running", "running", "running"]):
    tid = dispatch.new_thread(s, "같은 제목", "사진" if i != 2 else None)
    tids.append(tid)
    attach(tid, kind)
a, b, c, d, e, f = tids
lineopt.archive(s, d)
s.x("UPDATE threads SET state='hidden' WHERE id=?", (e,))
job = attach(f, "running")
s.add_ask("perm", "확인", "x", "Claude", job_id=job)
attach(a, "planning")
s.changed()

def running():
    rows = flow.inbox(s, full=False)["running"]
    assert len({r["id"] for r in rows}) == len(rows)
    assert all(r["phase"] == "run" and "draft" not in r for r in rows)
    return {r["id"] for r in rows}

assert running() == {a, b, c}
assert f in [t["id"] for t in flow.inbox(s, full=False)["me"]]
assert running() == {r["id"] for r in workbench.snapshot(s)["items"] if r["phase"] == "run"}
print("OK pinned, hidden, archived, same name, unassigned, multiple jobs and waiting for a decision")
s.changed()
original = flow.phase
finished = False
def race(store, thread):
    global finished
    value = original(store, thread)
    if thread["id"] == a and not finished:
        finished = True
        store.x("UPDATE jobs SET status='done',finished=? WHERE id IN (SELECT ref FROM thread_items WHERE thread=? AND kind='job')", (time.time(),a))
        store.changed()
    return value

with patch("flow.phase", side_effect=race):
    assert running() == {b,c}
assert finished and running() == {b,c}
s.x("UPDATE jobs SET status='done',finished=?", (time.time(),))
s.changed()
assert running() == set()
assert "running" not in flow.inbox(s, full=True)
print("OK completion during read invalidates the old generation, finished jobs leave the list")
