#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-450: roles.plan 에서 로컬 모델(Gemma 등)은 간단한 정리용만 맡고 복잡한 작업 계획은 건너뛰는지 시험."""
import json, os, sys, tempfile, time

os.environ["HUB_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubplanlocal-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["HUB_DATA"] = tmp + "/data"
os.environ["HUB_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, HUB)

import config, store, worker, engines

cfg = {
    "owner": {"name": "시험", "about": ""},
    "cats": [{"name": "회원", "match": "회원|가계부"}],
    "local_only_cats": ["회원"],
    "engines": {
        "claude": {"type": "claude_code"},
        "gemini": {"type": "agy"},
        "local": {"type": "openai", "base_url": "http://127.0.0.1:1234/v1", "model": "gemma-3-27b", "label": "Gemma"},
    },
    "roles": {
        "plan": ["claude", "gemini", "local"],
        "talk": ["claude", "gemini", "local"],
        "work": ["claude", "gemini"],
    },
}
with open(tmp + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump(cfg, f, ensure_ascii=False)
config.reload()

st = store.Store(tmp + "/data/hub.db")
w = worker.Worker(st, "http://127.0.0.1:8787")

ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


# 1. _plan_local_ok 판정 시험
ok, why = w._plan_local_ok({"text": "회의 메모 간단히 정리해줘"})
check("간단한 정리 요청은 로컬 계획 허용", ok and why == "")

ok, why = w._plan_local_ok({"text": "보고서 초안 써줘"})
check("짧은 글쓰기 요청은 로컬 계획 허용", ok)

ok, why = w._plan_local_ok({"text": "서버 코드에서 메모리 누수 원인 찾아서 고쳐줘"})
check("코드 수정 요청은 로컬 계획 차단: " + why, (not ok) and "code" in why)

ok, why = w._plan_local_ok({"text": "새 앱 아키텍처 설계하고 로드맵 짜줘"})
check("설계·기획 요청은 로컬 계획 차단: " + why, (not ok) and "think" in why)

ok, why = w._plan_local_ok({"text": "최신 AI 동향 조사해서 비교해줘"})
check("웹 조사 요청은 로컬 계획 차단: " + why, (not ok) and "research" in why)

ok, why = w._plan_local_ok({"text": "이 사진 보고 정리해줘\n\n[첨부]\n- 사진: /tmp/a.png"})
check("첨부 포함 요청은 로컬 계획 차단: " + why, (not ok) and "첨부" in why)

ok, why = w._plan_local_ok({"text": "운영 서버 배포 설정 바꿔줘"})
check("위험/코드 요청은 로컬 계획 차단: " + why, not ok)

ok, why = w._plan_local_ok({"text": "가" * 200})
check("긴 요청은 로컬 계획 차단: " + why, (not ok) and "긴 요청" in why)

ok, why = w._plan_local_ok({"text": "첫째 줄\n둘째 줄\n셋째 줄\n넷째 줄"})
check("여러 줄 요청은 로컬 계획 차단: " + why, (not ok) and "긴 요청" in why)

ok, why = w._plan_local_ok({"text": "이 일은 나눠서 해 줘"})
check("미션 나누기 요청은 로컬 계획 차단: " + why, (not ok) and "나누기" in why)

ok, why = w._plan_local_ok({"text": "회원 코드 활동 기록 정리해줘"}, local_only=True)
check("local_only_cats 분류는 예외로 로컬 계획 허용", ok)


# 2. 두 유료 AI가 모두 쿨다운일 때 _plan 흐름 시험
class FakeEng:
    def __init__(self, name, auth):
        self.name = name
        self.auth = auth
        self.label = name

    def available(self):
        return True


fake_claude = FakeEng("claude", "subscription")
fake_gemini = FakeEng("gemini", "subscription")
fake_local = FakeEng("local", "local")
called = []

w._candidates = lambda role, size=None, want=None, cat=None: (
    [(fake_local, "gemma-3-27b")],
    [(fake_claude, "sonnet"), (fake_gemini, "")],
    [(fake_claude, "sonnet"), (fake_gemini, ""), (fake_local, "gemma-3-27b")],
)


def fake_plan_one(eid, entry, eng, model):
    called.append((eid, eng.name))
    return True


w._plan_one = fake_plan_one

eid_complex = st.add_entry("서버 코드 버그 찾아서 고쳐줘", "web")
w._plan(eid_complex)
check("유료 AI 모두 한도일 때 복잡한 작업 계획은 로컬 Gemma 호출 안 함", called == [])

eid_simple = st.add_entry("오늘 할 일 간단히 정리해줘", "web")
w._plan(eid_simple)
check("유료 AI 모두 한도일 때 간단한 정리 요청은 로컬 Gemma 호출 허용", called == [(eid_simple, "local")])

called.clear()
eid_fix = st.add_entry("버튼 위치만 조금 옮겨줘", "web")
st.add_job(eid_fix, "버튼 위치만 조금 옮겨줘", "버튼 옮기기", "작업실", [], body=worker.PLOPFIX_TAG + "버튼 위치만 조금 옮겨줘")
w._plan(eid_fix)
check("플롭 고치기 작업이 붙은 요청은 로컬 Gemma 호출 안 함", called == [])

called.clear()
eid_local_only = st.add_entry("회원 코드 과제 피드백 정리해줘", "web")
w._plan(eid_local_only)
check("local_only_cats 분류는 로컬 Gemma 호출 허용", called == [(eid_local_only, "local")])

print("\n모두 통과 (%d개)" % ok_n)
