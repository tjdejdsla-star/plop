#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""brain-1210: plop 을 내 에이전트의 머리로(OpenAI 호환 /v1). 가짜 AI·가짜 요청만:  python3 tests/brain_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="brain1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json")
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import brain, store  # noqa: E402

st = store.Store(T + "/data/hub.db")

print("[말 모으기]")
sysm, prompt = brain.build([{"role": "system", "content": "너는 비서"}, {"role": "user", "content": "안녕"},
                            {"role": "assistant", "content": "네"}, {"role": "user", "content": [{"type": "text", "text": "내일 일정"}]}])
check("system 은 따로", sysm == "너는 비서")
check("앞 대화와 이번 말", "앞 대화:\n[상대] 안녕\n[나] 네" in prompt and prompt.endswith("이번 말:\n내일 일정"), prompt)
try:
    brain.build([{"role": "system", "content": "x"}])
    check("사용자 말이 없으면 오류", False)
except ValueError:
    check("사용자 말이 없으면 오류", True)

print("[무게]")
check("짧으면 가볍게", brain.weight({}, 300) == "light")
check("노력 high 면 깊게", brain.weight({"reasoning_effort": "high"}, 300) == "deep")
check("2만 자 넘으면 깊게", brain.weight({}, 25000) == "deep")
check("노력 none 은 가볍게", brain.weight({"reasoning_effort": "none"}, 5000) == "light")
check("보통", brain.weight({}, 5000) == "normal")
check("모델 이름으로 고르기", brain.weight({"model": "plop-deep"}, 10) == "deep" and brain.weight({"model": "plop-light"}, 99999) == "light")

print("[JSON]")
check("response_format", brain.wants_json({"response_format": {"type": "json_object"}}, "", ""))
check("지시 속 'JSON 스키마'", brain.wants_json({}, "다음 JSON 스키마에 맞는 JSON 객체 하나만 출력한다", ""))
check("보통 말은 아님", not brain.wants_json({}, "너는 비서", "안녕"))
check("JSON 만 꺼냄", brain._json_only("네, 여기요 ```json\n{\"a\": [1]}\n``` 끝") == '{"a": [1]}')

print("[한 번 답하기]")
seen = []
brain.think = lambda system, prompt, w, timeout=600: (seen.append((system, prompt, w)) or ('좋아요 {"events": []}', "claude"))
out = brain.complete({"model": "google/gemma-4-26b-a4b", "messages": [{"role": "system", "content": "다음 JSON 스키마에 맞는 JSON 객체 하나만 출력한다"},
                                                                   {"role": "user", "content": "자료"}], "max_tokens": 8000}, "classroom-meeting", st)
check("OpenAI 모양", out["object"] == "chat.completion" and out["choices"][0]["message"]["role"] == "assistant", out)
check("JSON 을 바라면 JSON 만", out["choices"][0]["message"]["content"] == '{"events": []}', out)
check("usage 칸이 있음(부르는 쪽이 토큰을 찍음)", all(k in out["usage"] for k in ("prompt_tokens", "completion_tokens")))
check("요청한 모델 이름 그대로 돌려줌", out["model"] == "google/gemma-4-26b-a4b")
check("JSON 지시를 덧붙임", "JSON 객체 하나만, 앞뒤 설명" in seen[-1][0])
out = brain.complete({"messages": [{"role": "user", "content": "안녕"}], "max_tokens": 300}, "classroom-chat", st)
check("짧은 한도면 짧게 답하라고", "짧게(300 토큰" in seen[-1][0] and out["choices"][0]["message"]["content"].startswith("좋아요"), seen[-1])
cl = brain.clients(st)
check("부른 에이전트 기록", {c["who"] for c in cl} == {"classroom-meeting", "classroom-chat"} and all(c["calls"] == 1 for c in cl), cl)


def boom(*a, **k):
    raise RuntimeError("AI 가 답하지 못했어요(claude:limit)")


brain.think = boom
try:
    brain.complete({"messages": [{"role": "user", "content": "x"}]}, "classroom-chat", st)
    check("AI 실패는 RuntimeError", False)
except RuntimeError:
    check("AI 실패는 RuntimeError", True)
c = next(x for x in brain.clients(st) if x["who"] == "classroom-chat")
check("실패 횟수 기록", c["calls"] == 2 and c["fails"] == 1, c)

print("[주소]")


class Bad(Exception):
    def __init__(self, code, msg):
        super().__init__(msg)
        self.code = code


class Srv:
    STORE, Bad, ROUTES = st, Bad, []


brain.install(Srv)
routes = {(p, m): f for p, m, f in Srv.ROUTES}


class H:
    def __init__(self, ip="127.0.0.1", tunnel=False, body=None, headers=None):
        self.client_address = (ip, 1)
        self._t, self._b = tunnel, body or {}
        self.headers = headers or {}

    def via_tunnel(self):
        return self._t

    def body(self, limit=0):
        return self._b


ms = routes[("/v1/models", "GET")](H(), {})
check("모델 목록에 plop", "plop" in [m["id"] for m in ms["data"]])
for bad_h, why in ((H(tunnel=True), "터널"), (H(ip="10.0.0.5"), "다른 기기")):
    try:
        routes[("/v1/models", "GET")](bad_h, {})
        check("%s 로 온 부름은 거절" % why, False)
    except Bad as e:
        check("%s 로 온 부름은 거절" % why, e.code == 401)
brain.think = lambda system, prompt, w, timeout=600: ("네", "gemini")
r = routes[("/v1/chat/completions", "POST")](H(body={"messages": [{"role": "user", "content": "x"}]}, headers={"X-LLM-Client": "classroom-plan"}), {})
check("부른 쪽 이름은 X-LLM-Client", r["plop"]["engine"] == "gemini" and any(c["who"] == "classroom-plan" for c in brain.clients(st)))
try:
    routes[("/v1/chat/completions", "POST")](H(body={"stream": True, "messages": [{"role": "user", "content": "x"}]}), {})
    check("stream 은 거절", False)
except Bad as e:
    check("stream 은 거절", e.code == 400)
json.dump({"brain": {"off": True}}, open(T + "/data/config.json", "w"))
config.reload()
try:
    routes[("/v1/models", "GET")](H(), {})
    check("끄면 503", False)
except Bad as e:
    check("끄면 503", e.code == 503)
print("모두 %d개 통과" % ok_n)
