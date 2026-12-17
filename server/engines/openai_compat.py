# -*- coding: utf-8 -*-
"""OpenAI 호환 주소로 부르는 엔진. 로컬 모델(LM Studio, Ollama, llama.cpp, vLLM)과 종량제 API(OpenAI, Gemini 호환 주소, OpenRouter)에 모두 쓴다.

모델이 스스로 도구를 갖지 못하므로 플롭 내장 도구(toolbox.py)를 붙여, 읽고 쓰고 명령하는 일을 플롭이 대신 해 준다.
설정 보기:
  "local": {"type": "openai", "base_url": "http://127.0.0.1:1234/v1", "model": "google/gemma-4-26b-a4b", "label": "Gemma"}
  "ollama": {"type": "openai", "base_url": "http://127.0.0.1:11434/v1", "model": "qwen3"}
  "gpt": {"type": "openai", "base_url": "https://api.openai.com/v1", "model": "...", "key_env": "OPENAI_API_KEY"}
대화 내용은 data/run/sessions/ 에 남겨 이어 하기(resume)에 쓴다.
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, socket, threading, time, urllib.request, urllib.error, uuid

import config
from .base import Engine, Run, classify, empty_usage
from . import toolbox


class OpenAIRun(Run):
    def __init__(self, engine, req):
        self.engine, self.req = engine, req
        self.stop = threading.Event()
        self.resp = None

    def kill(self):
        self.stop.set()
        r = self.resp
        if r is not None:
            try:
                r.close()
            except Exception as _oops_e:
                oops.note(_oops_e)

    # ---- 대화 저장
    def _sess_path(self, sid):
        d = os.path.join(self.req.data_dir or ".", "run", "sessions")
        os.makedirs(d, exist_ok=True)
        return os.path.join(d, re.sub(r"[^A-Za-z0-9_-]", "", sid) + ".json")

    def _load(self, sid):
        try:
            with open(self._sess_path(sid), encoding="utf-8") as f:
                return json.load(f)
        except (OSError, ValueError):
            return None

    def _save(self, sid, messages):
        try:
            with open(self._sess_path(sid), "w", encoding="utf-8") as f:
                json.dump(messages[-200:], f, ensure_ascii=False)
        except OSError:
            pass

    # ---- 한 번 부르기 (글자가 오는 대로 조각을 낸다)
    def _post(self, body, deadline=None):
        e = self.engine
        headers = {"Content-Type": "application/json", "Accept": "text/event-stream",
                   "X-LLM-Client": str(e.conf.get("client_name") or "plop")}   # 모델 문지기 같은 중계가 누가 불렀는지 기록에 남기게
        key = config.secret(e.conf)
        if key:
            headers["Authorization"] = "Bearer " + key
        req = urllib.request.Request(e.base + "/chat/completions", data=json.dumps(body).encode("utf-8"), headers=headers)
        read_to = float(e.conf.get("read_timeout", 600))
        if deadline is not None:
            read_to = min(read_to, max(1.0, deadline - time.time()))
        return urllib.request.urlopen(req, timeout=read_to)

    def _turn(self, messages, tools, usage, deadline=None):
        """(글, 도구 부름 목록, 조각 사건들) 을 만든다. 서버가 옵션을 싫어하면 하나씩 빼고 다시 해 본다."""
        body = {"model": self.req.model or self.engine.conf.get("model") or "", "messages": messages, "stream": True,
                "stream_options": {"include_usage": True}}
        if not body["model"]:
            body.pop("model")
        for k in ("temperature", "max_tokens", "top_p"):
            if k in self.engine.conf:
                body[k] = self.engine.conf[k]
        if tools:
            body["tools"] = tools
        tried = []
        while True:
            try:
                self.resp = self._post(body, deadline=deadline)
                break
            except urllib.error.HTTPError as err:
                detail = err.read().decode("utf-8", "replace")[:400]
                if err.code in (400, 422) and "stream_options" in body:
                    body.pop("stream_options")
                    tried.append("stream_options")
                    continue
                if err.code in (400, 422) and "tools" in body and "tools" not in tried:
                    body.pop("tools")  # 도구 호출을 못 하는 모델: 글로만
                    tried.append("tools")
                    self.no_tools = True
                    continue
                raise RuntimeError("HTTP %s %s" % (err.code, detail))
        text, calls = "", {}
        for raw in self.resp:
            if self.stop.is_set() or (deadline is not None and time.time() > deadline):
                break
            line = raw.decode("utf-8", "replace").strip()
            if not line.startswith("data:"):
                continue
            data = line[5:].strip()
            if data == "[DONE]":
                break
            try:
                m = json.loads(data)
            except ValueError:
                continue
            u = m.get("usage")
            if isinstance(u, dict):
                usage["input_tokens"] += u.get("prompt_tokens", 0) or 0
                usage["output_tokens"] += u.get("completion_tokens", 0) or 0
                usage["cache_read"] += ((u.get("prompt_tokens_details") or {}).get("cached_tokens", 0) or 0)
            for ch in m.get("choices") or []:
                d = ch.get("delta") or {}
                if d.get("content"):
                    text += d["content"]
                    yield ("delta", d["content"])
                for tc in d.get("tool_calls") or []:
                    c = calls.setdefault(tc.get("index", 0), {"id": "", "name": "", "args": ""})
                    c["id"] = tc.get("id") or c["id"]
                    f = tc.get("function") or {}
                    c["name"] = f.get("name") or c["name"]
                    c["args"] += f.get("arguments") or ""
        try:
            self.resp.close()
        except Exception as _oops_e:
            oops.note(_oops_e)
        yield ("done", (text, [calls[i] for i in sorted(calls)]))

    def events(self):
        req, e = self.req, self.engine
        started = time.time()
        usage = empty_usage()
        self.no_tools = False
        sid = req.resume or uuid.uuid4().hex
        messages = (self._load(req.resume) if req.resume else None) or []
        if not messages and req.system:
            messages.append({"role": "system", "content": req.system})
        elif messages and req.system and messages[0].get("role") == "system":
            messages[0]["content"] = req.system  # 현황이 든 지시문은 매번 새것으로
        messages.append({"role": "user", "content": req.prompt})
        yield {"t": "session", "id": sid}
        level = req.tools if req.tools in ("read", "full") else None
        tools = toolbox.specs(level) if level and not e.conf.get("no_tools") else None
        box = toolbox.Toolbox(req.cwd or ".", level, req.hub_url, req.job_id) if tools else None
        deadline = started + req.timeout
        final, fail, sub = "", None, ""
        max_turns = int(e.conf.get("max_turns", 40))
        try:
            for turn in range(max_turns):
                if self.stop.is_set() or time.time() > deadline:
                    fail = "timeout" if time.time() > deadline else "other"
                    sub = "stopped"
                    break
                usage["turns"] += 1
                text, calls = "", []
                if turn:
                    yield {"t": "gap"}
                for kind, val in self._turn(messages, None if self.no_tools else tools, usage, deadline=deadline):
                    if kind == "delta":
                        yield {"t": "delta", "text": val}
                    else:
                        text, calls = val
                if time.time() > deadline:
                    fail, sub = "timeout", "deadline"
                    break
                yield {"t": "log", "line": "assistant text%s" % "".join(",tool_use:" + c["name"] for c in calls)}
                if text:
                    yield {"t": "text", "text": text}
                msg = {"role": "assistant", "content": text or None}
                if calls:
                    msg["tool_calls"] = [{"id": c["id"] or "call_%d" % i, "type": "function",
                                          "function": {"name": c["name"], "arguments": c["args"] or "{}"}} for i, c in enumerate(calls)]
                messages.append(msg)
                if not calls or not box:
                    final = text
                    break
                for i, c in enumerate(calls):
                    try:
                        args = json.loads(c["args"] or "{}")
                    except ValueError:
                        args = {}
                    cid = c["id"] or "call_%d" % i
                    yield {"t": "tool", "id": cid, "name": c["name"], "input": args}
                    out = box.call(c["name"], args if isinstance(args, dict) else {})
                    is_err = isinstance(out, str) and (out.startswith("오류:") or out.startswith("거절:") or out.startswith("Error:"))
                    yield {"t": "tool_result", "id": cid, "is_error": is_err, "text": out[:2000]}
                    messages.append({"role": "tool", "tool_call_id": cid, "content": out})
            else:
                fail, sub = "other", "max_turns"
        except (urllib.error.URLError, socket.timeout, ConnectionError, OSError) as err:
            is_to = isinstance(err, (socket.timeout, TimeoutError)) or time.time() >= deadline - 0.5
            fail = "timeout" if is_to else "down"
            sub = type(err).__name__
            final = str(err)[:300]
        except RuntimeError as err:
            sub = "http"
            final = str(err)[:400]
            fail = classify(final)
        if self.stop.is_set() and not fail:
            fail, sub = ("timeout" if time.time() > deadline else "other"), "stopped"
        self._save(sid, messages)
        usage["duration_ms"] = int((time.time() - started) * 1000)
        yield {"t": "log", "line": "result %s" % (sub or "success")}
        yield {"t": "result", "ok": not fail, "text": final, "usage": usage, "fail": fail, "subtype": sub, "stderr": ""}


class OpenAICompat(Engine):
    type = "openai"
    label = "로컬 모델"
    login_hint = "설정의 키(key_env 또는 key_file)를 확인해 주세요."

    def __init__(self, name, conf):
        super().__init__(name, conf)
        self.base = str(self.conf.get("base_url") or "http://127.0.0.1:1234/v1").rstrip("/")
        host = re.sub(r"^https?://", "", self.base).split("/")[0].split(":")[0]
        self.auth = "local" if host in ("127.0.0.1", "localhost", "::1", "[::1]") or self.conf.get("local") else "key"
        if "label" not in self.conf and self.auth == "key":
            self.label = name
        self._ok, self._ok_at, self._models = False, 0, []
        self._card = {}   # 모델 이름 → (알아낸 것, 다시 물어도 되는 시각)

    def _probe(self):
        if time.time() - self._ok_at < 15:
            return
        self._ok_at = time.time()
        headers = {}
        key = config.secret(self.conf)
        if key:
            headers["Authorization"] = "Bearer " + key
        try:
            with urllib.request.urlopen(urllib.request.Request(self.base + "/models", headers=headers), timeout=2.5) as r:
                d = json.loads(r.read().decode("utf-8", "replace"))
            self._models = [str(x.get("id")) for x in (d.get("data") or []) if isinstance(x, dict) and x.get("id")][:50]
            self._ok = True
        except Exception:
            self._ok = False

    def available(self):
        if self.auth == "key" and not config.secret(self.conf):
            return False
        self._probe()
        return self._ok

    def where(self):
        return self.base

    def models(self):
        self._probe()
        return list(self._models)

    def _get_json(self, url, body=None, timeout=2.5):
        req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8") if body is not None else None,
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.loads(r.read().decode("utf-8", "replace"))

    def probe_card(self, model=""):
        """내 컴퓨터의 모델 서버에 물어 능력 카드에 적을 사실을 알아낸다 (v1.10). 모르면 빈 것.
        → {"context": 한 번에 읽는 양(천 토큰), "tools": 도구를 쓸 줄 아는가, "model": 실제 모델 이름}
        LM Studio(/api/v0/models)와 Ollama(/api/show)를 안다. 바깥 서버(열쇠로 쓰는 API)에는 묻지 않는다."""
        if self.auth != "local" or not self.available():   # 서버가 꺼져 있으면 묻지 않는다 (화면이 기다리지 않게)
            return {}
        name = str(model or self.conf.get("model") or "")
        hit = self._card.get(name)
        if hit is not None and time.time() < hit[1]:
            return hit[0]
        root = re.sub(r"/v1$", "", self.base)
        out, lm = {}, True
        try:   # LM Studio
            rows = [x for x in (self._get_json(root + "/api/v0/models").get("data") or []) if isinstance(x, dict) and x.get("type") != "embeddings"]
            row = next((x for x in rows if name and x.get("id") == name), None) or \
                next((x for x in rows if not name and x.get("state") == "loaded"), None)
            if row:
                ctx = row.get("loaded_context_length") or row.get("max_context_length")
                if isinstance(ctx, (int, float)) and ctx > 0:
                    out["context"] = max(1, int(ctx // 1000))
                if isinstance(row.get("capabilities"), list):
                    out["tools"] = "tool_use" in row["capabilities"]
                out["model"] = str(row.get("id") or name)
        except Exception:
            lm = False
        if not lm and name:
            try:   # Ollama
                d = self._get_json(root + "/api/show", {"model": name})
                caps = d.get("capabilities")
                if isinstance(caps, list):
                    out["tools"] = "tools" in caps
                for k, v in (d.get("model_info") or {}).items():
                    if k.endswith(".context_length") and isinstance(v, (int, float)) and v > 0:
                        out["context"] = max(1, int(v // 1000))
                if out:
                    out["model"] = name
            except Exception as _oops_e:
                oops.note(_oops_e)
        # 모델의 사실은 잘 바뀌지 않는다: 알아냈으면 6시간, 못 알아냈으면 10분 동안 다시 묻지 않는다
        self._card[name] = (out, time.time() + (21600 if out else 600))
        return out

    def start(self, req):
        return OpenAIRun(self, req)
