"""Regression for an interrupted queue claim. Does not launch a model or a server."""
import errno
import os
import sqlite3
import sys
import tempfile
import threading
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
with tempfile.TemporaryDirectory() as tmp:
    os.environ["PLOP_DATA"] = tmp
    os.environ["PLOP_CONFIG"] = os.path.join(tmp, "config.json")
    import worker

    w = object.__new__(worker.Worker)
    w.store, w.lock, w.wake = Mock(), threading.Lock(), Mock()
    w.active = {7: {}, 8: {"live": True}}
    w.store.update_job.side_effect = [sqlite3.OperationalError("database or disk is full"), None]
    def tick():
        if w.store.update_job.call_count:
            assert w.active == {8: {"live": True}}
            w.active[7] = {}
        w._mark_running(7)
    w._work_tick = tick
    w.wake.wait.side_effect = StopIteration
    with patch.object(worker.time, "sleep") as backoff:
        try:
            w._work_loop()
        except StopIteration:
            pass
        backoff.assert_called_once_with(15)
    assert w.store.update_job.call_count == 2
    assert w.active == {7: {}, 8: {"live": True}}
    assert w._temporary_storage_error(OSError(errno.ENOSPC, "full"))
    assert w._temporary_storage_error(sqlite3.OperationalError("database is locked"))
    assert not w._temporary_storage_error(OSError(errno.EACCES, "denied"))
    assert not w._temporary_storage_error(sqlite3.OperationalError("no such table"))
    # A permanent error must not kill the dispatch thread (no new job would start until restart).
    # It is recorded, the loop backs off, then keeps going.
    class Stop(BaseException):
        pass
    for err in (sqlite3.OperationalError("bad syntax"), KeyError("x")):
        w._work_tick = Mock(side_effect=[err, Stop()])
        with patch.object(worker.time, "sleep") as backoff, patch.object(worker.oops, "note") as noted:
            try:
                w._work_loop()
            except Stop:
                pass
            noted.assert_called_once_with(err)
            backoff.assert_called_once_with(5)
        assert w._work_tick.call_count == 2

    # Result storage may fail again after the task has ended. Never repeat its side effects.
    w._run = Mock(side_effect=OSError(errno.ENOSPC, "full"))
    w.active, w.wait_reasons, w.amends, w.switches, w.pauses = {7:{}}, {}, {}, {}, set()
    w.store.job.return_value = {"status":"failed"}
    w.store.update_job = Mock(side_effect=[sqlite3.OperationalError("database or disk is full"), None])
    with patch.object(worker.time, "sleep") as backoff, patch.object(worker.threading, "Timer"):
        w._slot(7)
        backoff.assert_called_once_with(15)
    w._run.assert_called_once_with(7)
    assert not w.active and w.store.update_job.call_count == 2
    assert w.store.update_job.call_args.kwargs["expected_status"] == "running"

    import store
    st = object.__new__(store.Store)
    st.lock = threading.RLock()
    st.db = store.LockedDB(sqlite3.connect(":memory:"), st.lock)
    st.db.execute("CREATE TABLE jobs(id INTEGER PRIMARY KEY, status TEXT)")
    st.db.executemany("INSERT INTO jobs VALUES(?,?)", [(7,"running"),(8,"done"),(9,"canceled")])
    st.changed, st.notify_fns = Mock(), []
    for jid in (7,8,9):
        st.update_job(jid, expected_status="running", status="failed")
    assert st.db.execute("SELECT status FROM jobs ORDER BY id").fetchall() == [("failed",),("done",),("canceled",)]
    st.changed.assert_called_once()
print("Queue storage recovery and conditional status write passed")
