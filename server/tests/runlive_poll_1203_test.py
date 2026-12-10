#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 시험: 이어받은 실행(popen 없음)을 따라 읽을 때 ps 를 0.1초마다 띄우지 않는다(서버 전체가 멎던 원인),
그래도 프로세스가 끝나면 곧바로 끝난 것으로 본다. python3 tests/runlive_poll_1203_test.py  (임시 폴더에서 돈다)"""
import os, subprocess, sys, tempfile, time, threading

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.environ.get("HUB_DIR") or os.path.dirname(HERE)
sys.path.insert(0, HUB)
import runlive

ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or show is None else "  " + str(show)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


calls = {"ps": 0}
real_run = subprocess.run


def counting_run(cmd, *a, **k):
    if isinstance(cmd, (list, tuple)) and cmd and cmd[0] == "ps":
        calls["ps"] += 1
    return real_run(cmd, *a, **k)


runlive.subprocess.run = counting_run

d = tempfile.mkdtemp(prefix="runlive-poll-")
p = subprocess.Popen(["sleep", "30"], start_new_session=True)
meta = {"pid": p.pid, "lstart": runlive._lstart(p.pid), "started": time.time(), "cmd0": "sleep"}
open(os.path.join(d, "out.jsonl"), "w").close()
calls["ps"] = 0
live = runlive.Live(d, meta, None)   # 다시 켠 뒤 이어받은 것처럼 popen 없음
check("이어받은 실행으로 만들어짐", live.adopted)
for _ in range(100):
    assert live.running()
check("살아 있는 동안 100번 물어도 ps 는 한 번만", calls["ps"] <= 1, calls)

# lines() 를 1초 돌려도 ps 가 거의 안 뜬다
calls["ps"] = 0
stop = {"v": False}
got = []
t = threading.Thread(target=lambda: got.extend(live.lines(stop=lambda: stop["v"])), daemon=True)
t.start()
with open(os.path.join(d, "out.jsonl"), "a") as f:
    f.write('{"t":"a"}\n'); f.flush()
time.sleep(1.2)
check("따라 읽는 1.2초 동안 ps 0~1번(예전엔 약 10번)", calls["ps"] <= 1, calls)

# 프로세스가 rc 없이 사라지면 곧 끝남으로
p.kill(); p.wait()
end = time.time() + 5
while t.is_alive() and time.time() < end:
    time.sleep(0.05)
check("프로세스가 사라지면 lines() 가 몇 초 안에 끝남", not t.is_alive())
check("앞서 쓴 줄은 읽었음", any('"a"' in x for x in got), got)
check("죽은 뒤 running() 은 거짓", live.running() is False)

# 다른 프로그램이 같은 번호를 받은 경우(시작 시각 다름)는 30초 대조 때 걸러짐
q = subprocess.Popen(["sleep", "30"], start_new_session=True)
fake = runlive.Live(d, {"pid": q.pid, "lstart": "Mon Jan 1 00:00:00 2001"}, None)
check("시작 시각이 다르면 첫 물음에서 죽은 것으로", fake.running() is False)
q.kill(); q.wait()

# 새로 띄운 실행(popen 있음)은 예전처럼 poll
r = subprocess.Popen(["sleep", "0.2"])
own = runlive.Live(d, {"pid": r.pid}, r)
calls["ps"] = 0
check("직접 띄운 실행은 살아 있음", own.running())
r.wait()
check("직접 띄운 실행이 끝나면 거짓, ps 안 씀", own.running() is False and calls["ps"] == 0, calls)
print("모두 통과 %d" % ok_n)
