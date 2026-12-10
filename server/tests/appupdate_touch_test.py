#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""새 판 넣을 곳은 그 일이 실제로 다룬 앱만 (appupdate.job_traces·touched, 2026-12-01). python3 tests/appupdate_touch_test.py
#283 도화지 보정(MySite) 일이 도는 동안 다른 세션이 플롭 앱을 고쳐서 '플롭 아이폰·맥 앱에 넣기'가 떴던 것을 막는다."""
import json, os, sys, tempfile
tmp = os.path.realpath(tempfile.mkdtemp(prefix="appup-touch-"))
os.environ["HOME"] = tmp
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import appupdate as A

ok_n = 0
def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1

ios = os.path.join(tmp, "plop/작업실/projects/hub-ios")
mygarden = os.path.join(tmp, "Projects/MyApp-testflight")
T = {"iphone": {"key": "iphone", "dirs": [ios + "/Hub", ios + "/HubCore/Sources", ios + "/AppShared"]},
     "mac": {"key": "mac", "dirs": [ios + "/HubMac", ios + "/HubCore/Sources", ios + "/AppShared"]},
     "mygarden": {"key": "mygarden", "dirs": [mygarden + "/MyApp", mygarden + "/MyAppWidgets", mygarden + "/project.yml"]}}

class FakeStore:
    def __init__(self, asks, jobs):
        self.asks, self.jobs = asks, jobs
    def q(self, sql, args=()):
        return [{"tool_input": t} for jid, t in self.asks if jid == args[0]]
    def job(self, jid):
        return self.jobs.get(jid)
    def children(self, pid):
        return [j for j in self.jobs.values() if j.get("parent") == pid]

print("1. 기록에 앱 폴더가 없으면 넣지 않음 (MySite 일)")
proj = os.path.join(tmp, ".claude/projects/-Users-x-Work")
os.makedirs(proj)
with open(proj + "/sid-mysite-0001.jsonl", "w") as f:
    f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": "/Users/x/Projects/mysite/host/src/vision/paper.js"}}]}}) + "\n")
    f.write(json.dumps({"message": {"content": [{"type": "text", "text": "hub-ios 이야기만 함 " + ios}]}}) + "\n")   # 말 속 경로는 세지 않음
st = FakeStore([(1, json.dumps({"command": "cd ~/mysite-host && ls"}))], {1: {"id": 1, "session_id": "sid-mysite-0001"}})
tr = A.job_traces(st, st.job(1))
check("MySite 일 기록에 paper.js", "paper.js" in tr)
check("아이폰 앱 아님", not A.touched(tr, T["iphone"]))
check("맥 앱 아님", not A.touched(tr, T["mac"]))
check("MyGarden 아님", not A.touched(tr, T["mygarden"]))

print("2. Claude 대화 기록에서 맥 앱 파일을 고친 일")
with open(proj + "/sid-mac-0002.jsonl", "w") as f:
    f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": "Edit", "input": {"file_path": ios + "/HubMac/MacNative.swift"}}]}}) + "\n")
st = FakeStore([], {2: {"id": 2, "session_id": "sid-mac-0002"}})
tr = A.job_traces(st, st.job(2))
check("맥 앱", A.touched(tr, T["mac"]))
check("아이폰 앱은 아님(맥만의 폴더)", not A.touched(tr, T["iphone"]))

print("3. 묶음 폴더로 cd 해서 상대 경로로 고친 일은 묶음 안의 앱 모두")
st = FakeStore([(3, json.dumps({"command": "cd ~/plop/작업실/projects/hub-ios && sed -i '' 's/a/b/' Hub/X.swift"}, ensure_ascii=False))], {3: {"id": 3}})
tr = A.job_traces(st, st.job(3))
check("아이폰 앱", A.touched(tr, T["iphone"]))
check("맥 앱", A.touched(tr, T["mac"]))
check("MyGarden은 아님", not A.touched(tr, T["mygarden"]))

print("4. 큰 일은 딸린 미션의 기록까지")
st = FakeStore([(5, json.dumps({"file_path": mygarden + "/MyApp/Views/Home.swift"}))], {4: {"id": 4, "kind": "project"}, 5: {"id": 5, "parent": 4}})
tr = A.job_traces(st, st.job(4))
check("MyGarden", A.touched(tr, T["mygarden"]))
check("플롭 앱 아님", not A.touched(tr, T["iphone"]))

print("5. 이상한 세션 번호는 파일을 찾지 않음")
st = FakeStore([], {6: {"id": 6, "session_id": "../../etc/passwd"}})
check("빈 기록", A.job_traces(st, st.job(6)) == "")

print("\n모두 통과: %d개" % ok_n)
