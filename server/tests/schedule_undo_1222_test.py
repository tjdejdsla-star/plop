#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""지운 예약 되돌리기(POST /schedule/N/resume)와 화면이 때를 고칠 때 쓰는 rule 값.
진짜 AI·바깥 없음. python3 tests/schedule_undo_1222_test.py"""
import json, os, sys, tempfile, threading
HUB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = os.path.realpath(tempfile.mkdtemp(prefix="schedule-undo-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SCHED_TICK="3600", PLOP_LANG="ko")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, schedule  # noqa: E402


class Bad(Exception):
    pass


class Worker:
    lock = threading.Lock()

    def __getattr__(self, name):
        return lambda *a, **k: None


class H:
    def __init__(self, d=None):
        self.d = d or {}

    def body(self):
        return self.d


def check(name, cond, info=None):
    print(("  통과  " if cond else "  실패  ") + name)
    if not cond:
        print("        ", str(info)[:600])
        raise SystemExit(1)


st, routes = store.Store(T + "/data/hub.db"), []
sch = schedule.install(st, Worker(), routes, Bad, tick=3600)
R = {(p, m): f for p, m, f in routes}
act = R[(r"/schedule/(\d+)/(cancel|pause|resume|run)", "POST")]
edit = R[(r"/schedule/(\d+)", "POST")]
new = R[(r"/schedule", "POST")](H({"text": "평일 오후 5시 30분에 메일 확인하기"}), {})
it = new["item"]
sid = str(it["id"])
check("때를 고칠 값이 온다", it["rule"].get("type") == "weekly" and it["rule"].get("days") == [0, 1, 2, 3, 4] and it["rule"].get("at") == "17:30", it)
act(H(), {}, sid, "cancel")
check("지우면 목록에서 빠진다", all(str(x["id"]) != sid for x in sch.items()) if hasattr(sch, "items") else sch.row(sid)["status"] == "cancelled")
for a in ("pause", "run"):
    try:
        act(H(), {}, sid, a)
        check("지운 것에 %s 는 안 된다" % a, False)
    except Bad as e:
        check("지운 것에 %s 는 안 된다" % a, e.args[0] == 404, e.args)
back = act(H(), {}, sid, "resume")
check("되돌리면 다시 켜진다", back["ok"] and back["item"]["status"] == "on" and back["item"]["rule"] == it["rule"] and back["item"].get("next"), back)
ed = edit(H({"when": "평일 오전 8시"}), {}, sid)
check("시각만 고쳐도 되풀이는 그대로", ed["item"]["rule"].get("days") == [0, 1, 2, 3, 4] and ed["item"]["rule"].get("at") == "08:00", ed)
print("모두 통과")
