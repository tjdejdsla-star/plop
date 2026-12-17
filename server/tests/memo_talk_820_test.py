#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-820: 메모에 덧붙인 말과 plop 의 답이 입력창 옆 주고받기로 보이는지. 임시 폴더·가짜 AI 만 쓴다:  python3 tests/memo_talk_820_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="memo820-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}, "notify": {"quiet": ""}, "memo": {"rest_hours": 0}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, linkmemo, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
flow.ensure(st)
linkmemo.ensure(st)
linkmemo._FETCH_FN = lambda u: {"title": "", "excerpt": "", "source": ""}
linkmemo._YT_META_FN = lambda v: None
import memo  # noqa: E402

memo.ensure(st)


class W:
    def __init__(self):
        self.store = st
        self.wake = type("E", (), {"set": lambda s: None})()


w = W()
memo._S.update(store=st, worker=w)
ANS = {}


def fake(worker, store_, m, prompt, drop):
    fake.prompts.append(prompt)
    return json.dumps(ANS["now"], ensure_ascii=False), "시험"


fake.prompts = []
memo._ASK = fake
BASE = {"title": "도식 스킬", "gist": "도식 스킬을 소개한 글이에요.", "line": "계획서에 도식이 필요할 때만 써 보면 돼요", "project": None, "thread": None,
        "where": "회사 일", "cost": "5분쯤", "block": "없어요", "step": "도식 하나 그려 보기", "small": True, "safe": True, "needs": [], "fit": 30,
        "topic": "도식", "same": [], "date": None, "read": "all", "ask": "", "why": ""}

mid =linkmemo.save_memo(st, url="https://www.instagram.com/p/abc820/", title="instagram.com", summary="")["item"]["id"]
memo.ensure(st)
ANS["now"] = dict(BASE)
st.x("UPDATE memos SET state='reading' WHERE id=?", (mid,))
check("처음 읽기", memo.ponder(st, w, mid) is True)

print("1. 보내면 바로: 덧붙인 말 + 다시 보는 중")
res = memo.add_note(st, mid, "내가 도식화를 요구하면 이 스킬을 써 줄 수 있어?")
it = res["item"]
check("주고받기에 보낸 말이 바로 보임", it["talk"] and it["talk"][-1]["me"] == "내가 도식화를 요구하면 이 스킬을 써 줄 수 있어?" and it["talk"][-1]["re"] is None, it.get("talk"))
check("다시 보는 중 표시", it["talk_wait"] is True and it["talk_stuck"] is False, it)
check("덧붙인 말은 위 '함께 적은 말'에 섞이지 않음", "도식화를 요구" not in (it["say"] or ""), it["say"])
check("기록 줄에 who=me 표시(옛 화면은 그대로 기록에 보임)", it["log"][-1].get("who") == "me" and it["log"][-1]["text"].startswith("덧붙이셨어요"), it["log"][-1])
body1 = memo.row(st, mid)["body"]
check("메모에 한 번만 저장", body1.count("도식화를 요구") == 1, body1)

print("2. plop 이 다시 읽으면 답이 붙음")
ANS["now"] = dict(BASE, reply="네, 도식이 필요하다고 하면 이 스킬 방식으로 HTML 도식을 그려 드릴 수 있어요.")
check("다시 볼 것으로 잡힘", memo.next_job(st) == (mid, False), memo.next_job(st))
check("다시 읽기", memo.ponder(st, w, mid) is True)
check("지시문에 덧붙인 말과 reply 요청", "[덧붙인 말]" in fake.prompts[-1] and "도식화를 요구" in fake.prompts[-1] and "\"reply\"" in fake.prompts[-1])
it = memo.public(st, memo.row(st, mid))
check("답이 보낸 말 옆에", it["talk"][-1]["re"].startswith("네, 도식이 필요하다고"), it["talk"])
check("다시 보는 중 끝남", it["talk_wait"] is False, it)
check("다시 본 기록도 생각이 그대로여도 한 줄 갱신", it["log"][-1]["text"].startswith("다시 봤어요.") and "who" not in it["log"][-1], it["log"][-2:])
check("답 줄은 who=plop", it["log"][-2].get("who") == "plop", it["log"][-2:])
check("reply 는 생각(think)에 남기지 않음", "reply" not in json.loads(memo.row(st, mid)["think"]))
check("답한 말은 다음 지시문에 다시 묻지 않음", memo._unanswered(memo.row(st, mid)) == [])

