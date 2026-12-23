#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217: 푸시 배지 = 내 차례 숫자 하나(inbox.count). 결과·소식·조용한 보고·멈춘 뒤처리 일은 세지 않는다.
python3 tests/badge_me_1217_test.py"""
import json, os, sys, tempfile, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.dont_write_bytecode = True
with tempfile.TemporaryDirectory(prefix="badgeme-") as tmp:
    with open(tmp + "/config.json", "w") as f:
        json.dump({"notify": {"quiet": "", "ring": []}}, f)
    os.environ.update(PLOP_WORK_DIR=tmp, PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json", PLOP_LINK="0", PLOP_PROBE="0")
    import store, dispatch, flow
    from channels import apns
    st = store.Store(str(Path(tmp) / "plop.db"))
    dispatch.ensure(st)
    flow.ensure(st)
    flow.patch_apns(st)
    p = apns.Push.__new__(apns.Push)
    p.store = st

    def counts():
        flow.bump()
        light, full = flow.inbox(st, full=False), flow.inbox(st)
        return light["count"], full["count"], p.badge()

    assert counts() == (0, 0, 0), counts()

    # 결과(새로 끝난 일)·소식·조용한 보고는 숫자에 안 듦
    e = st.add_entry("자료 완성", "ui")
    j = st.add_job(e, "자료 완성", "자료 완성", "일", [{"t": "하기"}], status="running")
    tid = dispatch.new_thread(st, "자료", "시험")
    dispatch.attach(st, "job", j, tid)
    st.finish_job(j, "준비됐어요.", None, "준비됐어요.")
    st.msg_send("tidy", "Mac 정리: 임시 파일 3개를 지웠어요.")
    st.msg_send("tidy", "조용한 보고", quiet=True)
    light, full, badge = counts()
    assert (light, full, badge) == (0, 0, 0) and flow.inbox(st, full=False)["new"], (light, full, badge)
    print("PASS 결과·소식·조용한 보고는 배지 0")

    # 답을 기다리는 글(칸 me) 하나 → 1
    st.msg_send("up", "넣을까요?", options=["네", "아니요"], wait=True)
    assert counts() == (1, 1, 1), counts()
    # 줄 없는 확인 카드 하나 더 → 2
    st.add_ask("perm", "파일 쓰기", "ls", "시험")
    assert counts() == (2, 2, 2), counts()
    full = flow.inbox(st)
    assert full["count"] == len(full["me"]) + len([x for x in full["me_more"] if x["kind"] in ("msg", "ask")])
    print("PASS 답 기다리는 글·확인 카드만 세고 셋이 같은 값")

    # 실시간 현황(livepush)의 askCount 도 같은 숫자: 따로 세지 않는다
    import livepush
    L = livepush.Live(store=st, path=tmp + "/live.json", post_fn=lambda *a: (200, ""), ready_fn=lambda: True)
    L.register("ab" * 32, "production", "x")   # 받을 Live Activity 가 있어야 상태를 만든다(12-17 점검)
    L.tick()
    assert livepush.me_count(st) == 2 and L.last_cs["askCount"] == 2, (livepush.me_count(st), L.last_cs)
    print("PASS 실시간 현황 askCount = inbox.count = 배지")

    # 멈춘 뒤처리 일은 me_more 에 보여도 숫자에는 안 듦
    assert flow.me_count([], [{"kind": "failed"}]) == 0
    assert flow.me_count([{"id": 1}], [{"kind": "msg"}, {"kind": "ask"}, {"kind": "failed"}]) == 3
    print("PASS 멈춘 뒤처리 일은 세지 않음")
