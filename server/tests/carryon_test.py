#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""끝낸 일에 이어서 고치기 시험(carryon.py, 1.16.4). 가짜 Claude 로 돈다. python3 tests/carryon_test.py
- 뒤에 온 말이 끝낸 일을 고치는 말이면 새 일이 아니라 그 일에 이어서, 지시에 앞 결과(파일 위치·요약)와 '처음부터 다시 하지 않기'가 붙는다.
- 이어 하다 멈춰 '그만둠'이 된 끝낸 일도 앞 일 목록에 남고 이어 시킬 수 있다. 결과로 대화 시작하기도 된다.
- 이어 시키던 것을 그만두면(하는 중이든 기다리는 중이든) 끝남으로 돌아간다.
- 결과를 놓고 하던 대화에서 새 일로 넘어간 말은 그 결과를 받고 시작한다."""
import json, os, sqlite3, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubcarry-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="6")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 1, "sian": {"auto": False}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s\\n----\\n" "$*" >> "%s/args.log"\ntee -a "%s/args.log" | "%s" "%s/fake_claude.py" "$@"\n' % (tmp, tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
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


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def db():
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    return c


def row(jid):
    with db() as c:
        r = c.execute("SELECT * FROM jobs WHERE id=?", (jid,)).fetchone()
        return dict(r) if r else {}


def status(jid):
    return row(jid).get("status")


def log():
    try:
        return open(tmp + "/args.log", encoding="utf-8").read()
    except OSError:
        return ""


def clear():
    open(tmp + "/args.log", "w").close()


def work_prompts():
    """가짜 Claude 가 받은 일 지시(나누기·대화가 아닌 것)들."""
    return [p for p in log().split("----\n") if "[맡은 일]" in p or "[이어서 시키는 말]" in p]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/server.err", "w"))
srv.stdout.readline()
time.sleep(0.5)
try:
    print("1. 끝낸 일 하나")
    st, r = call("/capture", {"text": "가정통신문 초안 써 줘 보고시험", "mode": "task"})
    A = r["parts"][0]["id"]
    check("끝남", wait_for(lambda: status(A) == "done", 60))
    path = row(A).get("path")
    check("결과 파일이 있음: %s" % path, bool(path))
    time.sleep(0.5)

    print("2. 뒤에 온 말이 끝낸 일을 고치면: 새 일이 아니라 그 일에 이어서, 앞 결과를 받고")
    clear()
    st, r = call("/capture", {"text": "날짜를 12일로 바꿔 줘 앞일=%d" % A, "mode": "task"})
    B = r["parts"][0]["id"]
    check("뒤 일은 앞 일에 반영되고 거둬짐", wait_for(lambda: status(B) == "canceled" and ("#%d" % A) in (row(B).get("error") or ""), 40))
    check("앞 일이 다시 돌아 끝남", wait_for(lambda: status(A) == "done" and work_prompts(), 60))
    p = work_prompts()[-1]
    check("하던 대화를 이음(--resume)", "--resume" in log())
    check("지시에 앞 결과 블록", "[앞서 끝낸 결과 - 이어서 고치는 차례]" in p)
    check("결과 파일의 온전한 위치", (WORK + "/" + path) in p)
    check("처음부터 다시 하지 않는다는 말", "처음부터 다시 조사하거나 새로 만들지 않는다" in p)
    check("요약도 함께", "- 요약:" in p)
    time.sleep(0.5)

    print("3. 이어 하다 멈춰 '그만둠'이 된 끝낸 일도 이어 시킬 수 있음")
    with db() as c:
        c.execute("UPDATE jobs SET status='canceled' WHERE id=?", (A,))
    clear()
    st, r = call("/capture", {"text": "표 하나 더 넣어 줘 앞일=%d" % A, "mode": "task"})
    C = r["parts"][0]["id"]
    check("앞 일 목록에 그만둠이 된 끝낸 일이 '끝남'으로 보임", wait_for(lambda: ("#%d [끝남]" % A) in log(), 30))
    check("뒤 일은 거둬짐", wait_for(lambda: status(C) == "canceled", 40))
    check("앞 일이 다시 돌아 끝남", wait_for(lambda: status(A) == "done" and any("표 하나 더" in x for x in work_prompts()), 60))
    time.sleep(0.5)

    print("4. 그만둠이 된 끝낸 일로도 대화 시작하기·이어 시키기")
    with db() as c:
        c.execute("UPDATE jobs SET status='canceled' WHERE id=?", (A,))
    st, r = call("/talk/new", {"job": A})
    check("대화 시작 200: %s" % st, st == 200 and r["about"]["job"] == A)
    st, r = call("/capture", {"text": "제목을 더 짧게 해 줘", "about": A, "mode": "task"})
    check("새 일 없이 그 일에 이어서: %s" % r.get("parts"), r.get("parts") and r["parts"][0]["id"] == A and r["parts"][0].get("followup"))
    check("다시 끝남", wait_for(lambda: status(A) == "done", 60))
    time.sleep(0.5)

    print("5. 이어 시키던 것을 하는 중에 그만두면 끝남으로 돌아감")
    st, r = call("/capture", {"text": "천천히 한 번 더 다듬어 줘", "about": A, "mode": "task"})
    check("이어서 도는 중", wait_for(lambda: status(A) == "running", 30))
    time.sleep(1.0)
    st, r = call("/jobs/%d/cancel" % A, {})
    check("그만두기 받음: %s %s" % (st, r), st == 200)
    check("끝남으로 돌아감(그만둠 아님)", wait_for(lambda: status(A) == "done", 30))
    check("쪽지", "앞서 낸 결과는 그대로" in (row(A).get("notes") or ""))
    check("결과 파일·요약은 그대로", row(A).get("path") == path and row(A).get("summary"))

    print("6. 결과를 놓고 하던 대화에서 새 일로 넘어간 말은 그 결과를 받고 시작")
    clear()
    st, r = call("/talk/new", {"job": A})
    st, r = call("/capture", {"text": "이걸로 학부모 안내 문자도 만들어서 넘겨 줄래?", "mode": "auto"})
    print("    받은 답: %s" % {k: r.get(k) for k in ("route", "parts", "talk")})
    def new_job():
        with db() as c:
            x = c.execute("SELECT id FROM jobs WHERE id>? AND IFNULL(kind,'')='' ORDER BY id DESC LIMIT 1", (C,)).fetchone()
            return x and x[0]
    D = wait_for(new_job, 30)
    check("새 일이 생김: %s" % D, bool(D))
    check("새 일이 끝남", wait_for(lambda: status(D) == "done", 60))
    p = next((x for x in work_prompts() if "[맡은 일]" in x), "")
    check("새 일 지시에 바탕 결과 블록", "[이 부탁의 바탕이 된 앞 결과]" in p and ("#%d" % A) in p)
    check("바탕 결과 파일 위치", (WORK + "/" + path) in p)

    print("\n모두 통과: %d개" % ok_n)
finally:
    srv.terminate()
