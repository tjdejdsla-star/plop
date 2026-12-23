"""Isolated stall diagnostics. No server, real jobs, or model calls."""
import json
import sqlite3
import sys
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import stall_check as check

START = "plop 서버가 켜졌어요: http://127.0.0.1:8787\n"
FAIL = ('Exception in thread Thread-15:\nTraceback (most recent call last):\n'
        '  File "/tmp/plop/worker.py", line 3512, in _work_loop\n'
        'sqlite3.OperationalError: database or disk is full\n')


class StallCheck(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name)
        self.log = self.path / "server.log"
        self.log.write_text(START, encoding="utf-8")
        self.db = self.path / "plop.db"
        with closing(sqlite3.connect(self.db)) as c:
            c.execute("CREATE TABLE kv (k TEXT PRIMARY KEY, v TEXT)")
            c.execute("CREATE TABLE jobs (id INTEGER, status TEXT, kind TEXT, followup TEXT)")

    def test_shutdown_scope(self):
        self.log.write_text(START + FAIL, encoding="utf-8")
        self.assertTrue(check.inspect(self.path)["queue_disk_crash"])
        self.log.write_text(START + FAIL + START + FAIL.replace("_work_loop", "_slot"), encoding="utf-8")
        self.assertFalse(check.inspect(self.path)["queue_disk_crash"])

    def test_roles_and_result_files(self):
        with closing(sqlite3.connect(self.db)) as c:
            c.executemany("INSERT INTO jobs VALUES(?,?,?,?)", [
                (1, "running", "project", None), (2, "queued", "mission", None),
                (3, "running", None, None), (4, "running", None, None),
                (5, "running", None, None), (6, "running", None, None),
                (7, "done", None, None), (8, "running", "project", "continue")])
            c.commit()
        for jid in (3, 4, 5, 8):
            folder = self.path / "run" / "live" / str(jid)
            folder.mkdir(parents=True)
            (folder / "meta.json").write_text(json.dumps({"pid": jid}))
        (self.path / "run" / "live" / "4" / "rc").write_text("0")
        before = self.db.read_bytes()
        with patch.object(check.runlive, "alive", side_effect=lambda m: m["pid"] == 5):
            r = check.inspect(self.path)
        self.assertEqual([1], r["parents"])
        self.assertEqual([2], r["queued"])
        self.assertEqual([3, 8], r["missing_runner"])
        self.assertEqual([4], r["pending_result"])
        self.assertEqual([6], r["unverified"])
        self.assertEqual(before, self.db.read_bytes())

    def test_missing_history_is_unknown(self):
        self.log.write_text(FAIL, encoding="utf-8")
        self.assertIsNone(check.inspect(self.path)["queue_disk_crash"])
        self.db.rename(self.path / "offline.db")
        self.assertEqual(2, len(check.inspect(self.path)["unknown"]))
        self.assertFalse(self.db.exists())

    def test_restarted_with_unfinished_work(self):
        with closing(sqlite3.connect(self.db)) as db:
            db.execute("INSERT INTO kv VALUES ('paused', 'true')")
            db.execute("INSERT INTO jobs VALUES(46,'queued',NULL,NULL)")
            db.commit()
        folder = self.path / "run" / "live" / "46"
        folder.mkdir(parents=True)
        (folder / "meta.json").write_text('{"pid":7}')
        result = check.inspect(self.path)
        self.assertTrue(result["paused"])
        self.assertEqual([46], result["queued_unfinished"])
        (folder / "consumed").touch()
        self.assertFalse(check.inspect(self.path)["queued_unfinished"])

    def test_server_and_queue_are_independent(self):
        with patch.object(check.sys, "argv", ["check", "--live"]), \
             patch.object(check, "ROOT", self.path), \
             patch.object(check.http.client, "HTTPConnection") as connection, \
             patch.object(check.shutil, "disk_usage") as usage, patch("builtins.print"):
            (self.path / "data").mkdir()
            for f in (self.db, self.log):
                f.rename(self.path / "data" / f.name)
            usage.return_value.free = 60 * 10**9
            r = connection.return_value.getresponse.return_value
            r.status = 200
            for state, rc in ((True, 0), (False, 1), (None, 2)):
                r.read.return_value = json.dumps({"ok": True, "dispatcher_alive": state})
                self.assertEqual(check.main(), rc)
            for key in ("storage_waiting", "builds_on_hold"):
                r.read.return_value = json.dumps({"ok": True, "dispatcher_alive": True, key: 1})
                self.assertEqual(check.main(), 1)

    def test_local_recovery_summary(self):
        folder = self.path / "run" / "result-recovery"
        folder.mkdir(parents=True)
        (folder / "7_10_key.json").write_text("private result")
        (folder / "9_12_key.review").write_text("other private result")
        state = check.inspect(self.path)
        self.assertEqual(state["save_checkpoints"], [7])
        self.assertEqual(state["needs_review"], [9])
        self.assertNotIn("private result", json.dumps(state))

    def test_storage_alarm(self):
        with patch.object(check.sys, "argv", ["check", "--data", str(self.path)]), \
             patch.object(check.shutil, "disk_usage") as usage, patch("builtins.print"):
            usage.return_value.free = 3 * 10**9
            self.assertEqual(check.main(), 1)
            usage.return_value.free = 60 * 10**9
            self.assertEqual(check.main(), 0)


if __name__ == "__main__":
    unittest.main()
