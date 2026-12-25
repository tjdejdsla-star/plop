"""눌러 볼 plop 을 세우는 자리: 연습용 본체 여럿과, 그 앞에서 오가는 부탁을 적는 문.

한 번 채우는 데 4초쯤 걸린다. 그래서 한 번만 채워 그대로 떠 두고, 되돌릴 때는 뜬 것을 다시 깔아 켠다(0.3초).
본체는 켜질 때 하던 일을 다시 줄에 세우고 묻던 것을 거둔다(store/jobs.rs 의 recover). 그러면 처음과 달라지므로,
켜질 때는 하던 일이 없는 것처럼 보이는 자료를 주고, 켜진 뒤에 뜬 것 그대로의 줄로 덮는다.

앱은 늘 문의 번호 하나만 안다. 문 뒤의 본체를 새것으로 바꾸고 열린 줄을 끊으면 앱이 곧바로 다시 잇는다.
"""
import atexit
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import threading
import time
import urllib.request
from pathlib import Path

REAL = 8787  # 진짜 plop 의 문. 어떤 때에도 고르지 않는다


def free_port(start=8910, end=8999, taken=set()):
    for port in range(start, end):
        if port == REAL or port in taken:
            continue
        with socket.socket() as s:
            s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            try:
                s.bind(("127.0.0.1", port))
            except OSError:
                continue
        taken.add(port)
        return port
    raise SystemExit("비어 있는 문이 없어요.")


class Core:
    """연습용 본체 하나. 자료에 제 자리의 길이 적히므로 자리마다 따로 채운다."""

    def __init__(self, demo, home, args):
        self.demo, self.args = str(demo), args
        self.live, self.kept = home / "live", home / "kept"
        self.home = home
        self.process = None
        self.port = free_port()
        self.ready = threading.Event()

    def seed(self):
        """처음 채우고 그대로 뜬다. 같은 본체와 같은 인자로 떠 둔 것이 있으면 그것을 쓴다."""
        made = f"{self.demo} {os.stat(self.demo).st_mtime_ns} {' '.join(self.args)}"
        mark = self.home / "made"
        if mark.exists() and mark.read_text() == made and self.kept.exists():
            return self.renew()
        shutil.rmtree(self.home, ignore_errors=True)
        self.live.mkdir(parents=True)
        self._start([])
        time.sleep(6)  # 채운 뒤에 뒤따르는 일이 가라앉게. 놓친 예약을 묻는 카드는 몇 초 뒤에 온다
        self._copy_db(self.live / "data" / "plop.db", self.home / "kept.db")
        self._copy_db(self.home / "kept.db", self.home / "calm.db")
        with sqlite3.connect(self.home / "calm.db") as db:
            db.execute("UPDATE jobs SET status='done' WHERE status IN ('running','queued')")
            db.execute("UPDATE asks SET status='expired' WHERE status='pending'")
            db.execute("UPDATE talk SET done=1 WHERE done=0")
        subprocess.run(["cp", "-c", "-R", self.live, self.kept], check=True)
        mark.write_text(made)
        self.renew()

    def renew(self):
        """뜬 것 그대로로 되돌린다."""
        self.ready.clear()
        self.stop()
        # 늦게 끝나는 아이가 지우는 자리에 다시 쓰면 폴더가 남고, 그 위에 베끼면 한 겹 안으로 들어간다
        old = self.home / f"old-{time.time_ns()}"
        self.live.rename(old)
        shutil.rmtree(old, ignore_errors=True)
        subprocess.run(["cp", "-c", "-R", self.kept, self.live], check=True)
        for left in ("plop.db-wal", "plop.db-shm", "lock", "port"):
            (self.live / "data" / left).unlink(missing_ok=True)
        shutil.copyfile(self.home / "calm.db", self.live / "data" / "plop.db")
        self._start(["--keep"])
        self._again()
        self.ready.set()

    def renew_later(self):
        self.ready.clear()
        threading.Thread(target=self.renew, daemon=True).start()

    def stop(self):
        if self.process and self.process.poll() is None:
            # 가짜 AI 들도 함께 끝낸다
            os.killpg(self.process.pid, signal.SIGKILL)
            self.process.wait()

    def get(self, path):
        with urllib.request.urlopen(f"http://127.0.0.1:{self.port}{path}", timeout=10) as answer:
            return json.loads(answer.read())

    def _start(self, more):
        log = open(self.home / "log", "ab")
        self.process = subprocess.Popen(
            [self.demo, str(self.live), str(self.port), *self.args, *more], stdout=subprocess.PIPE, stderr=log, start_new_session=True
        )
        atexit.register(self.stop)
        said = self.process.stdout.readline().decode().strip()
        if not said.startswith("http://127.0.0.1:"):
            raise SystemExit(f"연습용 plop 이 켜지지 않았어요: {said} ({self.home / 'log'})")
        self.port = int(said.rsplit(":", 1)[1])

    def _again(self):
        """자료의 줄을 뜬 것으로 덮는다. 아직 아무도 붙지 않은 때라 화면은 처음부터 이것을 본다."""
        with sqlite3.connect(self.live / "data" / "plop.db", timeout=10) as db:
            db.execute("ATTACH ? AS kept", [str(self.home / "kept.db")])
            db.execute("BEGIN IMMEDIATE")
            for (name,) in db.execute("SELECT name FROM kept.sqlite_master WHERE type='table'").fetchall():
                db.execute(f'DELETE FROM main."{name}"')
                db.execute(f'INSERT INTO main."{name}" SELECT * FROM kept."{name}"')
            db.commit()

    @staticmethod
    def _copy_db(here, there):
        with sqlite3.connect(here) as a, sqlite3.connect(there) as b:
            a.backup(b)


