#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""일 799: "알아볼게요" 뒤의 상태를 화면이 가를 수 있게 서버가 주는가. 임시 DB 로만. python3 tests/talkstate_799_test.py"""
import os, sys, tempfile, time

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
import store as S
import dispatch as D

path = os.path.join(tempfile.mkdtemp(prefix="hub799-"), "hub.db")
st = S.Store(path)
D.ensure(st)


def check(name, cond):
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)


tid = D.new_thread(st, "대화 줄", "plop")
ids = []
for k, (who, text, done) in enumerate([("me", "물음", True), ("hub", "알아볼게요.", False), ("me", "또 물음", True), ("hub", "다 알아봤어요.", True)]):
    ids.append(st.add_talk(who, text, done=done))
    D.attach(st, "talk", ids[-1], tid, at=time.time() + k * 0.01)


def rows():
    return {i["id"]: i for i in D.thread_items(st, tid) if i["kind"] == "talk"}


check("쓰는 중: done 이 거짓이고 멈춤 표시 없음", rows()[ids[1]]["done"] is False and "failed" not in rows()[ids[1]])
st._recover()   # 서버가 다시 켜지면 쓰던 답은 거기서 끊긴다
got = rows()
check("끊긴 답: 글은 그대로 두고 failed", got[ids[1]]["text"] == "알아볼게요." and got[ids[1]]["done"] and got[ids[1]].get("failed") is True)
check("끝난 답과 내 말에는 failed 가 없다", all("failed" not in got[i] for i in (ids[0], ids[2], ids[3])))
print("모두 통과")
