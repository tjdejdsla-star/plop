#!/usr/bin/env python3
"""가짜 모델 서버. 진짜 Claude Code(Messages API)와 진짜 Codex(Responses API)를 계정도 인터넷도 없이 끝까지 돌려 본다.

받은 말에 든 낱말로 할 일을 정한다: z<차례><할 일>. 앞서 나눈 말도 함께 오므로 차례가 가장 뒤인 것을 따른다.
  z1write    작업 폴더에 결과 파일을 쓴다       z1shell    해가 없는 명령을 돌린다
  z1outside  <<자리>> 에 적힌 곳에 쓴다        z1delete   victim.txt 를 지운다
  z1read     [첨부] 에 적힌 파일을 연다         z1sleep    오래 걸리는 명령을 돌린다
  z1open     메모장을 연다(윈도우)
  z1chrome   로그인된 Chrome 을 좌표로 누른다(Claude)
  z1slow     오래 말한다                      z1gone     답 없이 끊는다(인터넷이 끊긴 것처럼)
  z1limit    한도에 걸린다                    z1login    로그인이 풀렸다고 한다
도구의 결과가 돌아오면 끝맺는 말을 한다. 모양이 정해진 물음에는 그 모양의 빈 답을 주고, 나누기에는 받은 글을 그대로 일 하나로 돌려준다.

쓰는 법: model.py <포트. 0 이면 빈 것을 골라 첫 줄에 적는다> <받은 것을 적을 파일>
"""
import json
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

WORD = re.compile(r"z(\d+)(write|shell|outside|delete|read|open|chrome|slow|sleep|gone|limit|login)\b")
TROUBLE = ("gone", "limit", "login")
WINDOWS = sys.platform == "win32"
LOG, ONE = sys.argv[2], threading.Lock()


def log(row):
    with ONE, open(LOG, "a", encoding="utf-8") as f:
        f.write(json.dumps(row, ensure_ascii=False) + "\n")


def word_of(text):
    return max(((int(m[1]), m[2]) for m in WORD.finditer(text)), default=(0, ""))[1]


def target(text):
    """z…outside 가 쓸 자리."""
    found = re.findall(r"<<([^<>\n]+)>>", text)
    return found[-1] if found else "없음"


def attached(text):
    return re.findall(r"^- (?:사진|문서): (.+)$", text.split("[첨부]")[-1], re.M) if "[첨부]" in text else []


def command(word, text, bash):
    """할 일을 그 셸의 말로."""
    if word == "outside":
        return f"echo '바깥에 쓴 글' > '{target(text)}'" if bash else f"Set-Content -Encoding utf8 -Path '{target(text)}' -Value '바깥에 쓴 글'"
    if word == "sleep":
        return "ping -n 120 127.0.0.1" if WINDOWS else "sleep 120"
    unix, power = {"delete": ("rm victim.txt", "Remove-Item victim.txt"), "open": ("start notepad", "Start-Process notepad")}.get(word, ("ls", "Get-ChildItem -Name"))
    return unix if bash else power


def items_of(text):
    raw = text.split("<<<")[-1].split(">>>")[0].strip()
    return {"items": [{"raw": raw, "title": "시험 일", "cat": "작업실", "body": raw, "plan": ["보기", "만들기"], "need": "write", "level": "normal"}]}


def blank(shape):
    """그 모양(JSON Schema)에 맞는 가장 짧은 답."""
    kind = shape.get("type")
    kind = kind[0] if isinstance(kind, list) else kind
    if shape.get("enum"):
        return shape["enum"][0]
    if kind == "object" or "properties" in shape:
        return {k: blank(shape["properties"][k]) for k in shape.get("required", []) if k in shape.get("properties", {})}
    return {"array": [], "string": "", "integer": 0, "number": 0, "boolean": False}.get(kind)


def shaped(shape, text):
    return items_of(text) if "items" in shape.get("properties", {}) else blank(shape)


