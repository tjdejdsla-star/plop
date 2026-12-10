#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 시험: 이어서 맡긴 일도 이번 차례 단계를 짜서 체크해 간다.
- 이어하기 차례가 한 줄뿐이면 AI 가 [이어 계획] a | b | c 로 단계를 짜고, plop 이 그 줄을 단계 목록으로 바꾼다.
- 앞 차례 단계(체크)는 그대로, [단계 N] 은 이번 차례 안에서 움직인다. 이미 여러 단계면 바꾸지 않는다.
python3 tests/followup_plan_1203_test.py  (임시 db, 진짜 plop 은 건드리지 않는다)"""
import os, sys, tempfile, json

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.environ.get("HUB_DIR") or os.path.dirname(HERE)
sys.path.insert(0, HUB)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print("     ", json.dumps(show, ensure_ascii=False)[:800])
        raise SystemExit(1)
    ok_n += 1


import store as storem
storem.Store._recover = lambda self: None
d = tempfile.mkdtemp(prefix="fuplan-")
st = storem.Store(os.path.join(d, "hub.db"))
import worker as wm
import outgate

W = wm.Worker.__new__(wm.Worker)   # 일꾼을 띄우지 않고 고리만 시험
W.store = st
W._plan_log = lambda *a, **k: None

first = [{"t": t, "who": "Claude", "s": "d"} for t in ("핵심 기능 정리하기", "조절 규칙 정하기", "화면 구성 짜기", "기획안 문서 저장")]
jid = st.add_job(None, "홈 조명 자동 조절 앱 기획해 줘", "홈 조명 자동 조절 앱 기획하기", "작업실", first, status="done")
j = dict(st.job(jid), plan=first)
plan = st.append_followup_plan(j, text="위에서 정리한 기획·설계 그대로 이제 실제로 만들어 줘")
check("이어하기 차례는 한 줄로 시작", len(plan) == 5 and plan[-1].get("followup") == 1, plan)
plan[-1]["s"] = "c"
plan[-1]["model"] = "opus"
st.update_job(jid, plan=plan, status="running")
base = W._active_plan_base(plan)
check("한 줄뿐이면 단계를 짜 달라고 함", W._fu_needs_plan(plan[base:]))
check("단계 짜기 말에 [이어 계획] 꼴이 들어 있음", "[이어 계획]" in W.FU_PLAN_ASK and "[단계 N]" in W.FU_PLAN_ASK)

W._markers(jid, "좋아요. 시작할게요.\n[이어 계획] 앱 틀 만들기 | 조절 규칙 넣기 | 화면 짓기 | 빌드하고 시험\n[단계 1]\n틀을 만들고 있어요.")
p2 = st.job(jid)["plan"]
check("앞 차례 4단계는 체크 그대로", [x["s"] for x in p2[:4]] == ["d"] * 4, p2)
check("이번 차례가 4단계로 바뀜", [x["t"] for x in p2[4:]] == ["앱 틀 만들기", "조절 규칙 넣기", "화면 짓기", "빌드하고 시험"], p2)
check("이번 차례 단계는 모두 followup 1", all(x.get("followup") == 1 for x in p2[4:]), p2)
check("모델 표시는 이어받음", all(x.get("model") == "opus" for x in p2[4:]), p2)
check("첫 단계가 지금 단계", [x["s"] for x in p2[4:]] == ["c", "w", "w", "w"], p2)

W._markers(jid, "[단계 3]")
p3 = st.job(jid)["plan"]
check("[단계 3] 은 이번 차례 안에서 움직임", [x["s"] for x in p3] == ["d"] * 4 + ["d", "d", "c", "w"], p3)

W._markers(jid, "[이어 계획] 다른 | 계획")
p4 = st.job(jid)["plan"]
check("이미 단계가 여럿이면 다시 바꾸지 않음", [x["t"] for x in p4[4:]] == ["앱 틀 만들기", "조절 규칙 넣기", "화면 짓기", "빌드하고 시험"], p4)

# 두 번째 이어하기도 같은 방식
j2 = dict(st.job(jid))
for x in j2["plan"]:
    x["s"] = "d"
plan5 = st.append_followup_plan(j2, text="버튼 색만 바꿔 줘")
st.update_job(jid, plan=plan5)
W._markers(jid, "[이어 계획] 색 바꾸기 | 다시 빌드")
p5 = st.job(jid)["plan"]
check("두 번째 이어하기는 followup 2 로 따로", [x.get("followup") for x in p5[-2:]] == [2, 2] and len(p5) == 10, p5)

check("한 단계만 적으면 바꾸지 않음", W._fu_plan(jid, "[이어 계획] 하나") is False)
check("사람에게 한 말에서 [이어 계획] 줄은 빠짐",
      "[이어 계획]" not in outgate.last_words("[이어 계획] a | b\n다 했어요.\n요약: 됨"))
print("모두 통과 %d" % ok_n)