class Call:
    """앱이 본체에 한 부탁 하나."""

    def __init__(self, method, path, body):
        self.method, self.path, self.body = method, path, body
        self.at = time.time()
        self.status = 0
        self.took = None

    @property
    def is_flow(self):
        return self.path.startswith("/events") or self.path.endswith("/ws")

    def told(self):
        return {"method": self.method, "path": self.path, "body": self.body, "status": self.status, "ms": self.took}


class Door:
    """앱과 본체 사이의 문. 지나가는 것을 적고, 뒤의 본체를 갈아 끼운다."""

    def __init__(self, cores):
        self.cores = cores
        self.now = cores[0]
        self.calls = []
        self.open = set()
        self.lock = threading.Lock()
        self.port = free_port()
        self.door = socket.create_server(("127.0.0.1", self.port), backlog=64)
        threading.Thread(target=self._listen, daemon=True).start()

    def swap(self):
        """처음 자료의 본체로 바꾼다. 쓰던 것은 뒤에서 되돌려 둔다."""
        used = self.now
        spare = next(c for c in self.cores if c is not used)
        # 컴퓨터가 바쁘면 되돌리는 데 오래 걸린다. 덜 된 것으로 바꾸면 앞에 누른 자취가 남는다
        if not spare.ready.wait(120):
            raise SystemExit("연습용 plop 을 처음으로 되돌리지 못했어요.")
        self.now = spare
        with self.lock:
            lines, self.open = self.open, set()
        for line in lines:
            shut(line)
        used.renew_later()

    def mark(self):
        return len(self.calls)

    def since(self, mark):
        return self.calls[mark:]

    def quiet(self):
        """답을 기다리는 부탁이 없다."""
        return all(c.took is not None or c.is_flow for c in self.calls[-40:])

    def _listen(self):
        while True:
            try:
                line, _ = self.door.accept()
            except OSError:
                return
            threading.Thread(target=self._carry, args=(line,), daemon=True).start()

    def _carry(self, line):
        with self.lock:
            self.open.add(line)
        far, call = None, None
        try:
            head, rest = read_head(line)
            if not head:
                return
            first, *lines = head.decode("latin-1").split("\r\n")
            method, path, _ = first.split(" ", 2)
            fields = {k.strip().lower(): v.strip() for k, v in (x.split(":", 1) for x in lines if ":" in x)}
            size = int(fields.get("content-length", 0))
            while len(rest) < size:
                more = line.recv(65536)
                if not more:
                    return
                rest += more
            is_socket = fields.get("upgrade", "").lower() == "websocket"
            call = Call(method, path, rest[:size])
            self.calls.append(call)
            far = socket.create_connection(("127.0.0.1", self.now.port), timeout=10)
            far.settimeout(None)
            with self.lock:
                self.open.add(far)
            kept = [x for x in lines if not x.lower().startswith("connection:")] + ([] if is_socket else ["Connection: close"])
            if is_socket:
                kept = lines
            far.sendall("\r\n".join([first, *kept, "", ""]).encode("latin-1") + rest)
            if is_socket:
                threading.Thread(target=pour, args=(line, far), daemon=True).start()
            is_first = True
            while True:
                some = far.recv(65536)
                if not some:
                    break
                if is_first:
                    is_first = False
                    call.status = int(some.split(b" ", 2)[1][:3] or 0)
                line.sendall(some)
        except (OSError, ValueError, IndexError):
            pass
        finally:
            if call:
                call.took = round((time.time() - call.at) * 1000)
            for end in (line, far):
                if end:
                    with self.lock:
                        self.open.discard(end)
                    shut(end)


