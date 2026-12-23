#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-661 1단계 시험:
1) 비로컬 준비 후보가 있으면 roles.plan 맨 앞의 로컬 모델을 건너뛰고 구독 엔진을 우선 호출
2) 구독 엔진을 종량제 API(auth=key)보다 우선 호출
3) 모델 미지정 Gemini(agy) plan 에 by_role.plan(gemini-4-hydrogen-low) 및 effort=low 자동 지정
4) 로컬 모델 plan 타임아웃 단축(25초) 및 openai_compat 의 deadline 준수
5) prompts/plan.md 의 고정 규칙 상단·변동 맥락 하단 배치(프롬프트 캐시 친화)
"""
import json, os, socket, sys, tempfile, threading, time
from _tools import check
from http.server import BaseHTTPRequestHandler, HTTPServer

os.environ["PLOP_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="plopplanfast1-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["PLOP_DATA"] = tmp + "/data"
os.environ["PLOP_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, PLOP)

import config, route, store, worker
from engines.base import Req
from engines.openai_compat import OpenAICompat

cfg = {
    "owner": {"name": "시험", "about": ""},
    "cats": [{"name": "회원", "match": "회원|가계부"}],
    "local_only_cats": ["회원"],
    "engines": {
        "local": {"type": "openai", "base_url": "http://127.0.0.1:1234/v1", "model": "gemma-4-26b", "label": "Gemma"},
        "claude_api": {"type": "claude_code", "use_api_key": True},
        "claude": {"type": "claude_code"},
        "gemini": {"type": "agy"},
        "codex": {"type": "codex"},
    },
    "roles": {
        "plan": ["local", "claude_api", "claude:sonnet", "gemini", "codex"],
        "talk": ["claude:sonnet", "gemini"],
        "work": ["claude", "gemini"],
    },
}
with open(tmp + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump(cfg, f, ensure_ascii=False)
config.reload()

st = store.Store(tmp + "/data/plop.db")
w = worker.Worker(st, "http://127.0.0.1:8787")


class DummyRun:
    def __init__(self, ok=True, text=""):
        self._ok = ok
        self._text = text or json.dumps({"items": [{"title": "메모 정리하기", "raw": "회의 메모 정리해줘", "body": "회의 메모를 정리한다.", "plan": ["확인", "정리"]}]}, ensure_ascii=False)

    def kill(self):
        pass

    def events(self):
        yield {"t": "result", "ok": self._ok, "text": self._text, "usage": {}, "fail": None if self._ok else "other", "subtype": "", "stderr": ""}


class FakeEng:
    def __init__(self, name, typ, auth, models=None, ok=True):
        self.name = name
        self.type = typ
        self.auth = auth
        self.label = name
        self.conf = {}
        self._models = list(models or [])
        self._ok = ok
        self.reqs = []

    def available(self):
        return True

    def models(self):
        return list(self._models)

    def start(self, req):
        self.reqs.append(req)
        return DummyRun(ok=self._ok)


# 1. 비로컬 준비 후보가 있을 때 local 제외 및 구독 > API(key) 우선순위 확인
f_local = FakeEng("local", "openai", "local")
f_api = FakeEng("claude_api", "claude_code", "key")
f_gemini = FakeEng("gemini", "agy", "subscription", models=[])   # 비동기 로딩 전 빈 목록 상태 시뮬레이션
f_codex = FakeEng("codex", "codex", "subscription")

tried = []
w._candidates = lambda role, size=None, want=None, cat=None: (
    [(f_local, ""), (f_api, "sonnet"), (f_gemini, ""), (f_codex, "")],
    [],
    [(f_local, ""), (f_api, "sonnet"), (f_gemini, ""), (f_codex, "")],
)

orig_plan_one = w._plan_one


def spy_plan_one(eid, entry, eng, model):
    tried.append((eng.name, model))
    return orig_plan_one(eid, entry, eng, model)


w._plan_one = spy_plan_one

eid1 = st.add_entry("회의 메모 간단히 정리해줘", "web")
st.add_job(eid1, "회의 메모 간단히 정리해줘", "임시", "작업실", [], status="planning")
w._plan(eid1)

check("비로컬 준비 시 local 건너뛰고 구독 엔진(gemini)이 API(claude_api)보다 먼저 선택됨", [x[0] for x in tried] == ["gemini"])
check("Gemini plan 에 by_role.plan(gemini-4-hydrogen-low) 자동 지정됨(models 비어도 동작)",
      len(f_gemini.reqs) == 1 and f_gemini.reqs[0].model == "gemini-4-hydrogen-low")
check("plan 요청에 effort='low' 전달됨", len(f_gemini.reqs) == 1 and f_gemini.reqs[0].effort == "low")
check("local 은 호출되지 않음", len(f_local.reqs) == 0)

# 1-1. 맡긴 일이 어려워도 나누기는 가벼운 모델로 (fast5-1223: 일의 종류·난이도로 골라 Neon 이 30초씩 나누고 있었다)
f_all = FakeEng("gemini", "agy", "subscription", models=["gemini-4-hydrogen-low", "gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-xhigh", "gemini-4-argon-medium"])
both = [(f_all, ""), (f_codex, "")]
w._candidates = lambda role, size=None, want=None, cat=None: (both, [], both)
for text in ("결제 서버가 사람이 몰리면 느려져. 원인을 찾아서 구조를 새로 설계하고 고쳐줘", "요즘 나온 태블릿 다섯 개를 인터넷에서 찾아 견줘 줘"):
    eid = st.add_entry(text, "web")
    st.add_job(eid, text, "임시", "작업실", [], status="planning")
    w._plan(eid)
check("어려운 일·조사도 가벼운 모델로 나눈다", len(f_all.reqs) >= 2 and {r.model for r in f_all.reqs} == {"gemini-4-hydrogen-low"})
check("작은 일의 차례: 로컬은 빼고, 모델은 가벼운 것, 쉬는 AI 는 없음", [(e.name, m) for e, m in w.small()] == [("gemini", "gemini-4-hydrogen-low"), ("codex", "")])
w._candidates = lambda role, size=None, want=None, cat=None: ([(f_local, ""), (f_all, "gemini-4-neon-low")], [(f_codex, "")], [])
check("정해 둔 모델은 그대로", [(e.name, m) for e, m in w.small()] == [("gemini", "gemini-4-neon-low")])
w._candidates = lambda role, size=None, want=None, cat=None: ([(f_local, "")], [(f_codex, "")], [])
check("다른 AI 가 없으면 로컬이라도", [e.name for e, _ in w.small()] == ["local"])

# 2. Gemini 가 실패하면 Codex → 그다음 claude_api 순으로 시도(여전히 local 제외)
tried.clear()
f_gemini_fail = FakeEng("gemini", "agy", "subscription", models=["gemini-4-hydrogen-low", "gemini-4-neon-high"], ok=False)
f_codex_fail = FakeEng("codex", "codex", "subscription", ok=False)
f_api_ok = FakeEng("claude_api", "claude_code", "key", ok=True)
w._candidates = lambda role, size=None, want=None, cat=None: (
    [(f_local, ""), (f_api_ok, "sonnet"), (f_gemini_fail, ""), (f_codex_fail, "")],
    [],
    [(f_local, ""), (f_api_ok, "sonnet"), (f_gemini_fail, ""), (f_codex_fail, "")],
)
eid2 = st.add_entry("일정 정리해줘", "web")
st.add_job(eid2, "일정 정리해줘", "임시", "작업실", [], status="planning")
w._plan(eid2)
check("구독(gemini→codex) 모두 실패 시 API(claude_api)로 폴백하고 local 은 제외",
      [x[0] for x in tried] == ["gemini", "codex", "claude_api"])

# 3. route.model_for 가 agy plan 모델을 정확히 돌려주는지
check("route.model_for(agy, role='plan') → gemini-4-hydrogen-low",
      route.model_for(f_gemini_fail, None, role="plan") == "gemini-4-hydrogen-low")
check("models() 비어 있어도 role='plan' 이면 by_role 모델 반환",
      route.model_for(f_gemini, None, role="plan") == "gemini-4-hydrogen-low")

# 4. 로컬 모델 plan 타임아웃 25초 및 openai_compat deadline 준수 시험
check("기본 plan_local 타임아웃은 25초", worker.timeout("plan_local") == 25)
tried.clear()
f_local_only = FakeEng("local", "openai", "local", ok=True)
w._candidates = lambda role, size=None, want=None, cat=None: (
    [(f_local_only, "gemma-4-26b")],
    [(f_gemini, "")],
    [(f_local_only, "gemma-4-26b"), (f_gemini, "")],
)
eid3 = st.add_entry("회의 메모 간단히 정리해줘", "web")
st.add_job(eid3, "회의 메모 간단히 정리해줘", "임시", "작업실", [], status="planning")
w._plan(eid3)
check("비로컬이 모두 쿨다운일 때 로컬 fallback 은 25초 타임아웃 적용",
      len(f_local_only.reqs) == 1 and f_local_only.reqs[0].timeout == 25)


# 실제 느린 로컬 서버를 띄워 openai_compat 이 read_timeout=600 이 아닌 req.timeout=1.5초에 끊는지 검증
class SlowHandler(BaseHTTPRequestHandler):
    def do_POST(self):
        time.sleep(5)
        try:
            self.send_response(200)
            self.end_headers()
        except Exception:
            pass

    def log_message(self, *a):
        pass


srv = HTTPServer(("127.0.0.1", 0), SlowHandler)
port = srv.server_address[1]
t_srv = threading.Thread(target=srv.serve_forever, daemon=True)
t_srv.start()
try:
    oai = OpenAICompat("local", {"type": "openai", "base_url": f"http://127.0.0.1:{port}/v1", "model": "gemma-4-26b", "read_timeout": 600})
    t0 = time.time()
    res = None
    for ev in oai.start(Req("plan", "안녕", timeout=1.5, data_dir=tmp + "/data")).events():
        if ev["t"] == "result":
            res = ev
    elapsed = time.time() - t0
    check(f"openai_compat 이 req.timeout(1.5초)에 맞춰 즉시 종료({elapsed:.2f}초)", elapsed < 3.5 and res and not res["ok"] and res["fail"] == "timeout")
finally:
    srv.shutdown()

# 5. prompts/plan.md 캐시 친화 배치 검증 (고정 규칙 상단, 모든 변동 맥락 하단)
with open(os.path.join(PLOP, "prompts", "plan.md"), encoding="utf-8") as f:
    ptxt = f.read()

out_pos = ptxt.index("\n출력 형식\n")
ctx_pos = ptxt.index("\n[현재 맥락]\n")
check("출력 형식이 [현재 맥락] 보다 위에 위치", out_pos < ctx_pos)
for ph in ("{projects}", "{lines}", "{moves}", "{recent}", "{talk}", "{text}"):
    pos = ptxt.index(ph)
    check(f"변동 항목 {ph} 가 [현재 맥락] 하단에 위치", pos > ctx_pos)
static_ratio = ctx_pos / float(len(ptxt))
check(f"고정 앞부분(캐시 대상) 비율이 85% 이상({static_ratio * 100:.1f}%)", static_ratio >= 0.85)

print("\n모두 통과 (%d개)" % check.n)
