# -*- coding: utf-8 -*-
"""다른 프로그램을 띄우지 않고 Mac 의 사정 읽기 (fast5-1223).

macOS: 프로그램 계보·열린 연결·램이 lsof·ps·vm_stat 과 같은지, 누가 보냈는지와 듣는 포트를 그것으로 가리는지.
어디서나: 화면 상태가 느린 ps·git 을 기다리지 않는지. 실행: python3 tests/macproc_1223_test.py
"""
import os, socket, subprocess, sys, tempfile, threading, time
import _tools
check = _tools.Check(stop=False)
TMP = tempfile.mkdtemp(prefix="plop-macproc-")
os.environ.update(PLOP_ROOT=os.path.join(TMP, "work"), PLOP_DATA=os.path.join(TMP, "data"), PLOP_AUTH_OFF="1")
os.makedirs(os.environ["PLOP_ROOT"])
os.makedirs(os.environ["PLOP_DATA"])
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import localpeer, macproc, ports, ramgate, sessions, term


def said(proc):
    return proc.stdout.readline().decode().strip()


def run(code, *a):
    return subprocess.Popen([sys.executable, "-u", "-c", code] + [str(x) for x in a], stdout=subprocess.PIPE, stdin=subprocess.DEVNULL)


HOLD = "import socket,sys,time;s=socket.create_connection(('127.0.0.1',int(sys.argv[1])));print(s.getsockname()[1]);time.sleep(60)"
KID = "import subprocess,sys;p=subprocess.Popen([sys.executable,'-u','-c',sys.argv[1],sys.argv[2]]);print(p.pid);p.wait()"
SERVE = "import socket,time;s=socket.socket();s.bind(('127.0.0.1',0));s.listen(1);print(s.getsockname()[1]);time.sleep(60)"

if not macproc.ok():
    print("1. macOS 가 아니면 모른다고 하고 예전 길로")
    check("계보", macproc.below(os.getpid()) is None and macproc.parent(os.getpid()) is None and macproc.everyone() is None)
    check("램", macproc.memory() is None and (ramgate.read() or {}).get("total_gb"))
    check("남은 비율은 모름", sessions.mem_free() is None)
else:
    me = os.getpid()
    srv = socket.socket()
    srv.bind(("127.0.0.1", 0))
    srv.listen(8)
    port = srv.getsockname()[1]
    top = run(KID, HOLD, port)             # 나 → top → kid. 연결은 kid 가 쥔다
    kid, his = int(said(top)), int(said(top))
    listener = run(SERVE)
    lport = int(said(listener))
    try:
        print("1. 계보")
        check("자식만", {top.pid, listener.pid} <= set(macproc.children(me)) and kid not in macproc.children(me))
        check("아래 모두", {top.pid, kid, listener.pid} <= set(macproc.below(me)))
        check("빼 달라는 것과 그 아래는 뺀다", not {top.pid, kid} & set(macproc.below(me, skip=[top.pid])))
        check("윗 프로세스", macproc.parent(kid) == top.pid and macproc.parent(top.pid) == me and macproc.parent(me) == os.getppid())
        check("끝난 것은 모름", macproc.parent(2 ** 22) is None)
        check("이름", "ython" in macproc.name(kid), macproc.name(kid))
        print("2. 열린 연결")
        check("쥔 연결", (his, port, macproc.ESTABLISHED) in macproc.tcp(kid), macproc.tcp(kid))
        check("듣는 포트", (lport, 0, macproc.LISTEN) in macproc.tcp(listener.pid), macproc.tcp(listener.pid))
        check("연결의 주인", macproc.holder(his, port, macproc.below(me)) == kid and macproc.holder(his, port + 1, macproc.below(me)) is None)
        print("3. 누가 보냈나")
        t = time.perf_counter()
        check("plop 이 띄운 것이면 맡긴 일", localpeer.from_job(("127.0.0.1", his), port))
        took = time.perf_counter() - t
        check("사용자 터미널 아래면 아님", not localpeer.from_job(("127.0.0.1", his), port, [top.pid]))
        mine = socket.create_connection(("127.0.0.1", port))
        check("plop 자신이 부른 것도 아님", not localpeer.from_job(mine.getsockname(), port))
        check("바깥 주소는 보지 않음", not localpeer.from_job(("192.0.2.1", his), port))
        check("누구인지", localpeer.peer_pid(his, port) == kid and localpeer.parent(kid) == top.pid)
        check("20ms 안", took < 0.02, round(took * 1000, 1))
        print("4. 듣는 포트")
        t = time.perf_counter()
        rows = ports.near()
        took = time.perf_counter() - t
        r = next((r for r in rows if r["port"] == lport), None)
        check("plop 이 띄운 것의 포트", r and r["pid"] == listener.pid and r["url"].endswith(":%d" % lport), rows)
        check("내 포트는 넣지 않음", port not in [r["port"] for r in rows], rows)
        check("30ms 안", took < 0.03, round(took * 1000, 1))
        a, b = {(r["port"], r["pid"]) for r in rows}, {(r["port"], r["pid"]) for r in ports.ports() if r["mine"]}
        check("lsof 로 본 것과 같음", a == b, (a, b))
        print("5. 램")
        got = macproc.memory()
        ok, macproc._lib = macproc._lib, ()
        old = ramgate.read()
        macproc._lib = ok
        check("vm_stat 과 같음", abs(got["avail_gb"] - old["avail_gb"]) < 1 and got["total_gb"] == old["total_gb"] and abs(got["swap_gb"] - old["swap_gb"]) < 1
              and got["level"] == old["level"], (got, old))
        q = subprocess.run(["/usr/bin/memory_pressure", "-Q"], capture_output=True, text=True).stdout
        check("남은 비율", "%d%%" % sessions.mem_free() in q or abs(sessions.mem_free() - int(q.rsplit(":", 1)[1].strip(" %\n"))) <= 2, (sessions.mem_free(), q[-40:]))
    finally:
        for p in (top, listener):
            p.kill()
        try:
            os.kill(kid, 9)
        except OSError:
            pass

print("6. 화면 상태는 느린 ps 를 기다리지 않는다")
slow = os.path.join(TMP, "bin")
os.makedirs(slow)
with open(os.path.join(slow, "ps"), "w") as f:
    f.write("#!/bin/sh\nsleep 0.6\necho \"%d 1 3.5 2048 python\"\n" % os.getpid())
os.chmod(os.path.join(slow, "ps"), 0o755)
os.environ["PATH"] = slow + os.pathsep + os.environ["PATH"]
term._ps.update(at=0.0, rows={}, comm={})   # 앞에서 본 것은 잊고
t = time.perf_counter()
first = [term.ps_rows(wait=False) for _ in range(5)]
took = time.perf_counter() - t
check("바로 돌아오고 아직 모름", took < 0.2 and first[-1] == {}, (took, first[-1]))
check("한 번만 띄운다", len([x for x in threading.enumerate() if x.name == "ps"]) == 1)
until = time.time() + 10
while not term.ps_rows(wait=False) and time.time() < until:
    time.sleep(0.1)
check("뒤에서 잰 값", term.res(os.getpid(), term.ps_rows(wait=False)) == {"cpu": 3.5, "mem_mb": 2.0}, term.ps_rows(wait=False))
term._ps["at"] = 0
check("기다리라면 기다린다", list(term.ps_rows()) == [os.getpid()])

print("모두 통과" if not check.bad else "실패: " + ", ".join(check.bad))
sys.exit(1 if check.bad else 0)