def read_head(line):
    got = b""
    while b"\r\n\r\n" not in got:
        some = line.recv(65536)
        if not some:
            return b"", b""
        got += some
    head, rest = got.split(b"\r\n\r\n", 1)
    return head, rest


def pour(a, b):
    try:
        while True:
            some = a.recv(65536)
            if not some:
                break
            b.sendall(some)
    except OSError:
        pass
    shut(b)


def shut(line):
    try:
        line.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass
    line.close()


class Stand:
    """일꾼마다 문 하나와 본체 둘."""

    @staticmethod
    def _seed(core):
        """컴퓨터가 아주 바쁘면 채우다가 넘어진다. 처음부터 다시 채운다."""
        for turn in range(4):
            try:
                return core.seed()
            except BaseException as why:
                print(f"연습용 plop 을 채우다 넘어짐({type(why).__name__}). 다시 채움", flush=True)
                core.stop()
                time.sleep(5 * turn)

    def __init__(self, folder, demo, args, count):
        self.args = args
        name = "".join(c if c.isalnum() else "-" for c in " ".join(args)).strip("-")
        self.cores = [Core(demo, Path(folder) / name / str(i), args) for i in range(count * 2)]
        made = [threading.Thread(target=self._seed, args=(c,)) for c in self.cores]
        for one in made:
            one.start()
        for one in made:
            one.join()
        if not all(c.ready.is_set() for c in self.cores):
            self.close()
            raise SystemExit("연습용 plop 을 채우지 못했어요.")
        self.doors = [Door(self.cores[i * 2 : i * 2 + 2]) for i in range(count)]

    def close(self):
        for core in self.cores:
            core.stop()
        for door in getattr(self, "doors", []):
            shut(door.door)


if __name__ == "__main__":
    # 뜬 것이 처음과 정말 같은지 본다: python3 stand.py <본체> <폴더>
    import sys

    demo, folder = sys.argv[1:3]
    core = Core(demo, Path(folder) / "check", ["--speed", "0", "--clock", "2026-10-15 14:20"])
    shutil.rmtree(core.home, ignore_errors=True)
    paths = ["/state", "/inbox", "/threads", "/workbench", "/memos", "/schedule", "/memory", "/permissions"] + [f"/thread/{i}" for i in range(1, 33)]
    core.live.mkdir(parents=True)
    core._start([])
    time.sleep(1.5)

    def ask(path):
        try:
            return core.get(path)
        except OSError as why:
            return str(why)

    first = {p: ask(p) for p in paths}
    core.stop()
    core.seed()
    start = time.time()
    core.renew()
    print(f"되돌리기 {time.time() - start:.2f}초")
    again = {p: ask(p) for p in paths}

    def differ(a, b, at=""):
        if type(a) is not type(b):
            yield at, a, b
        elif isinstance(a, dict):
            for k in sorted(set(a) | set(b)):
                yield from differ(a.get(k), b.get(k), f"{at}/{k}")
        elif isinstance(a, list):
            if len(a) != len(b):
                yield f"{at}#", len(a), len(b)
            for i, (x, y) in enumerate(zip(a, b)):
                yield from differ(x, y, f"{at}[{i}]")
        elif a != b:
            yield at, a, b

    for path in first:
        found = list(differ(first[path], again[path]))
        print(path, len(found))
        for at, a, b in found[:12]:
            print("   ", at, str(a)[:70], "|", str(b)[:70])
    core.stop()