print("3. AI 가 reply 를 안 줘도 답 한 줄")
memo.add_note(st, mid, "교육계획서에도 쓸 수 있을까")
ANS["now"] = dict(BASE)
memo.ponder(st, w, mid)
it = memo.public(st, memo.row(st, mid))
check("생각이 그대로면 그렇다고 답", it["talk"][-1]["re"] == "다시 봤는데 생각은 그대로예요. 계획서에 도식이 필요할 때만 써 보면 돼요", it["talk"][-1])

print("4. 못 읽으면 곧 다시 본다고")
memo.add_note(st, mid, "하나 더 물어볼게")
ANS["now"] = "엉뚱한 답"
check("못 읽음", memo.ponder(st, w, mid) is False)
it = memo.public(st, memo.row(st, mid))
check("여전히 다시 보는 중 + 막힘 표시", it["talk_wait"] is True and it["talk_stuck"] is True, it)

print("5. 읽는 사이 덧붙인 말이 오면 한 번 더 본다")
ANS["now"] = dict(BASE, reply="답이에요.")


def late(worker, store_, m, prompt, drop):
    st.x("UPDATE memos SET updated=? WHERE id=?", (time.time() + 1, mid))
    st.x("UPDATE memos SET redo=1 WHERE id=?", (mid,))
    return json.dumps(ANS["now"], ensure_ascii=False), "시험"


memo._ASK = late
memo.ponder(st, w, mid)
check("redo 가 남음", memo.row(st, mid)["redo"] == 1)
memo._ASK = fake

print("6. 옛 '덧붙이셨어요:' 줄도 주고받기로")
log = json.loads(memo.row(st, mid)["log"])
log.append({"at": time.time(), "text": "덧붙이셨어요: 옛날에 보낸 말"})
st.x("UPDATE memos SET log=?, redo=0 WHERE id=?", (json.dumps(log, ensure_ascii=False), mid))
it = memo.public(st, memo.row(st, mid))
check("옛 줄도 보낸 말로", it["talk"][-1]["me"] == "옛날에 보낸 말" and it["talk_wait"] is False, it["talk"])
check("주고받기는 최근 셋까지", len(it["talk"]) == 3, it["talk"])

print("7. (821) 구상 메모는 드는 품·해 본다면·적용 단추를 내지 않음")
th = dict(BASE, where="구상 · 내년 음악·국어 융합모임", cost="한 시간쯤", step="모임안 초안 쓰기")
st.x("UPDATE memos SET think=?, apply_plan=? WHERE id=?", (json.dumps(th, ensure_ascii=False), "모임안 초안 쓰기", mid))
it = memo.public(st, memo.row(st, mid))
check("구상이면 cost·step 비움", it["cost"] == "" and it["step"] == "" and it["apply_plan"] == "" and it["proposals"] == [], it)
th = dict(BASE, step="도식 하나 그려 보기")
st.x("UPDATE memos SET think=? WHERE id=?", (json.dumps(th, ensure_ascii=False), mid))
st.x("UPDATE memos SET program='', apply_plan='', proposals=? WHERE id=?",
     (json.dumps([{"program": "plop", "idea": "도식 하나 그려 보기."}, {"program": "책장", "idea": "소개글 모임 흐름 도식으로 정리"}], ensure_ascii=False), mid))
it = memo.public(st, memo.row(st, mid))
check("'다른 곳에 쓴다면'이 '해 본다면'을 되풀이하지 않음", [p["idea"] for p in it.get("proposals") or []] == ["소개글 모임 흐름 도식으로 정리"], it.get("proposals"))

print("\n모두 통과 (%d개)" % ok_n)
