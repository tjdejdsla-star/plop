# -*- coding: utf-8 -*-
"""Codex (`codex exec --json`, ChatGPT 로그인).

터미널판이 없으면 ChatGPT 앱 안에 든 Codex 를 찾아 쓴다(detect-1210, 12-10 ChatGPT 앱 안 0.166 으로 실제 확인). 옵션이 달라졌으면 설정의
"args"(전체 명령 틀)나 "extra_args" 로 맞춘다.
- 읽기만: `-s read-only`, 일 처리: `-s workspace-write`. 허락 요청을 플롭 카드로 돌리는 길은 아직 없다.
"""
from __future__ import annotations
import os

from .cli import CliEngine, CliRun


def _auto_model(b):
    """detect-1210 Codex 설정의 기본 모델을 이 계정이 못 쓰면(ChatGPT 앱이 고른 모델) 쓸 수 있는 첫 모델."""
    try:
        import detect
        return detect.codex_model(b)
    except Exception:
        return None


class Codex(CliEngine):
    type = "codex"
    label = "Codex"
    auth = "subscription"
    bins = ("codex",)
    env_var = "HUB_CODEX"
    login_hint = "ChatGPT 앱에서 다시 로그인하면 저절로 이어져요."

    def models(self):   # detect-1210 이 계정이 고를 수 있는 모델 (공식 codex debug models)
        try:
            import detect
            return detect.codex_models(self.bin())
        except Exception:
            return []

    def env(self, req):
        env = dict(os.environ)
        if not self.conf.get("use_api_key"):
            env.pop("OPENAI_API_KEY", None)
        return env

    def start(self, req):
        text = req.prompt
        if req.system:
            text = "[지시문]\n%s\n\n[받은 글]\n%s" % (req.system, req.prompt)
        if req.tools == "none":
            text = "도구를 쓰지 말고 글로만 답한다.\n\n" + text
        cmd = [self.bin(), "exec"]
        if req.resume:
            cmd += ["resume", req.resume]
        cmd += ["--json", "--skip-git-repo-check", "-s", "workspace-write" if req.tools == "full" else "read-only"]
        model = req.model or self.conf.get("model") or _auto_model(self.bin())
        if model:
            cmd += ["-m", str(model)]
        eff = str(getattr(req, "effort", "") or "")
        if eff in ("low", "medium", "high", "xhigh", "max"):   # detect-1210 공들이는 정도 (모델 고르는 창·분배표)
            cmd += ["-c", 'model_reasoning_effort="%s"' % eff]
        cmd += [str(a) for a in self.conf.get("extra_args") or []]
        cmd += ["-"]  # 글은 표준 입력으로
        return CliRun(self, req, cmd, stdin_text=text, env=self.env(req))

    def parse(self, m, state, req):
        t = m.get("type") or ""
        item = m.get("item") or {}
        yield {"t": "log", "line": "%s %s" % (t, item.get("type") or "")}
        if t == "thread.started" and m.get("thread_id"):
            yield {"t": "session", "id": m["thread_id"]}
        elif t == "item.started" and item.get("type") in ("command_execution", "file_change", "mcp_tool_call", "web_search"):
            yield {"t": "tool", "name": item.get("type"), "input": {"command": item.get("command")}}
        elif t == "item.completed" and item.get("type") == "agent_message":
            text = item.get("text") or ""
            if state["text"]:
                yield {"t": "gap"}
                state["text"] += "\n\n"
            state["text"] += text
            state["last"] = text
            yield {"t": "delta", "text": text}
            yield {"t": "text", "text": text}
        elif t == "item.completed" and item.get("type") == "command_execution":
            yield {"t": "tool_result", "text": str(item.get("aggregated_output") or "")[-2000:]}
        elif t == "turn.completed":
            u = m.get("usage") or {}
            state["usage"]["input_tokens"] += u.get("input_tokens", 0) or 0
            state["usage"]["output_tokens"] += u.get("output_tokens", 0) or 0
            state["usage"]["cache_read"] += u.get("cached_input_tokens", 0) or 0
            state["usage"]["turns"] += 1
            state["result"] = {"ok": True, "text": state.get("last") or state["text"], "subtype": "success", "usage": state["usage"]}
        elif t in ("turn.failed", "error"):
            msg = (m.get("error") or {}).get("message") if isinstance(m.get("error"), dict) else m.get("message")
            state["result"] = {"ok": False, "text": str(msg or ""), "subtype": t, "usage": state["usage"]}
