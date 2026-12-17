#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""모두 맡기기 시험 (2026-11-30): 켜면 카드가 하나도 뜨지 않고, 안전선(비밀 파일, 운영 서버 고치기, 지우기)은 묻지 않고 거절된다.  python3 tests/every_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub-every-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", HUB_PROBE="0")
env.pop("HUB_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(WORK + "/_AI작업실")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:   # perm-1210 오토의 검토 AI 를 끄면 옛 '모두 맡기기'와 같다
    f.write('{"perm_review": {"off": true}}')
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
n = 0


def check(name, cond):
    global n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def ask(tool, inp, **extra):
    d = {"tool_name": tool, "tool_input": inp}
    d.update(extra)
    return call("/internal/asks", d)[1]


def pending():
    return [a for a in call("/state")[1]["asks"]]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
for _w in range(150):   # perm-1210 켜질 때 먼저 찍는 줄이 생겨 한 줄 읽기로는 모자람: 응답할 때까지 기다림
    try:
        urllib.request.urlopen(BASE + "/health", timeout=1).read(); break
    except Exception:
        time.sleep(0.1)
try:
    print("1. 켜기 전에는 묻는다")
    check("설치는 카드", ask("Bash", {"command": "brew install ffmpeg"}).get("status") == "pending")
    for a in pending():
        call("/ask/%d" % a["id"], {"allow": False})
    check("모두 맡기기 켜기", call("/permissions", {"allow_every": True})[1].get("allow_every") is True)
    time.sleep(0.3)

    print("2. 켜면 카드가 뜨지 않는다")
    for tool, inp in [("Bash", {"command": "brew install ffmpeg"}), ("Bash", {"command": "git push origin main"}),
                      ("Edit", {"file_path": HUB + "/web/index.html", "old_string": "a", "new_string": "b"}),
                      ("mcp__chrome-devtools__click", {"uid": "3"}), ("Bash", {"command": "launchctl kickstart -k gui/501/x.y"})]:
        check("묻지 않고 허용: %s %s" % (tool, str(inp)[:40]), ask(tool, inp).get("status") == "allowed")
    r = ask("Bash", {"command": "sudo pmset -a sleep 0"})
    check("욜로에서도 Mac 설정·관리자 권한은 묻는다 (perm-1210)", r.get("status") == "pending")
    for a in pending():
        call("/ask/%d" % a["id"], {"allow": False})
    r = call("/internal/asks", {"kind": "설치", "title": "새 글꼴을 설치해도 될까요", "what": "Pretendard"})[1]
    check("AI 가 글로 묻는 것도 바로 허용", r.get("status") == "allowed" and call("/internal/asks/%d" % r["id"])[1].get("status") == "allowed")
    check("카드가 하나도 없다", pending() == [])

    print("3. 안전선은 묻지 않고 안전한 쪽으로")
    r = ask("Read", {"file_path": WORK + "/.env"})
    check("비밀 파일 읽기는 거절과 다른 길 안내", r.get("status") == "denied" and "비밀 파일" in r.get("message", ""))
    r = ask("Bash", {"command": "rm -rf " + WORK + "/_AI작업실/tmp"})
    check("지우기는 거절하고 정리대기로 옮기라고 한다", r.get("status") == "denied" and "_정리대기" in r.get("message", ""))
    r = ask("Bash", {"command": "pkill -f claude"})
    check("Claude 끄기는 거절", r.get("status") == "denied")
    r = call("/internal/asks", {"kind": "명령", "title": "임시 폴더를 지워도 될까요", "what": "drafts/tmp"})[1]
    a = call("/internal/asks/%d" % r["id"])[1]
    check("글로 묻는 지우기도 거절하고 옮기라고 한다", r.get("status") == "denied" and "_정리대기" in r.get("message", "") and a.get("status") == "denied")
    r = call("/internal/asks", {"kind": "Mac에서 직접", "title": "Mac 에서 로그인이 필요해요", "what": "다시 로그인"})[1]
    check("Mac 앞에서 해야 하는 것만 카드로 남는다", "status" not in r and [x["id"] for x in pending()] == [r["id"]])
    call("/ask/%d" % r["id"], {"allow": True})
    check("그 뒤로 남은 카드 없음", pending() == [])

    print("4. 끄면 원래대로")
    call("/permissions", {"allow_every": False})
    time.sleep(0.3)
    check("다시 설치는 카드", ask("Bash", {"command": "brew install ffmpeg"}).get("status") == "pending")
    print("\n모두 통과 (%d개)" % n)
finally:
    srv.terminate()
