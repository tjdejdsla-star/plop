#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-139 시험: 뒤에 들어온 글이 앞 일을 바꾸면 앞 일을 고쳐 진행하고 뒤 일은 거둔다.  python3 tests/amend_test.py
기다리는 앞 일 → 지시문에 바뀐 점이 붙는다 / 하는 중인 앞 일 → 멈췄다가 바뀐 요청으로 이어 한다 / 끝난 앞 일 → 이어서 시키기로 다시 한다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
import _tools
from _tools import check, wait_for
os.environ.setdefault("PLOP_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
import rules
assert not rules.quick("아까 그거 말고 상태 확인해줘"), "앞 일을 바꾸는 말은 가벼운 부탁 길로 새지 않는다"

tmp = tempfile.mkdtemp(prefix="plopamend-")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT=str(PORT), PLOP_CLAUDE=tmp + "/claude",
           FAKE_SLOW="6", PYTHONDONTWRITEBYTECODE="1")
env.pop("PLOP_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(tmp + "/Work")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


call = _tools.caller(BASE)


def summ(j):
    return ((j or {}).get("result") or {}).get("summary") or ""


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def task(text):
    c, d = call("/capture", {"text": text, "mode": "task"})
    assert c == 200 and d["parts"], d
    return d["parts"][0]["id"]


srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    # 1) 기다리는 앞 일: 일꾼을 멈춰 두고 앞 일·뒤 일을 넣는다
    call("/worker", {"action": "pause"})
    a = task("안내문 초안 쓰기")
    check("앞 일이 줄에 선다", wait_for(lambda: job(a)["status"] == "queued"))
    b = task("앞일=%d 날짜를 12일로 바꿔줘" % a)
    jb = wait_for(lambda: (lambda j: j if j["status"] == "canceled" else None)(job(b)))
    check("뒤 일은 앞 일에 합쳐져 거둬진다", jb and "#%d" % a in (jb["error"] or ""), job(b))
    ja = job(a)
    check("앞 일 지시문에 바뀐 점이 붙는다", "[뒤에 들어온 요청으로 바뀐 점" in ja["body"] and "12일" in ja["body"], ja)
    call("/worker", {"action": "resume"})
    ja = wait_for(lambda: (lambda j: j if j["status"] == "done" else None)(job(a)))
    check("앞 일이 바뀐 지시로 끝난다", ja and "바뀐 요청 반영" in summ(ja), ja)

    # 2) 끝난 앞 일: 이어서 시키기로 다시 한다
    n_runs = len(job(a)["runs"])
    c = task("앞일=%d 제목도 바꿔줘" % a)
    check("끝난 앞 일을 바꾸는 뒤 일도 거둬진다", wait_for(lambda: job(c)["status"] == "canceled"), job(c))
    ja = wait_for(lambda: (lambda j: j if j["status"] == "done" and len(j["runs"]) > n_runs else None)(job(a)))
    check("끝난 앞 일이 바뀐 요청으로 다시 끝난다", ja and "바뀐 요청 반영" in summ(ja), job(a))

    # 3) 하는 중인 앞 일: 멈추고 바뀐 요청으로 이어 한다
    d = task("천천히 안내서 만들기")
    check("앞 일이 하는 중이 된다", wait_for(lambda: job(d)["status"] == "running"))
    time.sleep(1)
    e = task("앞일=%d 안내서를 두 쪽으로 늘려줘" % d)
    check("하는 중인 앞 일을 바꾸는 뒤 일도 거둬진다", wait_for(lambda: job(e)["status"] == "canceled"), job(e))
    jd = wait_for(lambda: (lambda j: j if j["status"] == "done" else None)(job(d)), 40)
    check("하는 중이던 앞 일이 멈췄다가 바뀐 요청으로 끝난다", jd and "바뀐 요청 반영" in summ(jd) and len(jd["runs"]) >= 2, job(d))

    # 4) 관계없는 새 일은 그대로 따로 한다
    f = task("모임 자료 목록 만들기")
    jf = wait_for(lambda: (lambda j: j if j["status"] == "done" else None)(job(f)))
    check("관계없는 새 일은 따로 끝난다", jf and "바뀐 요청" not in summ(jf), job(f))
    print("모두 통과 (%d)" % check.n)
finally:
    srv.terminate()
    srv.wait(timeout=10)
