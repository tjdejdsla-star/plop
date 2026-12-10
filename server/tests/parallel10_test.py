#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-248 시험: 열 개까지 함께 돌고, 하는 중인 일과 겹치는 새 일은 따로 돌지 않고 그 일에 합쳐진다.  python3 tests/parallel10_test.py
열두 개를 넣으면 열 개가 함께 돌고 둘은 기다린다 / 맨 먼저 넣은 일(예전에는 앞 일 목록 8개 밖으로 밀리던 자리)과 같은 일은 그 일에 합쳐지고 하던 일은 멈추지 않는다 /
하는 중인 일을 바꾸는 말은 그 일을 멈췄다가 바뀐 요청으로 이어 하게 한다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubpar10-")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="8", FAKE_PLAN_DELAY="0.2", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)   # 기본값(10)을 본다
env.pop("PLOP_INSIDE", None)
os.makedirs(tmp + "/Work")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False)[:1500])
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


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def summ(j):
    return ((j or {}).get("result") or {}).get("summary") or ""


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def task(text):
    c, d = call("/capture", {"text": text, "mode": "task"})
    assert c == 200 and d["parts"], d
    return d["parts"][0]["id"]


def works(j):
    """일한 횟수 (보고 다듬기 같은 곁 기록은 빼고)."""
    return len([r for r in (j or {}).get("runs") or [] if r.get("kind") in ("work", "followup")])


def when(jid, status):
    return wait_for(lambda: (lambda j: j if j["status"] == status else None)(job(jid)), 40)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 열 개까지 함께")
    call("/worker", {"action": "pause"})
    ids = [task("천천히 자료%d 정리하기" % n) for n in range(1, 13)]
    check("열두 개가 줄에 선다", wait_for(lambda: all(job(i)["status"] == "queued" for i in ids)))
    call("/worker", {"action": "resume"})
    most = [0]

    def ten():
        ss = [job(i)["status"] for i in ids]
        most[0] = max(most[0], ss.count("running"))
        return ss if ss.count("running") == 10 and ss.count("queued") == 2 else None
    check("열 개가 함께 돌고 둘은 차례를 기다린다", wait_for(ten, 20), [job(i)["status"] for i in ids])

    print("2. 하는 중인 일과 겹치는 새 일은 그 일에 합친다")
    first, second = ids[0], ids[1]
    dup = task("같은일=%d 자료1 정리하기" % first)
    jd = when(dup, "canceled")
    check("같은 일은 따로 돌지 않고 하는 중인 맨 처음 일 #%d 에 합쳐진다" % first, jd and "#%d" % first in (jd["error"] or ""), job(dup))
    check("합쳤다는 말이 대화에 남는다", any("합쳤어요" in (t.get("text") or "") for t in call("/state")[1].get("talk") or []))
    ch = task("앞일=%d 자료를 두 쪽으로 늘려줘" % second)
    jc = when(ch, "canceled")
    check("하는 중인 일을 바꾸는 말도 그 일 #%d 에 합쳐진다" % second, jc and "#%d" % second in (jc["error"] or ""), job(ch))

    print("3. 모두 끝까지")
    j1 = when(first, "done")
    check("같은 일이 와도 맨 처음 일은 멈추지 않고 한 번에 끝난다", j1 and works(j1) == 1 and "바뀐 요청" not in summ(j1), j1)
    j2 = when(second, "done")
    check("바뀐 일은 멈췄다가 바뀐 요청으로 이어 끝난다", j2 and works(j2) >= 2 and "바뀐 요청 반영" in summ(j2), j2)
    def all_done():
        ss = [job(i)["status"] for i in ids]
        most[0] = max(most[0], ss.count("running"))
        return all(s == "done" for s in ss)
    check("나머지 일도 모두 끝난다", wait_for(all_done, 40), [job(i)["status"] for i in ids])
    check("한꺼번에 돈 일은 열 개를 넘지 않았다 (%d)" % most[0], most[0] == 10)
    print("모두 통과 (%d)" % ok_n)
finally:
    srv.terminate()