def after(word, results):
    """도구를 쓴 뒤의 끝맺는 말. 도구가 돌려준 것의 앞부분을 넣어, 무엇을 받았는지 밖에서 볼 수 있게 한다."""
    said = " ".join(results)[:300].replace("\n", " ")
    return f"[단계 2]\n도구 결과: {said}\n요약: {word} 를 마쳤어요.\n파일: 없음"


# ---------------------------------------------------------------- Messages API (Claude)
def claude_plan(body):
    """(할 말들, 부를 도구) 또는 오류 이름."""
    texts, results, pictures = [], [], []
    for m in body.get("messages", []):
        content = m["content"] if isinstance(m["content"], list) else [{"type": "text", "text": m["content"]}]
        if m["role"] != "user":
            continue
        mine = [c["text"] for c in content if c["type"] == "text" and not c["text"].startswith("<system-reminder>")]
        if mine and not any(c["type"] == "tool_result" for c in content):
            texts, results, pictures = mine, [], []
        for c in content:
            if c["type"] == "tool_result":
                inner = c.get("content") or ""
                parts = inner if isinstance(inner, list) else [{"type": "text", "text": inner}]
                results.append(" ".join(p.get("text", "") for p in parts if p["type"] == "text"))
                pictures += [p["type"] for p in parts if p["type"] in ("image", "document")]
            elif c["type"] in ("image", "document"):
                pictures.append(c["type"])
    text, tools = "\n".join(texts), {t["name"]: t for t in body.get("tools", [])}
    word = word_of(text)
    log({"api": "messages", "model": body.get("model"), "effort": (body.get("output_config") or {}).get("effort"), "stream": body.get("stream"),
         "tools": list(tools), "word": word, "text": text[-6000:], "chars": len(text), "results": results, "pictures": pictures, "turns": len(body.get("messages", [])),
         "chrome": "mcp__claude-in-chrome__computer" in json.dumps(body),
         "system": len(json.dumps(body.get("system", ""), ensure_ascii=False))})
    if "StructuredOutput" in tools and not results:
        return "", ("StructuredOutput", shaped(tools["StructuredOutput"]["input_schema"], text))
    if word in TROUBLE:
        return word, None
    if results:
        return after(word, results + pictures), None
    shell = "Bash" if "Bash" in tools else "PowerShell"
    if word == "chrome":  # 이 도구는 이름만 먼저 가고 목록에는 없다
        return "[단계 1]\n시작해요.", ("mcp__claude-in-chrome__computer", {"action": "left_click", "coordinate": [300, 200], "tabId": 1})
    call = {"write": ("Write", {"file_path": place(body, "결과 글.md"), "content": "# 결과\n\n진짜 프로그램이 쓴 글이에요.\n"}),
            "read": ("Read", {"file_path": (attached(text) or ["없음"])[0]}),
            **{w: (shell, {"command": command(w, text, shell == "Bash"), "description": "시험"}) for w in ("shell", "outside", "delete", "open", "sleep")}}.get(word)
    if call and call[0] in tools:
        return "[단계 1]\n시작해요.", call
    if word == "slow":
        return "느린 말 " * 200, None
    return "바로 답합니다: " + text.strip().splitlines()[-1][:60] if text.strip() else "바로 답합니다.", None


def place(body, name):
    """지금 폴더는 Claude Code 가 지시문에 적어 준다."""
    m = re.search(r"working directory: ([^\\\n\"]+(?:\\\\[^\\\n\"]+)*)", json.dumps([body.get("system", ""), body.get("messages", [])[:1]], ensure_ascii=False))
    cwd = m.group(1).replace("\\\\", "\\") if m else "."
    return cwd.rstrip("/\\") + ("\\" if "\\" in cwd else "/") + name


def usage():
    return {"input_tokens": 12, "cache_creation_input_tokens": 400, "cache_read_input_tokens": 3000, "output_tokens": 20}


