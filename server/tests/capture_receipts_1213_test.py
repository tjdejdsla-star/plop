"""Reopen the same isolated plop after a lost reply. No user data, accounts or real AI."""
import base64
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
from urllib import error, request

from _kit import free_port

ROOT = Path(__file__).absolute().parents[1]
TMP = Path(tempfile.mkdtemp(prefix="plop-receipts-"))
WORK = TMP / "work"
DATA = TMP / "data"
for folder in (WORK, DATA, TMP / "proj/plop-ios"):
    folder.mkdir(parents=True)
PORT = free_port()
fake = TMP / "claude"
fake.write_text('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, ROOT / "tests/fake_claude.py"))
fake.chmod(0o755)
env = dict(os.environ, PLOP_DATA=str(DATA), PLOP_WORK_DIR=str(WORK), PLOP_SERVER_PORT=str(PORT),
           PLOP_CLAUDE=str(fake), PLOP_RAM_GATE="0", PLOP_REPORT_GATE="0", PYTHONDONTWRITEBYTECODE="1",
           PLOP_AGY=str(TMP / "no-agy"), PLOP_CODEX=str(TMP / "no-codex"))
for key in ["PLOP_INSIDE", "PLOP_PARALLEL"]:
    env.pop(key, None)


def call(path, body=None):
    req = request.Request("http://127.0.0.1:%s/%s" % (PORT, path),
                          data=None if body is None else json.dumps(body).encode(),
                          headers={"Content-Type": "application/json"})
    try:
        result = request.urlopen(req, timeout=15)
    except error.HTTPError as e:
        result = e
    with result:
        return result.status, json.load(result)


def start():
    with open(TMP / "server.log", "ab") as log:
        proc = subprocess.Popen([sys.executable, "-B", str(ROOT / "server.py")], env=env, cwd=ROOT,
                                stdout=log, stderr=log)
    try:
        for _ in range(160):
            assert proc.poll() is None, TMP
            if (DATA / "port").exists() and (DATA / "port").read_text().strip() == str(PORT):
                try:
                    if call("health")[0] == 200:
                        return proc
                except OSError:
                    pass
            time.sleep(.1)
        raise AssertionError(TMP)
    except BaseException:
        stop(proc)
        raise


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
    proc.wait(timeout=15)


def test():
    png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"x" * 64).decode()
    body = dict(text="시험용 사진에서 밝은 곳은 어디인가요?", rid="web-receipt-001", files=[dict(type="image/png", data=png)])
    batch = dict(src="phone", items=[dict(text="첫 번째 임시 글", at=101, rid="ios-held-001"),
                                    dict(text="두 번째 임시 글", at=102, rid="ios-held-002")])
    proc = start()
    try:
        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            replies = list(pool.map(lambda _: call("capture", body), range(4)))
        assert replies[0][0] == 200 and all(r == replies[0] for r in replies), replies
        assert len(list(WORK.rglob("*.png"))) == 1
        print("concurrent requests: one photo and one receipt")
        first = call("capture/held", batch)
        assert first[0] == 200 and first[1].get("held") == 2, first
    finally:
        stop(proc)

    # 서버가 접수 중 멈췄거나 저장된 답을 읽을 수 없어도 재실행하지 않는다.
    uncertain = []
    with sqlite3.connect(DATA / "plop.db") as db:
        for i, reply in enumerate((None, "corrupt")):
            pending = dict(text="확인되지 않은 부탁", rid="ios-unknown-00%d" % i)
            uncertain.append(pending)
            digest = hashlib.sha256(json.dumps(pending, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
            db.execute("INSERT INTO capture_receipts VALUES(?,?,?)", (pending["rid"], digest, reply))
    proc = start()
    try:
        for pending in uncertain:
            status, out = call("capture", pending)
            assert status == 409 and "접수 도중" in str(out), (status, out)
        print("PASS pending and damaged receipt blocked after restart")
        retry = call("capture", dict(reversed(list(body.items()))))
        count = len(list(WORK.rglob("*.png")))
        again = call("capture/held", batch)
        conflict = call("capture", dict(body, text="다른 질문이에요."))
        with sqlite3.connect(DATA / "plop.db") as db:
            held = db.execute("SELECT COUNT(*) FROM held WHERE why='offline'").fetchone()[0]
        print("after restart: same reply=%s photos=%d held=%d changed-body=%d" %
              (retry == replies[0], count, held, conflict[0]))
        assert retry == replies[0] and count == 1 and held == 2 and conflict[0] == 409
        assert first[1]["accepted"] == again[1]["accepted"] == ["ios-held-001", "ios-held-002"]
        assert call("capture", dict(body, thread=22))[0] == 409
        assert call("capture", dict(body, files=[]))[0] == 409
        assert call("capture", dict(body, files=[dict(type="image/png", data=png + "A")]))[0] == 409
        more = dict(batch, items=batch["items"] + [dict(text="나중에 작성한 글", at=103, rid="ios-held-003")])
        assert call("capture/held", more)[1]["held"] == 3
        assert call("capture/held", dict(batch, items=batch["items"] * 2))[0] == 400
        assert call("capture/held", dict(batch, items=[batch["items"][0], {"text": "no id"}]))[0] == 400
        with sqlite3.connect(DATA / "plop.db") as db:
            assert db.execute("SELECT COUNT(*) FROM held WHERE why='offline'").fetchone()[0] == 3
            raw = str(db.execute("SELECT * FROM capture_receipts").fetchall())
            assert png not in raw and "첫 번째 임시 글" not in raw
        assert call("capture", {"text": "", "rid": "ios-corrected-002"})[0] == 400
        assert call("capture", {"text": "다시 쓴 물음?", "rid": "ios-corrected-002"})[0] == 200
        print("PASS same payload, ordered batch retry, overlapping batch, conflict and validation")
    finally:
        stop(proc)


if __name__ == "__main__":
    test()
