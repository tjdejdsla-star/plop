#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-206 "할 일"이라고 짚어 보낸 말 시험: 내 할 일로 올라가고, 애매하면 route.ask 로 묻고, AI 에게 넘기기(reroute mine→task).
python3 tests/todo_test.py  (가짜 claude 로 몇 초)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub206-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_RAM_GATE="0", HUB_PROBE="0", HUB_SELF_RESTART="0",
           HUB_SESSIONS_DIR=tmp + "/sessions", HUB_SCHED_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
for d in (WORK + "/작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "parallel": 1}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
os.environ["HUB_DATA"] = tmp + "/data"
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        try:
            v = fn()
        except Exception:
            v = None
        if v:
            return v
        time.sleep(0.2)
    return None


import rules  # noqa: E402

print("1. 규칙: 할 일이라고 짚은 말")
T = rules.todo
for s, want in [("할 일: 우유 사기", "우유 사기"), ("할일 서류 제출", "서류 제출"), ("할 일 목록에 추가해 줘: 학부모 상담 준비", "학부모 상담 준비"),
                ("학부모 상담 준비 할 일에 추가해 줘", "학부모 상담 준비"), ("할 일에 우유 사기 넣어 줘", "우유 사기"), ("할일 추가해줘 택배 반품", "택배 반품"),
                ("수행평가 채점은 내가 할 일", "수행평가 채점"), ("할 일: 보고서 써 줘", "보고서 써 줘"), ("todo: 택배 반품", "택배 반품"),
                ("다음주 할 일 수행평가 채점", "수행평가 채점")]:
    check("내 할 일 %r → %r" % (s, want), T(s)[0] == "mine" and rules.mine_title(s) == want and rules.is_mine(s))
check("애매하면 ask (올리되 묻는다)", T("수행평가 채점 할 일")[0] == "ask" and rules.is_mine("수행평가 채점 할 일"))
for s in ["할 일 뭐 남았어", "할 일 정리해 줘", "해야 할 일이 너무 많아", "이건 네가 할 일이야", "판화 수업 자료 만들어 줘", "할 일로 올려 줘", "AI 가 할 일: 보고서"]:
    check("할 일이 아니다 %r" % s, T(s)[0] is None)
check("예전 말은 그대로: 마트 가서 세제 사야 해", rules.is_mine("마트 가서 세제 사야 해") and not rules.is_mine("활동지 만들어 줘"))

p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
try:
    check("서버가 켜진다", wait_for(lambda: call("/health")[0] == 200, 20))
    open_mine = lambda: {m["title"]: m for m in call("/state")[1]["mine"] if not m.get("done")}

    print("2. 보내면 내 할 일 목록에 올라간다 (AI 일로 가지 않는다)")
    c, d = call("/capture", {"text": "할 일 목록에 추가해 줘: 학부모 상담 준비"})
    check("답이 온다", c == 200)
    check("갈 곳은 mine, 묻지 않는다", d["route"]["to"] == "mine" and not d["route"].get("ask"))
    check("일은 만들지 않는다", all(x.get("mine") for x in d["parts"]))
    check("목록에 제목만 올라간다", "학부모 상담 준비" in open_mine())
    d = call("/capture", {"text": "할 일: 우유 사기, 서류 제출"})[1]
    check("늘어놓은 것 모두 올라간다", d["route"]["to"] == "mine" and {"우유 사기", "서류 제출"} <= set(open_mine()))

    print("3. 애매하면 올려 두고 묻는다")
    d = call("/capture", {"text": "수행평가 채점 할 일"})[1]
    check("route.ask 가 붙는다", d["route"]["to"] == "mine" and d["route"].get("ask") is True and d["route"].get("why"))
    mid = next(x["id"] for x in d["parts"] if x.get("mine"))
    check("미리 보기도 내 할 일로", call("/guess", {"text": "할 일: 택배 반품"})[1]["to"] == "mine")
    c, r = call("/reroute", {"mine": mid, "to": "task"})
    check("AI 에게 맡기기 누르면 일로 간다", c == 200 and r.get("parts") and not r["parts"][0].get("mine"))
    check("내 할 일에서는 빠진다", "수행평가 채점 할 일" not in open_mine())
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    p.terminate()
    try:
        p.wait(5)
    except Exception:
        p.kill()