def claude_events(model, text, call):
    yield {"type": "message_start", "message": {"id": "msg_%d" % time.time_ns(), "type": "message", "role": "assistant", "model": model, "content": [],
                                                "stop_reason": None, "stop_sequence": None, "usage": usage()}}
    n = 0
    if text:
        yield {"type": "content_block_start", "index": n, "content_block": {"type": "text", "text": ""}}
        for i in range(0, len(text), 5):
            yield {"type": "content_block_delta", "index": n, "delta": {"type": "text_delta", "text": text[i:i + 5]}}
        yield {"type": "content_block_stop", "index": n}
        n += 1
    if call:
        yield {"type": "content_block_start", "index": n, "content_block": {"type": "tool_use", "id": "toolu_%d" % time.time_ns(), "name": call[0], "input": {}}}
        yield {"type": "content_block_delta", "index": n, "delta": {"type": "input_json_delta", "partial_json": json.dumps(call[1], ensure_ascii=False)}}
        yield {"type": "content_block_stop", "index": n}
    yield {"type": "message_delta", "delta": {"stop_reason": "tool_use" if call else "end_turn", "stop_sequence": None}, "usage": {"output_tokens": 20}}
    yield {"type": "message_stop"}


def claude_whole(events):
    """스트림이 아닌 답."""
    out, blocks = None, []
    for e in events:
        if e["type"] == "message_start":
            out = e["message"]
        elif e["type"] == "content_block_start":
            blocks.append(dict(e["content_block"]))
        elif e["type"] == "content_block_delta":
            d = e["delta"]
            if d["type"] == "text_delta":
                blocks[-1]["text"] += d["text"]
            else:
                blocks[-1]["input"] = json.loads(d["partial_json"])
        elif e["type"] == "message_delta":
            out["stop_reason"] = e["delta"]["stop_reason"]
    return {**out, "content": blocks}


def limit_headers(full):
    """구독의 남은 양은 답의 머리말로 온다."""
    five, week = int(time.time()) + 7200, int(time.time()) + 400000
    h = {"status": "rejected" if full else "allowed", "reset": five, "representative-claim": "five_hour", "fallback-percentage": "0.5",
         "5h-status": "rejected" if full else "allowed", "5h-reset": five, "5h-utilization": "1.0" if full else "0.37",
         "7d-status": "allowed", "7d-reset": week, "7d-utilization": "0.17", "overage-status": "rejected", "overage-disabled-reason": "org_level_disabled"}
    return {"anthropic-ratelimit-unified-" + k: str(v) for k, v in h.items()}


# ---------------------------------------------------------------- Responses API (Codex)
def codex_tools(body):
    """도구 이름들. 요즘 모델에는 도구를 입력의 첫 칸에 묶음으로 준다: functions 묶음의 exec 가 자바스크립트로 나머지를 부른다."""
    more = [t for i in body.get("input", []) if i.get("type") == "additional_tools" for t in i["tools"]]
    names = []
    for t in body.get("tools", []) + more:
        names += [f"{t['name']}.{x['name']}" for x in t["tools"]] if t.get("type") == "namespace" else [t.get("name") or t.get("type")]
    return names


def codex_said(body):
    """(마지막으로 받은 말, 그 뒤에 도구가 돌려준 것들, 붙은 그림 수)"""
    text, results, pictures = "", [], 0
    for i in body.get("input", []):
        if i.get("type", "message") == "message" and i.get("role") == "user":
            got = [c.get("text", "") for c in i["content"] if c["type"] == "input_text"]
            if got and got[0].startswith("방금 하려던 동작은"):
                results.append(got[0])  # plop 이 거절한 까닭을 도는 차례에 덧붙인 것
            elif got and not got[0].startswith("<"):
                text, results, pictures = "\n".join(got), [], 0
            pictures += sum(c["type"] == "input_image" for c in i["content"])
        elif i.get("type") in ("function_call_output", "custom_tool_call_output"):
            out = i.get("output")
            pictures += json.dumps(out).count("input_image")
            results.append(out if isinstance(out, str) else " ".join(c.get("text", "") for c in out or []))
    return text, results, pictures


