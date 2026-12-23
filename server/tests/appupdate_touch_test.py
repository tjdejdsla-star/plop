#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""새 판 넣을 곳은 그 일이 실제로 다룬 앱만 (appupdate.job_traces·touched, 2026-12-01). python3 tests/appupdate_touch_test.py
#283 도화지 보정(SHOP) 일이 도는 동안 다른 세션이 플롭 앱을 고쳐서 '플롭 아이폰·맥 앱에 넣기'가 떴던 것을 막는다."""
import json, os, sys, tempfile
from _tools import check
tmp = os.path.realpath(tempfile.mkdtemp(prefix="appup-touch-"))
os.environ["HOME"] = tmp
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import appupdate as A


ios = os.path.join(tmp, "Work/_AI작업실/projects/plop-ios")
myapp = os.path.join(tmp, "Projects/MyApp-testflight")
T = {"iphone": {"key": "iphone", "dirs": [ios + "/Plop", ios + "/PlopCore/Sources", ios + "/AppShared"]},
     "mac": {"key": "mac", "dirs": [ios + "/PlopMac", ios + "/PlopCore/Sources", ios + "/AppShared"]},
     "myapp": {"key": "myapp", "dirs": [myapp + "/MyApp", myapp + "/MyAppWidgets", myapp + "/project.yml"]}}

class FakeStore:
    def __init__(self, asks, jobs):
        self.asks, self.jobs = asks, jobs
    def q(self, sql, args=()):
        return [{"tool_input": t} for jid, t in self.asks if jid == args[0]]
    def job(self, jid):
        return self.jobs.get(jid)
    def children(self, pid):
        return [j for j in self.jobs.values() if j.get("parent") == pid]

print("1. 기록에 앱 폴더가 없으면 넣지 않음 (SHOP 일)")
proj = os.path.join(tmp, ".claude/projects/-Users-x-Work")
os.makedirs(proj)
with open(proj + "/sid-shop-0001.jsonl", "w") as f:
    f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": "/Users/x/Projects/shop/host/src/vision/paper.js"}}]}}) + "\n")
    f.write(json.dumps({"message": {"content": [{"type": "text", "text": "plop-ios 이야기만 함 " + ios}]}}) + "\n")   # 말 속 경로는 세지 않음
st = FakeStore([(1, json.dumps({"command": "cd ~/shop-host && ls"}))], {1: {"id": 1, "session_id": "sid-shop-0001"}})
tr = A.job_traces(st, st.job(1))
check("SHOP 일 기록에 paper.js", "paper.js" in tr)
check("아이폰 앱 아님", not A.touched(tr, T["iphone"]))
check("맥 앱 아님", not A.touched(tr, T["mac"]))
check("숲 아님", not A.touched(tr, T["myapp"]))

print("2. Claude 대화 기록에서 맥 앱 파일을 고친 일")
with open(proj + "/sid-mac-0002.jsonl", "w") as f:
    f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": ios + "/PlopMac/MacNative.swift"}}]}}) + "\n")
st = FakeStore([], {2: {"id": 2, "session_id": "sid-mac-0002"}})
tr = A.job_traces(st, st.job(2))
check("맥 앱", A.touched(tr, T["mac"]))
check("아이폰 앱은 아님(맥만의 폴더)", not A.touched(tr, T["iphone"]))

print("3. 묶음 폴더로 cd 해서 상대 경로로 고친 일은 묶음 안의 앱 모두")
st = FakeStore([(3, json.dumps({"command": "cd ~/Work/_AI작업실/projects/plop-ios && sed -i '' 's/a/b/' Plop/X.swift"}, ensure_ascii=False))], {3: {"id": 3}})
tr = A.job_traces(st, st.job(3))
check("아이폰 앱", A.touched(tr, T["iphone"]))
check("맥 앱", A.touched(tr, T["mac"]))
check("숲은 아님", not A.touched(tr, T["myapp"]))

print("4. 큰 일은 딸린 미션의 기록까지")
st = FakeStore([(5, json.dumps({"file_path": myapp + "/MyApp/Views/Home.swift"}))], {4: {"id": 4, "kind": "project"}, 5: {"id": 5, "parent": 4}})
tr = A.job_traces(st, st.job(4))
check("숲", A.touched(tr, T["myapp"]))
check("플롭 앱 아님", not A.touched(tr, T["iphone"]))

print("5. 이상한 세션 번호는 파일을 찾지 않음")
st = FakeStore([], {6: {"id": 6, "session_id": "../../etc/passwd"}})
check("빈 기록", A.job_traces(st, st.job(6)) == "")

print("\n모두 통과: %d개" % check.n)
