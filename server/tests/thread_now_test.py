#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""줄의 지금 단계 한 줄(now-1203) 시험. 임시 DB 로만 돈다(서버를 켜지 않음). python3 tests/thread_now_test.py"""
import json, os, sys, tempfile, time

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
import store as S
import dispatch as D

tmp = tempfile.mkdtemp(prefix="hubnow-")
st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
ok = 0


def check(name, cond):
    global ok
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


def job(title, status, notes=None, kind=None, parent=None):
    jid = st.add_job(1, title, title, "일", [], status="planning", kind=kind, parent=parent)
    st.x("UPDATE jobs SET status=?, notes=? WHERE id=?", (status, json.dumps(notes or [], ensure_ascii=False), jid))
    return jid


def line(title, *jids):
    tid = D.new_thread(st, title, "plop")
    for k, j in enumerate(jids):
        D.attach(st, "job", j, tid, at=time.time() + k * 0.01)
    return tid


def pub(tid):
    return D.thread_public(st, D.thread(st, tid))


a = job("하는 일", "running", [{"t": "자동 허용: 화면 코드를 읽으려고 · cat x", "at": 1}, {"t": "자동 허용: 서버 시험을 돌리려고 · python3 t.py", "at": 2}])
ta = line("하는 줄", a)
p = pub(ta)
check("하는 중 줄: now 는 jobs[].now 와 같은 글", p["state"] == "하는 중" and p["now"] == "서버 시험을 돌리기")
check("jobs[].now 와 같음(store.job_public)", st.job_public(st.job(a)).get("now") == p["now"])

b = job("기다리는 일", "queued")
tb = line("차례 줄", b)
check("차례 줄: 차례를 기다려요", pub(tb)["state"] == "기다림" and pub(tb)["now"] == "차례를 기다려요")

c = job("답 기다리는 일", "running", [{"t": "자동 허용: 파일을 고치려고 · sed", "at": 1}])
st.add_ask("tool", "허락", "무엇", "claude", job_id=c)
tc = line("답 줄", c)
check("내 차례 줄: 내 차례예요", pub(tc)["state"] == "내 차례" and pub(tc)["now"] == "내 차례예요")   # state1-1210

d0 = job("끝난 일", "done")
st.x("UPDATE jobs SET finished=? WHERE id=?", (time.time() - 7200, d0))
td = line("끝난 줄", d0)
check("끝난 줄: 빈 글", pub(td)["now"] == "" and pub(td)["state"].startswith("끝남"))

e1 = job("앞 일", "running", [{"t": "자동 허용: 사진을 줄이려고 · sips", "at": 1}])
e2 = job("뒤 일", "queued")
te = line("겹친 줄", e1, e2)
check("앞 일이 하는 중이면 줄도 하는 중, now 는 그 일의 단계", pub(te)["state"] == "하는 중" and pub(te)["now"] == "사진을 줄이기")

f = job("미션 묶음", "running", kind="project")
job("미션 하나", "running", [{"t": "자동 허용: 자료를 모으려고 · curl", "at": 1}], kind="mission", parent=f)
tf = line("미션 줄", f)
check("미션을 거느린 일: 하는 중인 미션의 과정", pub(tf)["now"] == "자료를 모으기")

g = job("과정 없는 일", "running")
tg = line("과정 없는 줄", g)
check("과정이 아직 없으면 빈 글(오류 없이)", pub(tg)["now"] == "" and pub(tg)["state"] == "하는 중")

tt = D.new_thread(st, "대화만", None)
check("대화만 있는 줄: 빈 글", pub(tt)["now"] == "")

check("려고 다듬기: 읽으려고→읽기, 모으려고→모으기, 고치려고→고치기", [D._ryeogo(x) for x in ("코드를 읽으려고", "자료를 모으려고", "버그를 고치려고", "그냥 글")] == ["코드를 읽기", "자료를 모으기", "버그를 고치기", "그냥 글"])
check("기존 칸은 그대로", all(k in pub(ta) for k in ("id", "title", "project", "state", "updated", "ai")))
print("모두 %d개 통과" % ok)
