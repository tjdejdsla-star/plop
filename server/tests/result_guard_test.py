"""Local SQLite pressure and restart tests. No engine, deployment, or production files."""
import errno
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import threading
import unittest
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
_home = tempfile.TemporaryDirectory()
os.environ.update(PLOP_DATA=_home.name, PLOP_CONFIG=_home.name + "/config.json",
                  PLOP_DETACH="0", PLOP_RAM_GATE="0")
import store
import worker
import resultguard
import prefs

FULL = "database or disk is full"


class StopServer(BaseException):
    pass


class ResultGuardTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = folder.name + "/plop.db"
        self.st = store.Store(self.path)
        self.addCleanup(lambda: self.st.db.close())
        self.st.x("INSERT INTO jobs(id,status,title,started) VALUES(7,'running','시험',123.5)")
        self.guard = self.st.result_guard
        self.notify = Mock()
        self.st.notify_fns.append(self.notify)

    def boot(self):
        self.st.db.close()
        self.st = store.Store(self.path, owner=True)
        self.guard = self.st.result_guard

    def results(self):
        return [r["fresh"] for r in self.st.q("SELECT fresh FROM done WHERE job_id=7")]

    def checkpoint(self):
        files = list(self.guard.root.glob("*.json"))
        self.assertEqual(len(files), 1)
        self.assertEqual(files[0].stat().st_mode & 0o777, 0o600)
        return files[0]

    def finish(self):
        self.st.finish_job(7, "확인 완료", None, "가" * 40000)

    def test_sqlite_full_then_release(self):
        db = self.st.db
        pages = db.execute("PRAGMA page_count").fetchone()[0]
        db.execute("PRAGMA max_page_count=%d" % pages)
        def release(n):
            self.assertEqual(15, n)
            self.assertEqual({7}, self.guard.waiting)
            self.assertFalse(self.st.lock._is_owned())
            self.assertFalse(db.in_transaction)
            self.assertEqual(self.st.job(7)["status"], "running")
            self.assertEqual(self.results(), [])
            self.checkpoint()
            db.execute("PRAGMA max_page_count=10000")
        with patch.object(resultguard.time, "sleep", side_effect=release) as wait:
            self.finish()
            wait.assert_called_once_with(15)
        self.finish()
        self.assertFalse(self.guard.waiting)
        self.assertEqual(self.results(), [1])
        self.assertEqual(self.st.job(7)["result_text"], "가" * 40000)
        self.notify.assert_called_once()
        self.assertFalse(list(self.guard.root.glob("*.json")))

    def test_crash_between_status_and_inbox(self):
        with patch.object(self.st, "_insert_done", side_effect=sqlite3.OperationalError(FULL)), \
                patch.object(resultguard.time, "sleep", side_effect=StopServer), self.assertRaises(StopServer):
            self.finish()
        self.assertEqual(self.st.job(7)["status"], "running")
        self.assertEqual(self.results(), [])
        self.notify.assert_not_called()
        marker = self.checkpoint()
        data = marker.read_bytes()
        self.boot()
        self.assertEqual(self.st.job(7)["status"], "done")
        self.assertEqual(self.st.job(7)["result_text"], "가" * 40000)
        self.assertTrue(self.st.done_seen(7))
        marker.write_bytes(data)  # crash after successful COMMIT but before unlink
        self.boot()
        self.assertEqual(self.results(), [None])
        self.assertFalse(self.st.done_seen(7))
        self.assertFalse(marker.exists())

    def test_superseded_save(self):
        def new_attempt(n):
            self.st.update_job(7, started=200.0)
        with patch.object(self.st, "_insert_done", side_effect=sqlite3.OperationalError(FULL)), \
                patch.object(resultguard.time, "sleep", side_effect=new_attempt):
            self.finish()
        self.assertEqual(self.st.job(7)["status"], "running")
        self.assertEqual(self.results(), [])
        self.notify.assert_not_called()

    def test_cancelled_when_restarting(self):
        with patch.object(self.st, "_insert_done", side_effect=sqlite3.OperationalError(FULL)), \
                patch.object(resultguard.time, "sleep", side_effect=StopServer), self.assertRaises(StopServer):
            self.finish()
        self.st.update_job(7, status="canceled")
        self.boot()
        self.assertEqual(self.st.job(7)["status"], "canceled")
        self.assertEqual(self.results(), [])

    def test_interrupted_usage_not_published_or_repeated(self):
        run = dict(kind="work", started=125.0, u={"ok": True, "output_tokens": 19}, engine="stub", model="m")
        item = dict(id=7, status="running", started=123.5, output="검토 전 원문", kind="usage", run=run)
        with patch.object(resultguard.time, "sleep", side_effect=StopServer), self.assertRaises(StopServer):
            self.guard.save(self.st, item, Mock(side_effect=sqlite3.OperationalError(FULL)))
        marker = self.checkpoint()
        self.st.add_run(7, **run)
        self.boot()
        self.boot()
        self.assertEqual(self.st.job(7)["status"], "failed")
        self.assertFalse(self.st.job(7)["result_text"])
        self.assertEqual(self.results(), [])
        self.assertIn(item["output"], marker.with_suffix(".review").read_text())
        self.assertEqual([r["output_tokens"] for r in self.st.q("SELECT * FROM runs")], [19])

    def test_reserve_used_for_checkpoint(self):
        self.guard.prepare()
        self.assertTrue(self.guard.reserve.is_file())
        write = Mock(side_effect=[sqlite3.OperationalError(FULL), 1])
        record = self.guard._checkpoint
        def full(item):
            if self.guard.reserve.exists():
                raise OSError(errno.ENOSPC, "full")
            return record(item)
        item = dict(id=7, started=123.5, status="running", kind="failure")
        with patch.object(self.guard, "_checkpoint", side_effect=full), \
                patch.object(resultguard.time, "sleep", side_effect=lambda n: self.checkpoint()):
            self.assertEqual(self.guard.save(self.st, item, write), 1)
        self.assertTrue(self.guard.reserve.is_file())

    def test_damaged_record_stops_replay(self):
        f = self.guard._checkpoint(dict(id=7, started=123.5, kind="finish"))
        f.write_text("{")
        self.boot()
        self.assertEqual(self.st.job(7)["status"], "failed")
        self.assertTrue(f.with_suffix(".review").exists())

    def test_child_not_added_to_inbox(self):
        self.st.update_job(7, parent=3)
        self.finish()
        self.assertEqual(self.st.job(7)["status"], "done")
        self.assertEqual(self.results(), [])
        self.notify.assert_not_called()

    def test_bad_sql_no_retry(self):
        with patch.object(resultguard.time, "sleep") as wait, self.assertRaises(sqlite3.OperationalError):
            self.guard.save(self.st, {}, Mock(side_effect=sqlite3.OperationalError("invalid SQL")))
        wait.assert_not_called()

    def slot(self):
        w = object.__new__(worker.Worker)
        w.lock, w.store, w.wake = threading.RLock(), self.st, Mock()
        w.active, w.wait_reasons, w.amends, w.switches, w.resting, w.councils, w.pauses = {7: {"attempt": 123.5}}, {}, {}, {}, {}, set(), set()
        w._run = Mock(side_effect=sqlite3.OperationalError(FULL))
        return w

    def test_failed_status_not_applied_to_next_run(self):
        w = self.slot()
        update = self.st.update_job
        def fail_first(*args, **kw):
            if not self.guard.waiting:
                raise sqlite3.OperationalError(FULL)
            return update(*args, **kw)
        with patch.object(self.st, "update_job", side_effect=fail_first), patch.object(threading, "Timer"), \
                patch.object(resultguard.time, "sleep", side_effect=lambda n: update(7, started=300.0)):
            w._slot(7)
        w._run.assert_called_once_with(7)
        self.assertEqual(self.st.job(7)["status"], "running")
        self.notify.assert_not_called()

    def test_run_usage_resumes_without_calling_engine_twice(self):
        w = self.slot()
        engine = Mock(return_value={"text": "검사할 결과"})
        add = self.st.add_run
        def insert(*args, **kwargs):
            if not self.guard.waiting:
                raise sqlite3.OperationalError(FULL)
            return add(*args, **kwargs)
        def run(jid):
            w._save_job_run(jid, "work", 124.5, {"ok": True}, "stub", None, engine())
            self.finish()
        w._run = run
        with patch.object(self.st, "add_run", side_effect=insert), patch.object(threading, "Timer"), \
                patch.object(resultguard.time, "sleep", side_effect=lambda n: self.checkpoint()) as wait:
            w._slot(7)
            wait.assert_called_once_with(15)
        self.assertEqual(self.results(), [1])
        self.assertEqual(len(self.st.q("SELECT * FROM runs")), 1)
        engine.assert_called_once()

    def test_crash_while_saving_failure(self):
        w = self.slot()
        with patch.object(self.st, "update_job", side_effect=sqlite3.OperationalError(FULL)), \
                patch.object(threading, "Timer"), patch.object(resultguard.time, "sleep", side_effect=StopServer), \
                self.assertRaises(StopServer):
            w._slot(7)
        w._run.assert_called_once_with(7)
        self.checkpoint()
        self.boot()
        self.assertEqual(self.st.job(7)["status"], "failed")
        self.assertFalse(self.st.queued_ids())

    def test_build_gate(self):
        w = self.slot()
        w.active, w.passed_since, w._ram, w.ram_last, w.parallel = {}, {}, Mock(), 0, lambda: 2
        self.st.update_job(7, status="queued", need="code", body="아이폰 앱 화면 고치기")
        with patch.object(resultguard.shutil, "disk_usage") as du:
            for free in (14, 24):
                du.return_value.free = free * 10**9
                w._dispatch()
                self.assertIn("25GB", w.wait_reasons[7])
                self.assertFalse(w.active)
            self.boot()
            self.assertTrue(self.guard.build_hold(self.st))
            du.return_value.free = 25 * 10**9
            with patch.object(self.st, "set", side_effect=sqlite3.OperationalError(FULL)), self.assertRaises(sqlite3.OperationalError):
                self.guard.build_hold(self.st)
            self.assertTrue(self.guard.hold)
            self.assertFalse(self.guard.build_hold(self.st))

    def test_small_code_job_does_not_wait_for_build_space(self):
        w = self.slot()
        w.active, w.passed_since, w._ram, w.ram_last, w.parallel = {}, {}, Mock(), 0, lambda: 0
        self.st.update_job(7, status="queued", need="code", body="소개 페이지 글자 고치기")
        with patch.object(resultguard.shutil, "disk_usage") as du:
            for free, waits in ((14, False), (4, True), (7, True), (9, False)):
                du.return_value.free = free * 10**9
                w._dispatch()
                self.assertEqual("저장 공간" in (w.wait_reasons.get(7) or ""), waits, free)

    def test_verified_finish_runs_hooks_once(self):
        pre, post = Mock(return_value=None), Mock(return_value=None)
        self.st.hooks["finish_job"]["pre"].append(("test", pre))
        self.st.hooks["finish_job"]["post"].append(("test", post))
        insert = self.st._insert_done
        def retry(*args):
            if not self.guard.waiting:
                raise sqlite3.OperationalError("database is locked")
            insert(*args)
        with patch.object(self.st, "_insert_done", side_effect=retry), patch.object(resultguard.time, "sleep") as wait:
            self.finish()
        wait.assert_called_once_with(15)
        self.assertEqual(self.results(), [1])
        pre.assert_called_once()
        post.assert_called_once()
        self.notify.assert_called_once()

    def test_early_warning_does_not_expand_cleanup(self):
        with patch.object(prefs, "disk_free_gb", return_value=23), patch.object(prefs, "conf", return_value={}), \
                patch("worksite.clean_old") as clean:
            self.assertEqual(prefs.disk_problems()[0]["id"], "disk")
            clean.assert_not_called()


if __name__ == "__main__":
    unittest.main(verbosity=2)
