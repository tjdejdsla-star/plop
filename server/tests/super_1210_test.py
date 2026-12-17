#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""슈퍼권한 모드 시험 (플롭-540, 2026-12-10): 기본은 꺼짐, 켜면 막혔을 파일 고치기·실행이 통과하고 쓴 곳이 일마다 남고,
지우기·비밀 파일·Claude 끄기·시스템은 그대로 막힌다.  python3 tests/super_1210_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub-super-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", HUB_PROBE="0")
for k in ("HUB_PARALLEL", "PLOP_INSIDE", "HUB_SUPER"):
    env.pop(k, None)
os.makedirs(WORK + "/_AI작업실")
os.makedirs(tmp + "/data")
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


def ask(jid, tool, inp, **extra):
    d = {"tool_name": tool, "tool_input": inp, "job_id": jid}
    d.update(extra)
    return call("/internal/asks", d)[1]


os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK)
import store as store_mod  # noqa: E402
jid = store_mod.Store(tmp + "/data/hub.db").add_job(None, "시험 일", "시험 일", "작업실", [], status="done")

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    check("시험 일 만들기", isinstance(jid, int))

    print("1. 기본은 꺼짐")
    p = call("/permissions")[1]
    check("설정에 슈퍼권한 칸이 있고 꺼져 있다", (p.get("super") or {}).get("on") is False)
    check("/internal/super 도 꺼짐", call("/internal/super")[1].get("on") is False)
    call("/permissions", {"modes": {"write_out": "block"}})
    r = ask(jid, "Write", {"file_path": tmp + "/elsewhere/a.txt", "content": "x"})
    check("꺼져 있으면 금지로 둔 밖 고치기는 거절", r.get("status") == "denied" and not r.get("super"))
    r = ask(jid, "Bash", {"command": "echo hi > " + tmp + "/elsewhere/b.txt"}, sbx_escape="샌드박스 밖", sbx_refuse="거절했어요")
    check("꺼져 있으면 샌드박스 밖 다시 돌리기도 거절", r.get("status") == "denied")

    print("2. 켜면 통과하고 남긴다")
    st, r = call("/permissions", {"super_mode": "yes"})
    check("true/false 가 아니면 막는다", st == 400)
    call("/permissions", {"super_mode": True})
    check("켜짐", call("/internal/super")[1].get("on") is True)
    with open(tmp + "/data/newapp.env", "w") as f:
        f.write("WEB_DIR=%s/web-apps\n" % tmp)
    r = ask(jid, "Bash", {"command": "bash tools/newapp/newapp.sh publish /tmp/a"})
    check("켜져 있어도 누구나 여는 주소로 올리기는 카드로 묻는다", r.get("status") == "pending" and "누구나" in json.dumps(call("/state")[1].get("asks"), ensure_ascii=False))
    r = ask(jid, "Bash", {"command": "osascript -l JavaScript -e 'Application(\"Mail\").outgoingMessages[0].send()'"})
    check("켜져 있어도 메일 앱으로 보내기는 카드로 묻는다", r.get("status") == "pending")
    r = ask(jid, "Write", {"file_path": tmp + "/elsewhere/a.txt", "content": "x"})
    check("금지로 둔 밖 고치기가 통과", r.get("status") == "allowed" and r.get("super") is True)
    r = ask(jid, "Bash", {"command": "echo hi > " + tmp + "/elsewhere/b.txt"}, sbx_escape="샌드박스 밖", sbx_refuse="거절했어요")
    check("샌드박스 밖 다시 돌리기가 통과", r.get("status") == "allowed" and r.get("super") is True)
    j = call("/jobs/%d" % jid)[1]
    su = (j.get("job") or j).get("super") or {}
    check("일 화면에 쓴 횟수와 곳이 보인다", su.get("count") == 2 and any("elsewhere" in x.get("where", "") for x in su.get("places", [])))

    print("3. 울트라는 무엇이든 통과하고, 고치기·지우기 전 사본을 남긴다 (perm-1210)")
    os.makedirs(WORK + "/_AI작업실/tmp", exist_ok=True)
    open(WORK + "/_AI작업실/tmp/keep.txt", "w").write("keep")
    r = ask(jid, "Read", {"file_path": WORK + "/.env"})
    check("비밀 파일도 통과", r.get("status") == "allowed")
    r = ask(jid, "Bash", {"command": "rm -rf " + WORK + "/_AI작업실/tmp"})
    check("지우기도 통과", r.get("status") == "allowed")
    bk = os.path.join(tmp, "data", "super", "backup")
    check("지우기 전 사본이 남는다", any("keep.txt" in fs for _, _, fs in os.walk(bk)))
    r = ask(jid, "Bash", {"command": "sudo pmset -a sleep 0"})
    check("시스템 바꾸기도 통과", r.get("status") == "allowed")
    r = ask(None, "Write", {"file_path": tmp + "/elsewhere/c.txt", "content": "x"})
    check("plop 일이 아닌 요청에는 쓰지 않는다", not r.get("super"))
    j = call("/jobs/%d" % jid)[1]
    check("울트라로 지나간 것이 쓴 곳에 남는다", ((j.get("job") or j).get("super") or {}).get("count", 0) >= 4)

    call("/permissions", {"super_mode": False})
    check("끄면 다시 꺼짐", call("/internal/super")[1].get("on") is False)
    print("모두 통과 (%d)" % n)
finally:
    srv.terminate()
