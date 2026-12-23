#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217 묶음 1: 보낸 푸시·거른 푸시가 data/push-log.jsonl 에 한 줄씩, 30일 지나면 지움, GET /push/log 요약.
바깥으로는 아무것도 보내지 않는다(보내기는 가짜). python3 tests/pushlog_1217_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="pushlog1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)
with open(DATA + "/config.json", "w") as f:
    json.dump({"notify": {"quiet": ""}}, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import config, pushlog, presence  # noqa: E402
from channels import apns  # noqa: E402

presence.watching = lambda now, mac_away=None: False
p = apns.Push()
p.idle_fn = lambda: 1e9                       # Mac 안 씀
p.devices = lambda: [{"token": "a" * 64, "env": "production"}]
p.ready = lambda: True
p.badge = lambda: None
sent = []
p.post_fn = lambda tok, env, note: (sent.append(note) or (200, ""))

# 보냄
assert p.send("ask", "고칠까요", "", {"id": 7, "level": 1, "nid": "ask-7", "open": "ask:7"}) == 1
# 거름: 조용한 보고
assert p.send("msg", "정리", "임시 파일 3개를 지웠어요", {"id": 9, "level": 5, "agent": "tidy"}) == 0
# 거름: 설정에서 끔
with open(DATA + "/config.json", "w") as f:
    json.dump({"notify": {"quiet": "", "done": "off"}}, f)
config.reload()
assert p.send("done", "보고서 만들기", "", {"id": 3, "level": 4, "nid": "done-3"}) == 0

rows = pushlog.read(1)
assert [r["sent"] for r in rows] == [True, False, False], rows
assert rows[0]["kind"] == "ask" and rows[0]["devices"] == 1 and rows[0]["title"] == "고칠까요", rows[0]
assert rows[1]["why"] == "조용한 보고" and rows[1]["src"] == "tidy", rows[1]
assert rows[2]["why"] == "설정에서 끔", rows[2]
raw = open(pushlog.path(), encoding="utf-8").read()
assert "a" * 64 not in raw, "기기 번호를 적으면 안 됨"

s = pushlog.summary(7)
day = time.strftime("%Y-%m-%d")
assert s["days"][day]["ask"] == {"sent": 1, "skip": 0} and s["days"][day]["done"] == {"sent": 0, "skip": 1}, s["days"]
assert s["why"] == {"조용한 보고": 1, "설정에서 끔": 1}, s["why"]
assert s["recent"][0]["kind"] == "done", "최근 것이 먼저"

# 30일 지난 줄은 지움
old = time.time() - 40 * 86400
with open(pushlog.path(), "a", encoding="utf-8") as f:
    f.write(json.dumps({"at": time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(old)), "kind": "done", "sent": True}) + "\n")
pushlog._prune(time.time())
assert len(pushlog.read(60)) == 3, "40일 전 줄은 지워져야 함"

# 주소
routes = []
class Bad(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
pushlog.install(routes, Bad)
(_, meth, fn), = routes
assert meth == "GET" and fn(None, {"days": ["7"]})["why"]
try:
    fn(None, {"days": ["x"]})
    raise SystemExit("days 가 숫자가 아니면 거절")
except Bad:
    pass
print("pushlog_1217_test ok")
