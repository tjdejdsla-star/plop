#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""flowb-1211: 미션 하나 바꾸기(373)·나중에·알아서(385)·지금 보는 페이지(378). 진짜 AI 없음. python3 tests/flowb_1211_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="flowb-1211-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0", HUB_PROBE="0", HUB_RAM_GATE="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, choice, jobctl, flow, expert, worker  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


st = store.Store(T + "/data/hub.db", owner=True)
dispatch.ensure(st)
flow.ensure(st)
W = worker.Worker(st, "http://127.0.0.1:1")
killed = []
W._kill = lambda jid: killed.append(jid)

print("1. 미션 하나 바꾸기 (373)")
q = st.add_job(None, "표 만들기", "표 만들기", "work", [], status="queued", body="표 만들기")
r = jobctl.change(st, W, q, "세로로 말고 가로로")
check("시작 전이면 지시에 덧붙임", r["how"] == "queued" and "가로로" in st.job(q)["body"], st.job(q)["body"])
run = st.add_job(None, "그림 그리기", "그림 그리기", "work", [], status="running")
W.active[run] = {"run": None}
r = jobctl.change(st, W, run, "파란색으로")
check("하는 중이면 멈추고 바뀐 말로 이어 하기", r["how"] == "running" and W.amends.get(run) == "파란색으로" and W.active[run].get("cancel") and killed == [run], r)
W.active.pop(run, None)
dn = st.add_job(None, "글 쓰기", "글 쓰기", "work", [], status="done")
r = jobctl.change(st, W, dn, "더 짧게")
check("끝났으면 이어 하기로 다시 줄에", r["how"] == "done" and st.job(dn)["status"] == "queued" and "더 짧게" in (st.job(dn).get("followup") or ""), st.job(dn))
try:
    jobctl.change(st, W, dn, " ")
    check("빈 말은 거절", False)
except ValueError:
    check("빈 말은 거절", True)

print("2. 나중에·알아서 (385)")


def inbox():   # 시험에선 flow 를 붙이지 않아 가벼운 길로 보고, 캐시는 매번 비운다
    flow._cache["v"] = None
    return flow.inbox(st, full=False)


tid = dispatch.new_thread(st, "디자인 고르기", "플롭")
j = st.add_job(None, "디자인", "디자인", "work", [], status="done")
dispatch.attach(st, "job", j, tid, at=time.time())
aid, _ = choice.create(st, j, "어느 쪽으로 할까요?", [{"label": "A", "does": "a"}, {"label": "B", "does": "b"}], 1, None, True)
rj = st.add_job(None, "파일 지우기", "파일 지우기", "work", [], status="running")
dispatch.attach(st, "job", rj, tid, at=time.time())
perm = st.add_ask("perm", "파일을 지워도 될까요?", "rm x", "Claude", job_id=rj)   # 허락 카드: 내 차례를 만든다(알아서는 건드리지 않음)
ib = inbox()
check("고를 카드가 있으면 내 차례", any(x["id"] == tid for x in ib["me"]), ib)
r = jobctl.later(st, tid, "내일 아침 9시")
ib = inbox()
check("나중에: 내 차례에서 빠지고 later 로", not any(x["id"] == tid for x in ib["me"]) and any(x["id"] == tid for x in ib.get("later", [])) and r["later"], ib)
check("줄 정보에 later", dispatch.thread_public(st, dispatch.thread(st, tid)).get("later"))
try:
    jobctl.later(st, tid, "언젠가")
    check("못 읽는 때는 거절", False)
except ValueError:
    check("못 읽는 때는 거절", True)
jobctl.later(st, tid, None)
check("null 이면 다시 내 차례", any(x["id"] == tid for x in inbox()["me"]))
st.x("UPDATE threads SET later_until=? WHERE id=?", (time.time() - 1, tid))
check("때가 지나면 저절로 다시", any(x["id"] == tid for x in inbox()["me"]))
r = jobctl.auto_answer(st, W, tid)
a = st.ask(aid)
check("알아서: 추천(1)대로 고름", r["answered"] == [aid] and a["status"] == "answered" and json.loads(a["more"]).get("picked") == 1, (r, a))
check("허락 카드는 그대로 남기고 알림", r["left"] == 1 and st.ask(perm)["status"] == "pending" and "허락" in r["say"], r)
check("두 번째는 고를 것 없음", jobctl.auto_answer(st, W, tid)["answered"] == [])

print("3. 지금 보는 페이지 (378)")
expert.DATA = T + "/data"
jid = 77
os.makedirs(T + "/data/run/live/77")
lines = [
    {"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "mcp__claude-in-chrome__navigate", "input": {"url": "https://example.com/login"}}]}},
    {"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "b", "name": "mcp__claude-in-chrome__computer", "input": {"action": "screenshot"}}]}},
    {"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "c", "name": "Bash", "input": {"command": "ls"}}]}},
]
with open(T + "/data/run/live/77/out.jsonl", "w") as f:
    f.write("\n".join(json.dumps(x) for x in lines) + "\n")
lv = expert.live(jid)
check("마지막 연 페이지", (lv.get("page") or {}).get("url") == "https://example.com/login", lv)
check("화면을 쓰는 중", lv.get("screen") is True)

print("통과 %d, 실패 0" % ok_n)
