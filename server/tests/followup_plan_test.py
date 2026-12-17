#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-315 시험: 끝난 일에서 이어서 작업할 때 이전 완료 단계는 모두 체크('d')로 남고,
그 아래에 이어하기 새 단계(followup=N)가 따로 붙어 동작하는지 확인한다.
python3 tests/followup_plan_test.py"""
import json, os, sys, tempfile
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)

import store as store_mod
import worker as worker_mod

tmp = tempfile.mkdtemp(prefix="hubfuplan-")
st = store_mod.Store(os.path.join(tmp, "hub.db"))
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, indent=2)[:1500])
        raise SystemExit(1)
    ok_n += 1


# 1. 끝난 일 만들기 (1~3단계 모두 'd')
eid = st.add_entry("오늘 일정 알려 줘", "hub")
plan0 = [
    {"t": "시간표와 주간회의 확인", "who": "Claude", "s": "w"},
    {"t": "오늘 일정·할 일 정리", "who": "Claude", "s": "w"},
    {"t": "결과 파일 저장", "who": "Claude", "s": "w"},
]
jid = st.add_job(eid, "오늘 일정 알려 줘", "오늘 할 일 알려 주기", "작업실", plan0)
st.finish_job(jid, "정리했어요.", "_AI작업실/drafts/test.md", "요약: 정리했어요.")
j = st.job(jid)
check("처음 끝난 일은 3단계 모두 완료(d)", len(j["plan"]) == 3 and all(p["s"] == "d" for p in j["plan"]), j["plan"])

# 2. 이어하기 1차 (직접 followup): 이전 3단계는 'd' 유지, 아래에 followup=1 새 단계가 'w'로 붙음
plan1 = st.append_followup_plan(j, text="구글 캘린더와 메일도 직접 읽어 정리해 줘")
st.update_job(jid, status="queued", step=1, followup="구글 캘린더와 메일도 직접 읽어 정리해 줘", plan=plan1)
j = st.job(jid)
check("이어하기 1차 후 총 4단계", len(j["plan"]) == 4, j["plan"])
check("앞 3단계는 모두 체크(d) 그대로", all(p["s"] == "d" and not p.get("followup") for p in j["plan"][:3]), j["plan"])
check("4번째가 새 이어하기 단계(followup=1, s=w)", j["plan"][3]["followup"] == 1 and j["plan"][3]["s"] == "w" and "구글 캘린더" in j["plan"][3]["t"], j["plan"][3])

# 3. 대기 중 이어하기에 중복 호출해도 새 단계가 두 번 쌓이지 않음
plan1_dup = st.append_followup_plan(j, text="한 가지 더 확인해 줘")
check("대기 중 이어하기 중복 추가 방지", len(plan1_dup) == 4, plan1_dup)

# 4. _markers 와 _active_plan_base: 이어하기 진행 중 [단계 N]·[검토]가 앞 3단계를 건드리지 않음
st.update_job(jid, status="running", step=2, plan=[
    {"t": "시간표와 주간회의 확인", "who": "Claude", "s": "d"},
    {"t": "오늘 일정·할 일 정리", "who": "Claude", "s": "d"},
    {"t": "결과 파일 저장", "who": "Claude", "s": "d"},
    {"t": "캘린더·메일 직접 확인", "who": "Gemini", "s": "c", "followup": 1},
    {"t": "시간순 일정 다시 정리", "who": "Gemini", "s": "w", "followup": 1},
    {"t": "보고서 고쳐 저장", "who": "Gemini", "s": "w", "followup": 1},
])
w = object.__new__(worker_mod.Worker)
w.store = st
check("_active_plan_base 가 이어하기 시작 인덱스(3)를 찾음", w._active_plan_base(st.job(jid)["plan"]) == 3)
w._markers(jid, "[단계 2]")
p_mid = st.job(jid)["plan"]
check("[단계 2] 뒤에도 이전 3단계는 모두 체크(d) 유지", all(p["s"] == "d" for p in p_mid[:3]), p_mid)
check("[단계 2] 는 이어하기 단계 1=d, 2=c, 3=w 만 갱신", [p["s"] for p in p_mid[3:]] == ["d", "c", "w"], p_mid)
w._markers(jid, "[검토]")
p_rev = st.job(jid)["plan"]
check("[검토] 뒤에도 이전 3단계는 모두 체크(d), 이어하기 마지막 단계만 c", all(p["s"] == "d" for p in p_rev[:3]) and [p["s"] for p in p_rev[3:]] == ["d", "d", "c"], p_rev)

# 5. 이어하기 1차 완료 후 2차 이어하기 → followup=2 가 따로 붙음
st.finish_job(jid, "다시 정리했어요.", "_AI작업실/drafts/test.md", "요약: 다시 정리했어요.")
j2 = st.job(jid)
check("1차 이어하기 완료 뒤 6단계 모두 d", len(j2["plan"]) == 6 and all(p["s"] == "d" for p in j2["plan"]), j2["plan"])
plan2 = st.append_followup_plan(j2, text="표로도 정리해 줘")
st.update_job(jid, status="queued", step=1, followup="표로도 정리해 줘", plan=plan2)
j2 = st.job(jid)
check("2차 이어하기 단계는 followup=2, s=w 로 추가", len(j2["plan"]) == 7 and j2["plan"][-1]["followup"] == 2 and j2["plan"][-1]["s"] == "w", j2["plan"])
check("앞선 6단계(원래 3 + 1차 3)는 모두 d 유지", all(p["s"] == "d" for p in j2["plan"][:6]), j2["plan"])

# 6. 진행 중 이어하기 2차를 그만두면(carryon) 2차 미완료 단계만 깔끔히 제거
dropped = st.drop_pending_followup_plan(j2)
check("이어하기 취소 시 미완료 2차 단계만 떼어 6단계 d 로 복원", len(dropped) == 6 and all(p["s"] == "d" for p in dropped), dropped)

# 7. job_public 안전망: followup 이 있는데 plan 이 모두 'd' 로 남아 있으면 자동으로 이어하기 단계를 붙여 내려줌
st.update_job(jid, status="running", step=2, followup="제목만 짧게 바꿔 줘", plan=dropped)
pub = st.job_public(st.job(jid))
check("job_public 안전망이 모두 체크로 보이지 않게 이어하기 단계(c)를 붙임", len(pub["plan"]) == 7 and pub["plan"][-1]["followup"] == 2 and pub["plan"][-1]["s"] == "c", pub["plan"])

print("\n모두 통과: %d개" % ok_n)
