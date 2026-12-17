#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""여러 날 보기(days.py) 시험.
python3 tests/days_1217_test.py  (가짜 claude 로 몇 초)"""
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
           HUB_SESSIONS_DIR=tmp + "/sessions", HUB_SCHED_TICK="99999", HUB_MEMO_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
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


from datetime import date, timedelta  # noqa: E402

p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=open(tmp + "/server.log", "w"), stderr=subprocess.STDOUT)
try:
    check("서버가 켜진다", wait_for(lambda: call("/health")[0] == 200, 20))
    k = lambda n: (date.today() + timedelta(days=n)).isoformat()
    check("때가 틀리면 400", call("/days?from=x&to=y")[0] == 400 and call("/days?from=%s&to=%s" % (k(3), k(0)))[0] == 400 and call("/days?from=%s&to=%s" % (k(0), k(62)))[0] == 400)
    c, d = call("/days?from=%s&to=%s" % (k(0), k(6)))
    check("이레", c == 200 and [x["day"] for x in d["days"]] == [k(n) for n in range(7)] and all(x["agents"] == [] for x in d["days"]))
    it = call("/capture", {"text": "내일 오후 3시에 치과"})[1]["schedule"][0]
    call("/agent/today", {"agent": "desk", "day": k(1), "events": [{"title": "회의", "time": "10:00"}]})
    A = {a["agent"]: a for a in call("/days?from=%s&to=%s" % (k(1), k(1)))[1]["days"][0]["agents"]}
    check("plop 일정과 에이전트 일정이 같은 꼴로", A["plop"]["events"] == [{"title": "치과", "sched": it["id"], "live": True, "time": "15:00"}] and A["desk"]["events"][0]["title"] == "회의")
    c, r = call("/schedule/%d" % it["id"], {"when": "모레 4시"})
    check("때를 고치면 달력도", c == 200 and r["item"]["event"] == {"title": "치과", "day": k(2), "time": "16:00"} and r["item"]["next"][11:16] == "15:30")
    c, r = call("/schedule/%d" % it["id"], {"text": "치과 검진"})
    check("이름만 고치면 때는 그대로", r["item"]["event"] == {"title": "치과 검진", "day": k(2), "time": "16:00"} and r["item"]["next"][11:16] == "15:30")
    check("알아듣지 못하는 때는 400", call("/schedule/%d" % it["id"], {"when": "음"})[0] == 400)
    call("/schedule/%d/cancel" % it["id"], {})
    check("지우면 달력에서도", call("/today?day=" + k(2))[1]["agents"] == [])
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    p.terminate()
    try:
        p.wait(5)
    except Exception:
        p.kill()
