#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.16.5 엔진 본체가 끝났는데 딸린 프로그램이 출력 통로를 쥐고 있어도 일이 끝나는지 (일 287, 2026-12-01).
python3 tests/v1165_orphan_test.py   (약 10초)"""
import os, sys, tempfile, time
os.environ["PLOP_ORPHAN_GRACE"] = "2"
os.environ["PLOP_AFTER_RESULT"] = "3"
os.environ.setdefault("PLOP_RAM_GATE", "0")
tmp = tempfile.mkdtemp(prefix="plop1165o")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp)   # 진짜 plop 자료는 건드리지 않는다
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from engines import cli  # noqa: E402
from engines.base import Req  # noqa: E402


class Fake:
    def parse(self, m, state, req):
        state["result"] = {"ok": True, "text": "끝"}
        return [{"t": "text", "text": "끝"}]


# 본체는 바로 끝나지만, 뒤에 띄운 sleep 이 출력 통로를 물려받아 120초 쥐고 있다
cmd = ["/bin/bash", "-c", "sleep 120 & echo '{\"type\":\"result\"}'; exit 0"]
t0 = time.time()
evs = list(cli.CliRun(Fake(), Req("work", "x", cwd=tmp, timeout=100), cmd).events())
took = time.time() - t0
assert took < 15, "통로를 쥔 프로그램 때문에 %.0f초나 기다림" % took
res = [e for e in evs if e.get("t") == "result"][-1]
assert res["ok"] and res["text"] == "끝", res

# 보통 프로그램은 바로 끝나고 아무것도 끄지 않는다
t0 = time.time()
evs = list(cli.CliRun(Fake(), Req("work", "x", cwd=tmp, timeout=100), ["/bin/bash", "-c", "echo '{}'"]).events())
assert time.time() - t0 < 3 and [e for e in evs if e.get("t") == "result"][-1]["ok"]

# 오래 일하는 프로그램(본체가 살아 있음)은 끊지 않는다
t0 = time.time()
evs = list(cli.CliRun(Fake(), Req("work", "x", cwd=tmp, timeout=100), ["/bin/bash", "-c", "sleep 4; echo '{}'"]).events())
assert time.time() - t0 >= 4 and [e for e in evs if e.get("t") == "result"][-1]["ok"]
# 결과 줄을 낸 뒤 본체가 뒷일(개발 서버 등)을 기다리며 끝나지 않아도, 조용해지면 끊고 결과는 살린다 (일 286)
t0 = time.time()
evs = list(cli.CliRun(Fake(), Req("work", "x", cwd=tmp, timeout=100), ["/bin/bash", "-c", "echo '{}'; sleep 120"]).events())
took2 = time.time() - t0
assert took2 < 12, "결과 뒤 뒷일 때문에 %.0f초나 기다림" % took2
assert [e for e in evs if e.get("t") == "result"][-1]["ok"], evs
# 결과 뒤에도 줄이 계속 나오면(뒷일이 끝나 새 차례) 끊지 않는다
t0 = time.time()
evs = list(cli.CliRun(Fake(), Req("work", "x", cwd=tmp, timeout=100), ["/bin/bash", "-c", "for i in 1 2 3 4 5 6; do echo '{}'; sleep 1; done"]).events())
assert time.time() - t0 >= 5.5, "줄이 이어지는데 끊으면 안 됨"
print("1.16.5 딸린 프로그램·결과 뒤 뒷일 시험 5개 통과 (%.1f초, %.1f초)" % (took, took2))

# 결과 줄 없이 소식이 끊긴 실행은 worker 가 끊는다. 확인 카드를 기다리는 동안은 끊지 않는다.
os.environ["PLOP_IDLE_SEC"] = "2"
import store, worker  # noqa: E402
st = store.Store(os.path.join(tmp, "t.db"))
w = worker.Worker(st, "http://127.0.0.1:1")


class Run:
    def __init__(self):
        self.killed = False

    def kill(self):
        self.killed = True


r, beat = Run(), {"at": time.time(), "idle": False, "end": False}
w._idle_guard(1, r, beat)
time.sleep(4)
assert r.killed and beat["idle"], "소식 없는 실행을 끊어야 함"
st.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,blocking,created) VALUES(2,'k','t','w','f',0,'pending',1,?)", (time.time(),))
r2, beat2 = Run(), {"at": time.time(), "idle": False, "end": False}
w._idle_guard(2, r2, beat2)
time.sleep(4)
assert not r2.killed, "카드 답을 기다리는 일은 끊지 않음"
beat2["end"] = True
print("1.16.5 소식 없는 실행 끊기 시험 2개 통과")
