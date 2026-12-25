"""Recover local result writes without replaying model calls or delivery hooks."""
from contextlib import suppress
import errno
import json
import os
from pathlib import Path
import shutil
import sqlite3
import threading
import time
import uuid


def temporary(exc):
    if isinstance(exc, sqlite3.OperationalError):
        code = getattr(exc, "sqlite_errorcode", None)
        if code is not None:
            return (code & 255) in (5, 6, 13)  # BUSY, LOCKED, FULL
        return str(exc).lower() in {"database or disk is full", "database is locked", "database table is locked"}
    return isinstance(exc, OSError) and exc.errno in (errno.ENOSPC, errno.EDQUOT)


class ResultGuard:
    """One file per interrupted save. The attempt is identified by jobs.started."""
    def __init__(self, data_dir, hold=False):
        self.root = Path(data_dir) / "run" / "result-recovery"
        self.reserve = self.root / "emergency.space"
        self.lock = threading.Lock()
        self.waiting = set()
        self.hold = hold
        self.low = False   # 앱을 짓지 않는 코드 일도 못 할 만큼 모자란가

    @property
    def waiting_count(self):
        with self.lock:
            return len(self.waiting)

    def prepare(self):
        # Allocate real blocks, not a sparse file. Only the server owner needs the reserve.
        with self.lock:
            with suppress(OSError):   # a missing reserve must not prevent startup
                if self.reserve.exists() or shutil.disk_usage(self.root.parents[1]).free < 1_000_000_000:
                    return
                self.root.mkdir(parents=True, exist_ok=True, mode=0o700)
                with open(self.reserve, 'xb') as f:
                    f.write(bytes(4 * 1024 * 1024))

    def build_hold(self, store):
        try:
            free = shutil.disk_usage(self.root.parents[1]).free
        except OSError:
            return self.hold
        self.low = free < (8 if self.low else 5) * 1_000_000_000
        hold = free < (25 if self.hold else 15) * 1_000_000_000 or bool(self.hold and self.waiting_count)
        if hold != self.hold:
            # Keep hysteresis across restarts. Only release after a successful DB write.
            store.set("storage_build_hold", hold)
            self.hold = hold
        return self.hold

    def _checkpoint(self, item):
        self.root.mkdir(parents=True, exist_ok=True, mode=0o700)
        dst = self.root / ("%d_%s_%s.json" % (item["id"], item["started"], uuid.uuid4().hex))
        tmp = dst.with_suffix(".tmp")
        try:
            with os.fdopen(os.open(tmp, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w", encoding="utf-8") as f:
                json.dump(item, f, ensure_ascii=False, default=str)
                f.flush()
                os.fsync(f.fileno())
            os.replace(tmp, dst)
        finally:
            self.discard(tmp)
        return dst

    def save(self, store, item, write):
        """Retry only the SQLite operation. Never wait with the store lock held."""
        try:
            return write()
        except (OSError, sqlite3.OperationalError) as exc:
            if not temporary(exc):
                raise
        jid = item["id"]
        with self.lock:
            self.waiting.add(jid)
        checkpoint = None
        try:
            store.changed()
            while True:
                if checkpoint is None:
                    try:
                        checkpoint = self._checkpoint(item)
                    except OSError as exc:
                        # A failed checkpoint must not lose the result still held by this thread.
                        if temporary(exc) and self.reserve.exists():
                            with suppress(OSError):
                                self.reserve.unlink()
                                continue
                time.sleep(15)
                try:
                    out = write()
                except (OSError, sqlite3.OperationalError) as exc:
                    if not temporary(exc):
                        raise
                    continue
                if checkpoint is not None:
                    self.discard(checkpoint)
                if not self.reserve.exists():
                    self.prepare()
                return out
        finally:
            with self.lock:
                self.waiting.discard(jid)
            store.changed()

    @staticmethod
    def discard(path):
        with suppress(OSError):   # an already committed attempt is ignored on restart
            path.unlink(missing_ok=True)

    @staticmethod
    def _read(file, jid, current):
        with suppress(UnicodeError, ValueError):
            item = json.loads(file.read_text(encoding="utf-8"))
            if (not isinstance(item, dict) or item.get("id") != jid or "started" not in item
                    or item["started"] != current["started"] or not isinstance(item.get("status"), str)):
                return None
            kind = item.get("kind")
            if kind == "finish":
                if ({"summary", "path", "plan", "result_text", "finished"} <= item.keys()
                        and isinstance(item["plan"], list) and isinstance(item["finished"], (float, int))
                        and all(item[k] is None or isinstance(item[k], str) for k in ("summary", "path", "result_text"))):
                    return item
            elif kind == "usage":
                run = item.get("run")
                if (isinstance(run, dict) and set(run) == {"kind", "started", "engine", "model", "u"}
                        and isinstance(run["u"], dict) and isinstance(run["started"], (float, int))):
                    return item
            elif kind == "failure":
                return item
        return None

    def restore(self, store):
        # Run before _recover can place a lost execution back in the dispatch queue.
        for file in sorted(self.root.glob("*.json")):
            parts = file.stem.split("_")
            if len(parts) != 3 or not parts[0].isdigit():
                file.replace(file.with_suffix(".review"))
                continue
            jid = int(parts[0])
            current = store.job(jid)
            if not current or str(current["started"]) != parts[1] or current["status"] in ("done", "canceled"):
                self.discard(file)
                continue
            item = self._read(file, jid, current)
            if item and item["status"] != current["status"]:
                if item["kind"] == "usage" and current["status"] == "failed":
                    file.replace(file.with_suffix(".review"))
                else:
                    self.discard(file)
                continue
            if item and item["kind"] == "finish":
                store._commit_finished(item)
            else:
                # Never publish, send, or rerun an output that has not passed review.
                if item and item["kind"] == "usage":
                    run = item["run"]
                    if not store.q("SELECT id FROM runs WHERE job_id=? AND kind=? AND started=?",
                                   (jid, run["kind"], run["started"])):
                        store.add_run(jid, **run)
                store.update_job(jid, expected_status="running", expected_started=current["started"],
                                 status="failed", finished=time.time(),
                                 error="저장 도중 서버가 다시 켜졌어요. 중복 실행을 막기 위해 멈췄어요. 처리 결과를 먼저 확인해 주세요.")
                if not item or item.get("output"):
                    file.replace(file.with_suffix(".review"))
                    continue
            self.discard(file)