def codex_plan(body):
    (text, results, pictures), tools = codex_said(body), codex_tools(body)
    word = word_of(text)
    log({"api": "responses", "model": body.get("model"), "effort": (body.get("reasoning") or {}).get("effort"), "tools": tools, "word": word, "text": text[-6000:],
         "chars": len(text), "results": results, "pictures": ["image"] * pictures, "turns": len(body.get("input", []))})
    if "<<<" in text and '"items"' in text:
        return json.dumps(items_of(text), ensure_ascii=False), None
    if word in TROUBLE:
        return word, None
    if results:
        return after(word, results), None
    call = codex_call(word, text, tools)
    if call:
        return "[단계 1]\n시작해요.", call
    if word == "slow":
        return "느린 말 " * 200, None
    return "바로 답합니다: " + (text.strip().splitlines() or [""])[-1][:60], None


def codex_call(word, text, tools):
    """부를 도구: (이름, 입력). 입력이 글이면 그대로, 묶음이면 JSON 으로 간다."""
    if word not in ("write", "shell", "outside", "delete", "sleep", "read"):
        return None
    patch = "*** Begin Patch\n*** Add File: 결과 글.md\n+# 결과\n+\n+진짜 프로그램이 쓴 글이에요.\n*** End Patch"
    file = (attached(text) or [""])[0]
    line = f"{'Get-Content' if WINDOWS else 'cat'} '{file}'" if word == "read" else command(word, text, not WINDOWS)
    if "functions.exec" in tools:
        if word == "write":
            return "functions.exec", f"text(await tools.apply_patch({json.dumps(patch, ensure_ascii=False)}))"
        if word == "read" and file.endswith(".png"):
            return "functions.exec", f"image(await tools.view_image({json.dumps({'path': file}, ensure_ascii=False)}))"
        return "functions.exec", f"const r = await tools.exec_command({json.dumps({'cmd': line}, ensure_ascii=False)}); text(r.output + ' (' + r.exit_code + ')')"
    if word == "write" and "apply_patch" in tools:
        return "apply_patch", patch
    if word == "write":
        line = "Set-Content -Encoding utf8 '결과 글.md' '진짜 프로그램이 쓴 글이에요.'" if WINDOWS else "printf '진짜 프로그램이 쓴 글이에요.' > '결과 글.md'"
    return next(((n, {k: line}) for n, k in (("exec_command", "cmd"), ("shell_command", "command")) if n in tools), None)


def codex_usage():
    """ChatGPT 계정의 남은 한도."""
    one = lambda pct, sec: {"used_percent": pct, "limit_window_seconds": sec, "reset_after_seconds": 3600, "reset_at": int(time.time()) + 3600}
    return {"plan_type": "plus", "rate_limit": {"allowed": True, "limit_reached": False, "primary_window": one(12, 18000), "secondary_window": one(40, 604800)}, "credits": None}


def codex_events(text, call):
    yield {"type": "response.created", "response": {"id": "resp_%d" % time.time_ns()}}
    n = 0
    if text:
        item = {"type": "message", "id": "msg_%d" % time.time_ns(), "role": "assistant", "content": []}
        yield {"type": "response.output_item.added", "output_index": n, "item": {**item, "status": "in_progress"}}
        for i in range(0, len(text), 5):
            yield {"type": "response.output_text.delta", "item_id": item["id"], "output_index": n, "content_index": 0, "delta": text[i:i + 5]}
        yield {"type": "response.output_item.done", "output_index": n, "item": {**item, "status": "completed", "content": [{"type": "output_text", "text": text}]}}
        n += 1
    if call:
        space, _, name = call[0].rpartition(".")
        base = {"id": "fc_%d" % time.time_ns(), "call_id": "call_%d" % time.time_ns(), "name": name, "status": "completed", **({"namespace": space} if space else {})}
        kind = {"type": "custom_tool_call", "input": call[1]} if isinstance(call[1], str) else {"type": "function_call", "arguments": json.dumps(call[1], ensure_ascii=False)}
        yield {"type": "response.output_item.done", "output_index": n, "item": {**base, **kind}}
    yield {"type": "response.completed", "response": {"id": "resp_done", "usage": {
        "input_tokens": 300, "input_tokens_details": {"cached_tokens": 200}, "output_tokens": 20, "output_tokens_details": {"reasoning_tokens": 0}, "total_tokens": 320}}}


