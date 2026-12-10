#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-316 시험: 일 상세 단계 목록(plan)에 모델 이름·노력 정도가 채워지고,
정보가 없는 단계는 비어 있어 점으로 폴백할 수 있는지 확인한다.
HUB_RAM_GATE=0 python3 tests/step_meta_test.py"""
import json, os, sys, tempfile

os.environ["HUB_RAM_GATE"] = "0"
os.environ["HUB_REPORT_GATE"] = "0"

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)

import store as store_mod
import worker as worker_mod

tmp = tempfile.mkdtemp(prefix="hub316-")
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


# 1. 보통 일: plan 에 model/effort 가 없어도 pick 에 있으면 job_public 이 같은 AI 단계에 채워 내려줌
eid = st.add_entry("화면 고쳐 줘", "hub")
plan0 = [
    {"t": "어긋나는 원인 찾기", "who": "Gemini", "s": "d"},
    {"t": "프로젝트 연결 고치기", "who": "Gemini", "s": "d"},
    {"t": "표시 맞는지 확인", "who": "Gemini", "s": "c"},
]
jid = st.add_job(eid, "화면 고쳐 줘", "프로젝트 작업중 표시 어긋남 고치기", "작업실", plan0, status="running")
st.update_job(jid, quiet=True, pick={
    "engine": "gemini", "label": "Gemini", "why": "코드 일이라 Gemini에게 맡겼어요.",
    "model": "gemini-4-neon-high", "model_label": "Neon",
    "effort": "high", "effort_label": "높음", "effort_step": 3, "effort_of": 4,
})
pub = st.job_public(st.job(jid))
check("보통 일 단계마다 model_label·effort_label 채워짐",
      all(p.get("model_label") == "Neon" and p.get("effort_label") == "높음" for p in pub["plan"]),
      pub["plan"])

# 2. 이어하기에서 이전 단계(Claude Opus 높음)와 새 단계(Gemini Neon 보통)가 섞여도 이전 단계 모델·노력 유지
plan_mix = [
    {"t": "1차 원인 찾기", "who": "Claude", "s": "d", "model": "opus", "model_label": "Opus", "effort": "high", "effort_label": "높음"},
    {"t": "2차 이어서 고치기", "who": "Gemini", "s": "c", "followup": 1},
]
st.update_job(jid, quiet=True, plan=plan_mix, pick={
    "engine": "gemini", "label": "Gemini", "why": "이어하기",
    "model": "gemini-4-neon-medium", "model_label": "Neon",
    "effort": "medium", "effort_label": "보통",
})
pub_mix = st.job_public(st.job(jid))
check("이전 완료 단계는 원래 모델·노력(Opus · 높음) 유지",
      pub_mix["plan"][0].get("model_label") == "Opus" and pub_mix["plan"][0].get("effort_label") == "높음",
      pub_mix["plan"])
check("새 이어하기 단계는 현재 모델·노력(Neon · 보통) 채워짐",
      pub_mix["plan"][1].get("model_label") == "Neon" and pub_mix["plan"][1].get("effort_label") == "보통",
      pub_mix["plan"])

# 3. 다른 AI 의 이전 단계에 자체 모델 정보가 없으면 현재 pick 의 다른 AI 모델을 잘못 덮어쓰지 않음
plan_other = [
    {"t": "앞선 Claude 단계", "who": "Claude", "s": "d"},
    {"t": "넘겨받은 Gemini 단계", "who": "Gemini", "s": "c"},
]
st.update_job(jid, quiet=True, plan=plan_other)
pub_other = st.job_public(st.job(jid))
check("다른 AI 단계에는 현재 AI 모델을 덮어쓰지 않음(점 폴백)",
      "model_label" not in pub_other["plan"][0] and pub_other["plan"][1].get("model_label") == "Neon",
      pub_other["plan"])

# 4. 모델·노력 정보가 전혀 없는 일은 단계에 model_label/effort_label 이 비어 점 폴백 유지
jid_nometa = st.add_job(eid, "간단한 일", "간단한 일", "작업실",
                        [{"t": "확인하기", "who": "Gemini", "s": "c"}], status="running")
st.update_job(jid_nometa, quiet=True, pick={"engine": "gemini", "label": "Gemini", "why": "기본"})
pub_nometa = st.job_public(st.job(jid_nometa))
check("모델·노력 없는 일은 단계 메타 비어 점 폴백 유지",
      not pub_nometa["plan"][0].get("model_label") and not pub_nometa["plan"][0].get("effort_label"),
      pub_nometa["plan"])

# 5. 1미션+1검토 프로젝트: 미션 단계에는 kid.pick 의 모델·노력이 채워지고 검토 단계는 자체 정보 유지
pid = st.add_job(eid, "큰 일", "검토 붙은 일", "작업실", [], status="running", kind="project")
m1 = st.add_job(eid, "본 작업", "본 작업", "작업실",
                [{"t": "자료 읽기", "who": "Claude", "s": "d"}, {"t": "고치기", "who": "Claude", "s": "c"}],
                status="running", kind="mission", parent=pid)
st.update_job(m1, quiet=True, pick={
    "engine": "claude", "label": "Claude", "why": "코드",
    "model": "opus", "model_label": "Opus", "effort": "high", "effort_label": "높음",
})
rv = st.add_job(eid, "큰 일", "다른 AI 의 검토", "작업실",
                [{"t": "검토", "who": "Gemini", "s": "w"}],
                status="queued", kind="review", parent=pid, after=[m1])
st.update_job(rv, quiet=True, pick={
    "engine": "gemini", "label": "Gemini", "why": "검토",
    "model": "gemini-4-argon-medium", "model_label": "Argon", "effort": "medium", "effort_label": "보통",
})
pub_p = st.job_public(st.job(pid))
check("1미션+검토 프로젝트: 앞 2단계 Opus·높음, 검토 단계 Argon·보통",
      len(pub_p["plan"]) == 3
      and pub_p["plan"][0].get("model_label") == "Opus" and pub_p["plan"][0].get("effort_label") == "높음"
      and pub_p["plan"][1].get("model_label") == "Opus" and pub_p["plan"][1].get("effort_label") == "높음"
      and pub_p["plan"][2].get("model_label") == "Argon" and pub_p["plan"][2].get("effort_label") == "보통",
      pub_p["plan"])

# 6. Worker._stamp_step_meta 가 노력 없는 모델(Haiku)로 바꿀 때 이전 effort 를 깔끔히 지움
stamped = worker_mod.Worker._stamp_step_meta(
    {"t": "확인", "who": "Claude", "s": "w", "model": "opus", "model_label": "Opus", "effort": "xhigh", "effort_label": "아주 높음"},
    {"engine": "claude", "label": "Claude", "model": "haiku", "model_label": "Haiku"},
)
check("노력 없는 모델로 바뀌면 이전 effort 필드를 제거",
      stamped.get("model_label") == "Haiku" and "effort" not in stamped and "effort_label" not in stamped,
      stamped)

print("\n모두 통과: %d개" % ok_n)
