#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""linkdev-1211: 아이폰이 읽는 기기 목록·끊기. 연결은 켜지 않음(시험 plop). python3 tests/linkdev_1211_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="linkdev-"))
DATA = tmp + "/data"
os.makedirs(DATA)
json.dump({}, open(DATA + "/config.json", "w"))
os.environ.update(HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json")
os.environ.pop("PLOP_LINK_OFF", None)
os.environ.pop("PLOP_LINK_ON", None)
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import link  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:500])
        raise SystemExit(1)
    ok_n += 1


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class H:
    def __init__(self, headers=None):
        self.headers = headers or {}

    def body(self):
        return {}


routes = []
link.install(routes, Bad, DATA, lambda: 8787, "t")
R = {(r[0], r[1]): r[2] for r in routes}
lk = link.LINK
now = int(time.time())
lk.devices = {"devPhone1": {"id": "devPhone1", "name": "아이폰", "kind": "ios", "pub": "x", "added": now - 10, "seen": now},
              "devPad22": {"id": "devPad22", "name": "아이패드", "kind": "ipad", "pub": "y", "added": now, "seen": now}}
me = H({"X-Plop-Link": link.MARK, "X-Plop-Device": "devPhone1"})
out = R[(r"/link/devices", "GET")](me, {})
check("목록 둘, me 는 묻는 기기만", [d["me"] for d in out["devices"]] == [True, False] and out["devices"][0]["name"] == "아이폰", out)
fake = H({"X-Plop-Link": "가짜", "X-Plop-Device": "devPhone1"})
check("표가 틀리면 me 없음", not any(d["me"] for d in R[(r"/link/devices", "GET")](fake, {})["devices"]))
fn = R[(r"/link/devices/([A-Za-z0-9_-]{4,80})/forget", "POST")]
try:
    fn(me, {}, "devPhone1")
    check("자기 자신은 못 끊음", False)
except Bad as e:
    check("자기 자신은 못 끊음", e.code == 400, e.msg)
lk._save_devices = lambda: None
r = fn(me, {}, "devPad22")
check("다른 기기 끊기", r["ok"] and [d["id"] for d in r["devices"]] == ["devPhone1"], r)
try:
    fn(me, {}, "nobody00")
    check("없는 기기 404", False)
except Bad as e:
    check("없는 기기 404", e.code == 404)
print("통과 %d, 실패 0" % ok_n)
