# -*- coding: utf-8 -*-
"""plop 을 내 에이전트의 머리로 (brain-1210, 2026-12-10 사용자 "로컬 LLM 에이전트가 하는 모든 일을 plop 이 하게, 기존 로컬 기능은 꺼 놓고.
옮기면서 plop 이 더 잘하게. plop 원래 기능이라기보다 사용자에 맞춰 에이전트화해 주는 유닛·덧붙이는 기능 느낌으로").

사용자가 이미 가진 작은 에이전트(스크립트·봇)는 대개 로컬 모델(LM Studio·Ollama 등)을 OpenAI 호환 주소로 부른다.
그 주소만 plop 으로 바꾸면(http://127.0.0.1:8787/v1) 코드를 고치지 않고 plop 의 AI(Claude·Gemini, 일에 맞는 모델)가 대신 생각한다.

  GET  /v1/models              에이전트가 '모델이 올라와 있나' 볼 때. plop · plop-light · plop-deep 과 config brain.alias 의 이름
  POST /v1/chat/completions    messages·max_tokens·temperature·reasoning_effort·response_format 을 받아 한 번에 답(스트리밍 없음)

고르는 법(더 잘하게): 생각 노력·글 길이·JSON 요청으로 무게를 정한다.
  light  짧은 글·노력 none/low      → plan 순서(Claude Sonnet 먼저), 노력 low
  normal 그 밖                      → Claude Sonnet, 노력 medium
  deep   노력 high 이거나 글 2만 자 넘음 → Claude Opus, 노력 high
  모델 이름이 plop-light·plop-deep 이면 그 무게로. 로컬 엔진(local)은 쓰지 않는다(로컬 모델을 대신하려는 것이라).
JSON 을 바라면(response_format, 또는 '스키마에 맞는 JSON' 지시) 답에서 JSON 객체만 꺼내 돌려준다.

누가: 이 Mac 안에서 온 부름만 받는다(터널로 온 것은 거절). 부른 쪽 이름은 X-LLM-Client 머리(없으면 User-Agent)로 적어
GET /addons 의 brains 에 보인다(state.brains, addons.py 가 함께 내보냄). 한꺼번에 둘까지만 돌리고 나머지는 기다린다(램).
끄기: config brain {"off": true}.
"""
from __future__ import annotations

import json, re, sys, threading, time

import config

MODELS = ("plop", "plop-light", "plop-deep")
MAX_PROMPT = 400000
_sem = threading.BoundedSemaphore(2)
_lock = threading.Lock()
_S = {"store": None}


def conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("brain")


def model_ids():
    return list(MODELS) + [str(x) for x in (conf().get("alias") or []) if isinstance(x, str)]


def weight(body, text_len):
    m = str(body.get("model") or "")
    if m.endswith("-light"):
        return "light"
    if m.endswith("-deep"):
        return "deep"
    eff = str(body.get("reasoning_effort") or "").lower()
    if eff == "high" or text_len > 20000:
        return "deep"
    if eff in ("none", "minimal", "low") or text_len < 1500:
        return "light"
    return "normal"


PLAN = {"light": ("sonnet", "low"), "normal": ("sonnet", "medium"), "deep": ("opus", "high")}


def _text(content):
    if isinstance(content, str):
        return content
    if isinstance(content, list):   # [{"type":"text","text":...}] 꼴
        return "\n".join(str(x.get("text") or "") for x in content if isinstance(x, dict))
    return ""


def build(messages):
    """(system, prompt). 마지막 사용자 말 앞의 주고받음은 '앞 대화'로 붙인다."""
    sys_parts, turns = [], []
    for m in messages or []:
        if not isinstance(m, dict):
            continue
        role, t = m.get("role"), _text(m.get("content")).strip()
        if not t:
            continue
        if role in ("system", "developer"):
            sys_parts.append(t)
        else:
            turns.append(("나" if role == "assistant" else "상대", t))
    if not turns:
        raise ValueError("messages 에 사용자 말이 없어요")
    last = turns[-1][1]
    before = turns[:-1]
    prompt = ""
    if before:
        prompt += "앞 대화:\n" + "\n".join("[%s] %s" % (who, t) for who, t in before) + "\n\n이번 말:\n"
    prompt += last
    return "\n\n".join(sys_parts), prompt


def wants_json(body, system, prompt):
    rf = body.get("response_format") or {}
    if isinstance(rf, dict) and rf.get("type") in ("json_object", "json_schema"):
        return True
    return bool(re.search(r"JSON\s*(스키마|schema|객체 하나|object)", system + "\n" + prompt[-2000:], re.I))


def _json_only(text):
    s = str(text or "").strip()
    s = re.sub(r"^```(?:json)?\s*|\s*```$", "", s)
    i, j = s.find("{"), s.rfind("}")
    if i >= 0 and j > i:
        try:
            json.loads(s[i:j + 1])
            return s[i:j + 1]
        except ValueError:
            pass
    return s


