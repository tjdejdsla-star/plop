# -*- coding: utf-8 -*-
"""엔진 모음. 설정의 이름으로 엔진을 꺼내고, 역할마다 쓸 순서를 정한다.

적지 않아도 있는 이름: claude(Claude Code), gemini(Antigravity CLI), codex(Codex CLI), local(LM Studio 기본 주소).
설정의 "engines" 에 같은 이름을 적으면 그 값으로 바뀌고, 새 이름을 적으면 엔진이 늘어난다.
"""
from __future__ import annotations
import threading

import config
from .base import Engine, Req, Run  # noqa: F401
from .claude_code import ClaudeCode
from .agy import Agy
from .codex import Codex
from .openai_compat import OpenAICompat
from .acp import Acp

TYPES = {"claude_code": ClaudeCode, "agy": Agy, "codex": Codex, "openai": OpenAICompat, "acp": Acp}
BUILTIN = {
    "claude": {"type": "claude_code"},
    "gemini": {"type": "agy"},
    "codex": {"type": "codex"},
    "local": {"type": "openai", "base_url": "http://127.0.0.1:1234/v1"},
}

_lock = threading.Lock()
_made = {}  # 이름 → (설정 글, 엔진)


def confs():
    out = {k: dict(v) for k, v in BUILTIN.items()}
    for name, c in (config.get().get("engines") or {}).items():
        if isinstance(c, dict):
            base = dict(out.get(name) or {})
            base.update(c)
            out[name] = base
    return out


def get(name):
    """이름으로 엔진을 꺼낸다. 모르는 이름이나 종류면 None."""
    c = confs().get(name)
    if not c or c.get("type") not in TYPES or c.get("off"):
        return None
    key = repr(sorted(c.items(), key=lambda kv: kv[0]))
    with _lock:
        hit = _made.get(name)
        if hit and hit[0] == key:
            return hit[1]
        eng = TYPES[c["type"]](name, c)
        _made[name] = (key, eng)
        return eng


def chain(role, size=None, want=None, local_only=False):
    """역할에 쓸 (엔진, 모델) 순서. want 가 있으면 그 엔진을 맨 앞에 둔다. 모델까지 정한 것이 아니면 이 역할에 적힌 그 엔진의 모델을 쓴다.
    설정의 roles 에 "work:light" 처럼 크기별 줄이 있으면 그것을 먼저 쓴다."""
    roles = config.get()["roles"]
    refs = list((size and roles.get("%s:%s" % (role, size))) or roles.get(role) or [])
    if want:
        w = config._ref(want) if not isinstance(want, dict) else want
        own = [r for r in refs if r["engine"] == w["engine"]] if not w.get("model") else []
        refs = (own or [w]) + [r for r in refs if r["engine"] != w["engine"]]
    out, seen = [], set()
    for r in refs:
        r = config._ref(r)
        eng = get(r["engine"])
        if not eng or eng.conf.get("account_pending") or (r["engine"], r["model"]) in seen:
            continue
        if local_only and eng.auth != "local":
            continue
        seen.add((r["engine"], r["model"]))
        out.append((eng, r["model"]))
    return out


def overview():
    """상태 화면용: 엔진 목록과 역할별 순서."""
    roles = config.get()["roles"]
    used = {}
    for role, refs in roles.items():
        for i, r in enumerate(refs or []):
            used.setdefault(config._ref(r)["engine"], []).append(role)
    out = []
    for name in confs():
        eng = get(name)
        if not eng or eng.conf.get("account_pending"):
            continue
        d = eng.info()
        d["roles"] = used.get(name, [])
        out.append(d)
    return {"engines": out, "roles": {k: [config._ref(r) for r in v or []] for k, v in roles.items()}}