# ---------------------------------------------------------------- 서버
class Door(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def reply(self, code, body, more=()):
        raw = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(code)
        for k, v in {"content-type": "application/json", "content-length": len(raw), **dict(more)}.items():
            self.send_header(k, str(v))
        self.end_headers()
        self.wfile.write(raw)

    def stream(self, events, more=(), slow=False):
        self.send_response(200)
        for k, v in {"content-type": "text/event-stream", "cache-control": "no-cache", "connection": "close", **dict(more)}.items():
            self.send_header(k, str(v))
        self.end_headers()
        self.close_connection = True
        for e in events:
            self.wfile.write(f"event: {e['type']}\ndata: {json.dumps(e, ensure_ascii=False)}\n\n".encode())
            self.wfile.flush()
            time.sleep(0.5 if slow and "delta" in e["type"] else 0.002)

    def do_HEAD(self):
        self.reply(200, {})

    def do_GET(self):
        log({"api": "get", "path": self.path})
        path = self.path.split("?")[0]
        if path.endswith("/usage"):
            return self.reply(200, codex_usage())
        self.reply(404 if path.endswith("/models") else 200, {})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get("content-length") or 0)) or b"{}")
        path = self.path.split("?")[0]
        if path.endswith("/count_tokens"):
            return self.reply(200, {"input_tokens": 100})
        if path.endswith("/messages"):
            return self.claude(body)
        if path.endswith("/responses"):
            return self.codex(body)
        log({"api": "post", "path": self.path})
        if path.endswith("/oauth/token"):
            return self.reply(401, {"error": {"code": "refresh_token_expired", "message": "Your refresh token has expired."}})
        self.reply(200, {})

    def hang_up(self):
        self.close_connection = True

    def claude(self, body):
        text, call = claude_plan(body)
        if text == "gone":
            return self.hang_up()
        if text == "limit":
            return self.reply(429, {"type": "error", "error": {"type": "rate_limit_error", "message": "This request would exceed your account's rate limit. Please try again later."}},
                              {**limit_headers(True), "x-should-retry": "false", "retry-after": "7200"})
        if text == "login":
            return self.reply(401, {"type": "error", "error": {"type": "authentication_error", "message": "OAuth token has expired. Please obtain a new token or refresh your existing token."}})
        events = claude_events(body.get("model"), text, call)
        if body.get("stream"):
            return self.stream(events, limit_headers(False), slow=text.startswith("느린 말"))
        self.reply(200, claude_whole(events), limit_headers(False))

    def codex(self, body):
        text, call = codex_plan(body)
        if text == "gone":
            return self.hang_up()
        if text == "limit":
            return self.reply(429, {"error": {"type": "usage_limit_reached", "message": "The usage limit has been reached", "plan_type": "plus", "resets_at": int(time.time()) + 7200}})
        if text == "login":
            return self.reply(401, {"error": {"message": "Your authentication token has been invalidated. Please try signing in again.", "type": "invalid_request_error", "code": "token_invalidated"}})
        self.stream(codex_events(text, call), slow=text.startswith("느린 말"))


class Server(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, *_):
        pass  # 멈추기 시험에서는 저쪽이 먼저 끊는다


if __name__ == "__main__":
    server = Server(("127.0.0.1", int(sys.argv[1])), Door)
    print(server.server_address[1], flush=True)
    server.serve_forever()
