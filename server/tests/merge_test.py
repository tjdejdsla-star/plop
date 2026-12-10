#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.16.13 같은 대상은 한 프로젝트(dispatch.target_name·project_row·merge_similar). 서버 없이 돈다. python3 tests/merge_test.py"""
import os, sys, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubmerge-")
os.environ["HUB_DATA"] = tmp
sys.path.insert(0, HUB)
import store, dispatch as D
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(show)
        raise SystemExit(1)
    ok_n += 1


check("하는 일의 종류를 뗀 대상 이름", [D.target_name(x) for x in ("플롭 고치기", "MySite 디자인", "플롭수정", "MyGarden 앱 개발 작업", "학교 업무", "손글씨 폰트", "수정", "앱")]
      == ["플롭", "MySite", "플롭", "MyGarden 앱", "학교 업무", "손글씨 폰트", "수정", "앱"])
st = store.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
now = time.time()
for n, (name, state) in enumerate((("플롭", "on"), ("플롭 고치기", "on"), ("MySite", "on"), ("학교 업무", "on"), ("전시 디자인", "maybe"))):
    st.x("INSERT INTO projects(name,about,state,created,updated) VALUES(?,?,?,?,?)", (name, "목적 " + name if name == "플롭 고치기" else None, state, now - 100 + n, now - 100 + n))
j1 = st.add_job(None, "물방울 고쳐줘", "물방울 고치기", "작업실", [], body="b")
j2 = st.add_job(None, "점 표시 바꿔줘", "점 표시 바꾸기", "작업실", [], body="b")
j3 = st.add_job(None, "옛 일", "옛 일", "작업실", [], body="b")
st.update_job(j1, quiet=True, topic="플롭")
st.update_job(j2, quiet=True, topic="플롭 고치기")
st.update_job(j3, quiet=True, topic="MySite 수정")
t1 = D.new_thread(st, "물방울", "플롭")
t2 = D.new_thread(st, "점 표시", "플롭 고치기")
D.attach(st, "job", j1, t1)
D.attach(st, "job", j2, t2)
check("다른 이름이어도 같은 대상의 프로젝트를 찾음", D.project_row(st, "플롭 수정")["name"] == "플롭" and D.project_row(st, "MySite 작업")["name"] == "MySite")
check("이름이 같은 것이 먼저", D.project_row(st, "플롭 고치기")["name"] == "플롭 고치기")
m = D.merge_similar(st)
names = sorted(r["name"] for r in st.q("SELECT name FROM projects"))
check("갈라진 플롭 프로젝트가 하나로(대상 이름 그대로인 쪽으로)", names == ["MySite", "전시 디자인", "플롭", "학교 업무"], names)
check("일·줄도 함께 옮겨짐", st.job(j2)["topic"] == "플롭" and D.thread(st, t2)["project"] == "플롭")
check("프로젝트 없이 남은 다른 이름표도 맞춤", st.job(j3)["topic"] == "MySite", st.job(j3)["topic"])
check("목적 글은 살림", st.q("SELECT about FROM projects WHERE name='플롭'")[0]["about"] == "목적 플롭 고치기")
check("합친 기록", [x["from"] for x in st.get("dispatch_merged")] == ["플롭 고치기", "MySite 수정"], m)
check("두 번 돌려도 그대로", D.merge_similar(st) == [])
check("새 프로젝트는 대상 이름으로", D.touch_project(st, "새앱 고치기") == "새앱" and D.touch_project(st, "새앱 디자인") == "새앱")
check("이미 있는 대상이면 그 프로젝트", D.touch_project(st, "MySite 디자인") == "MySite" and D.touch_project(st, "전시", state="maybe") == "전시 디자인")
print("\n%d개 통과" % ok_n)
