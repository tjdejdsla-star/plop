"""localpeer: plop 이 띄운 프로세스에서 온 연결만 가려내는지 (12-17 점검 높음 10).
이 시험 프로세스를 'plop 서버'로 보고, 자식·떨어진 프로세스·자신이 보낸 연결을 견준다."""
import os, socket, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import localpeer  # noqa: E402

ok = True


def check(name, cond):
    global ok
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    ok = ok and bool(cond)


srv = socket.socket()
srv.bind(("127.0.0.1", 0))
srv.listen(5)
port = srv.getsockname()[1]
HOLD = "import socket,time,sys; s=socket.create_connection(('127.0.0.1',%d)); time.sleep(20)" % port


def peer_of(start):
    start()
    conn, addr = srv.accept()
    return conn, addr


check("권한 바꾸기는 막을 주소", localpeer.sensitive("POST", "/permissions") and localpeer.sensitive("POST", "/ask/12"))
check("AI 실행기 바꾸기도 막을 주소", localpeer.sensitive("POST", "/engines/claude/run") and localpeer.sensitive("POST", "/engines/codex/via"))
check("계정 중계로는 터미널·키·업데이트 막음", localpeer.relay_denied("POST", "/term") and localpeer.relay_denied("GET", "/term/tabcdef12/ws")
      and localpeer.relay_denied("POST", "/update/apply") and not localpeer.relay_denied("POST", "/ask/3") and not localpeer.relay_denied("GET", "/update"))
check("나머지 바꾸기도 막음(보안 검토)", localpeer.sensitive("POST", "/firstrun") and localpeer.sensitive("POST", "/presets") and localpeer.sensitive("DELETE", "/memos/3"))
check("plop 지우기는 맡긴 일도 계정 중계도 못 한다", localpeer.sensitive("POST", "/remove") and localpeer.relay_denied("POST", "/remove"))
check("일 통로·새 부탁·AI 대리는 열어 둠", not any(localpeer.sensitive("POST", x) for x in ("/internal/asks", "/capture", "/v1/chat/completions", "/agent/send", "/plop/outside/plop_job")))
check("폴더 찾아 보기는 열고 고른 것 기억은 막음", not localpeer.sensitive("POST", "/workfolders") and localpeer.sensitive("POST", "/workfolders/remember"))
check("키 빌려 쓰기·읽기는 아님", not localpeer.sensitive("POST", "/keybox/use/x/y") and not localpeer.sensitive("GET", "/permissions"))

child = []
c1, a1 = peer_of(lambda: child.append(subprocess.Popen([sys.executable, "-c", HOLD])))
check("자식(맡긴 일)이 보낸 것은 잡음", localpeer.from_job(a1, port))
check("사용자 터미널 아래면 놓아 줌", not localpeer.from_job(a1, port, term_pids=[child[0].pid]))

me = socket.create_connection(("127.0.0.1", port))
c2, a2 = srv.accept()
check("plop 자신이 부른 것은 그대로", not localpeer.from_job(a2, port))

# 부모가 끝나 launchd 로 넘어간 프로세스(앱·웹처럼 plop 이 띄우지 않은 것으로 보임)
subprocess.run(["/bin/sh", "-c", "%s -c \"%s\" >/dev/null 2>&1 &" % (sys.executable, HOLD.replace('"', '\\"'))])
c3, a3 = srv.accept()
time.sleep(0.3)
check("plop 아래가 아닌 것은 그대로", not localpeer.from_job(a3, port))
check("바깥 주소는 보지 않음", not localpeer.from_job(("10.0.0.2", a1[1]), port))

for c in (c1, c2, c3, me):
    c.close()
child[0].kill()
print("통과" if ok else "실패")
sys.exit(0 if ok else 1)