def think(system, prompt, w, timeout=600):
    """(답, 엔진 이름). plan 순서에서 로컬을 빼고, Claude 는 무게에 맞는 모델·노력으로."""
    import engines
    from engines.base import Req
    import os
    model, effort = PLAN[w]
    here = os.path.dirname(os.path.abspath(__file__))
    why = []
    for e, m in engines.chain("plan"):
        if e.auth == "local" or not e.available():
            continue
        claude = e.type == "claude_code"
        req = Req("plan", prompt, system=system, model=model if claude else m, tools="none", timeout=timeout,
                  data_dir=config.DATA, here=here, light=True, effort=effort if claude else "")
        res = None
        try:
            for ev in e.start(req).events():
                if ev.get("t") == "result":
                    res = ev
        except Exception as ex:
            why.append("%s:%s" % (e.name, type(ex).__name__))
            continue
        if res and res.get("ok") and str(res.get("text") or "").strip():
            return res["text"], e.name
        why.append("%s:%s" % (e.name, (res or {}).get("fail") or "빈 답"))
    raise RuntimeError("AI 가 답하지 못했어요(%s)" % ", ".join(why)[:200])


def _note(store, who, w, eng, ok, sec):
    if not store:
        return
    with _lock:
        d = dict(store.get("brain_clients", None) or {})
        c = dict(d.get(who) or {"calls": 0, "fails": 0})
        c.update(last=time.time(), weight=w, engine=eng, sec=round(sec, 1))
        c["calls"] = int(c.get("calls") or 0) + 1
        if not ok:
            c["fails"] = int(c.get("fails") or 0) + 1
        d[who] = c
        store.set("brain_clients", dict(sorted(d.items(), key=lambda kv: -float(kv[1].get("last") or 0))[:20]))


def complete(body, who="agent", store=None):
    """chat.completions 한 번. OpenAI 응답 모양 dict."""
    system, prompt = build(body.get("messages"))
    if len(system) + len(prompt) > MAX_PROMPT:
        raise ValueError("글이 너무 길어요")
    w = weight(body, len(system) + len(prompt))
    js = wants_json(body, system, prompt)
    if js:
        system += "\n\n답은 JSON 객체 하나만, 앞뒤 설명·코드 울타리 없이 낸다."
    if body.get("max_tokens") and not js:
        system += "\n\n답은 짧게(%d 토큰 안쪽)." % int(body["max_tokens"]) if int(body["max_tokens"]) < 1500 else ""
    t0 = time.time()
    eng, ok = "", False
    with _sem:
        try:
            text, eng = think(system, prompt, w)
            ok = True
        finally:
            _note(store, who, w, eng, ok, time.time() - t0)
    if js:
        text = _json_only(text)
    pt, ct = (len(system) + len(prompt)) // 3, len(text) // 3   # 어림 토큰(부르는 쪽 기록용)
    return {"id": "plop-%d" % int(t0 * 1000), "object": "chat.completion", "created": int(t0), "model": str(body.get("model") or "plop"),
            "choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": pt, "completion_tokens": ct, "total_tokens": pt + ct}, "plop": {"weight": w, "engine": eng}}


def clients(store):
    d = (store.get("brain_clients", None) or {}) if store else {}
    return [{"who": k, **{x: v.get(x) for x in ("last", "calls", "fails", "weight", "engine", "sec")}} for k, v in d.items()]


def install(srv):
    store = srv.STORE
    _S["store"] = store
    Bad = srv.Bad

    def guard(h):
        if conf().get("off"):
            raise Bad(503, "plop 머리 빌려주기가 꺼져 있어요.")
        if h.via_tunnel() or h.client_address[0] not in ("127.0.0.1", "::1"):
            raise Bad(401, "이 Mac 안에서만 쓸 수 있어요.")

    def who_of(h):
        w = h.headers.get("X-LLM-Client") or h.headers.get("User-Agent") or "agent"
        return re.sub(r"[^\w\-. ]", "", str(w))[:40].strip("-. ") or "agent"

    def r_models(h, qs):
        guard(h)
        return {"object": "list", "data": [{"id": m, "object": "model", "owned_by": "plop"} for m in model_ids()]}

    def r_chat(h, qs):
        guard(h)
        d = h.body(limit=3000000)
        if d.get("stream"):
            raise Bad(400, "stream 은 아직 안 돼요.")
        try:
            return complete(d, who_of(h), store)
        except ValueError as e:
            raise Bad(400, str(e)[:200])
        except RuntimeError as e:
            raise Bad(503, str(e)[:200])

    srv.ROUTES += [(r"/v1/models", "GET", r_models), (r"/v1/chat/completions", "POST", r_chat)]
    # 부른 에이전트 목록은 addons 가 state.addons 옆 state.brains 로 함께 내보낸다
