#!/usr/bin/env python3
"""가짜 `codex app-server`. 진짜(0.180)가 주고받는 모양을 흉내 낸다. 받은 말에 든 낱말에 따라 다르게 군다."""
import json
import sys
import time

LIMITS = {
    "planType": "plus",
    "primary": {"usedPercent": 12, "windowDurationMins": 300, "resetsAt": int(time.time()) + 3600},
    "secondary": {"usedPercent": 40, "windowDurationMins": 10080, "resetsAt": int(time.time()) + 90000},
}
ANSWERS = {
    "initialize": {},
    "account/rateLimits/read": {"rateLimits": LIMITS},
    "account/read": {"account": {"type": "chatgpt", "email": "me@example.com"}},
    "model/list": {"data": [{"model": "gpt-fake", "displayName": "GPT Fake", "supportedReasoningEfforts": [{"reasoningEffort": "low"}]}]},
}


def send(message):
    print(json.dumps(message, ensure_ascii=False), flush=True)


def tell(method, **params):
    send({"method": method, "params": params})


def used(turn, total):
    one = {"inputTokens": 100, "cachedInputTokens": 40, "outputTokens": 20, "totalTokens": 120}
    tell("thread/tokenUsage/updated", turnId=turn, tokenUsage={"last": one, "total": {k: v * total for k, v in one.items()}})


def item(kind, state, **more):
    tell("item/" + state, item=dict(more, id="i-" + kind, type=kind))


def ask_to_run(command):
    """명령을 해도 되는지 묻고 답과, 그 앞에 들은 까닭을 준다."""
    item("commandExecution", "started", command=command, status="inProgress")
    here = {"threadId": "thread-1", "turnId": "now", "itemId": "i-commandExecution"}
    send({"id": 900, "method": "item/commandExecution/requestApproval", "params": dict(here, command=command)})
    m, told = json.loads(sys.stdin.readline()), ""
    if m.get("method") == "turn/steer" and m["params"]["expectedTurnId"] == "now":
        m, told = json.loads(sys.stdin.readline()), " · " + m["params"]["input"][0]["text"]
    decision = m["result"]["decision"]
    item("commandExecution", "completed", command=command, status="completed" if decision == "accept" else "declined", aggregatedOutput="")
    return decision + told


def turn(text, before):
    tell("turn/started", turn={"id": "now"})
    if "한도" in text:
        why = {"message": "You've hit your usage limit.", "codexErrorInfo": "usageLimitExceeded"}
        tell("error", error=why, willRetry=False)
        return tell("turn/completed", turn={"id": "now", "status": "failed", "error": why})
    if "느린" in text:
        time.sleep(30)
    if "슬쩍" in text:  # 허락을 묻지 않고 읽어 버린다
        item("commandExecution", "started", command="/bin/bash -lc 'cat .env'", status="inProgress")
        time.sleep(0.5)
    answer = "명령: " + ask_to_run("/bin/bash -lc 'rm a.txt'") if "명령" in text else '{"items": []}' if "JSON Schema" in text else "들은 말: " + text[-20:]
    for i in range(0, len(answer), 6):
        tell("item/agentMessage/delta", itemId="i-agentMessage", delta=answer[i:i + 6])
    item("agentMessage", "completed", text=answer)
    used("now", before + 1)
    tell("account/rateLimits/updated", rateLimits=dict(LIMITS, primary=dict(LIMITS["primary"], usedPercent=13), secondary=None))
    tell("turn/completed", turn={"id": "now", "status": "completed", "error": None})


before = 0
thread_name = ""
for line in sys.stdin:
    m = json.loads(line)
    method, params = m.get("method"), m.get("params") or {}
    if method == "config/read":
        send({"id": m["id"], "result": {"config": {"mcp_servers": {"mail": {"command": "x"}}}}})
    elif method in ANSWERS:
        send({"id": m["id"], "result": ANSWERS[method]})
    elif method in ("thread/start", "thread/resume", "thread/fork"):
        thread = params.get("threadId", "thread-1") + ("-fork" if method == "thread/fork" else "")
        ephemeral = params.get("ephemeral", False)
        send({"id": m["id"], "result": {"thread": {"id": thread, "ephemeral": ephemeral}, "model": params.get("model") or "gpt-fake"}})
        if method != "thread/start":
            before = 3
            used("old", before)
    elif method == "thread/name/set":
        assert params["threadId"] == thread and not ephemeral
        if params["name"] == "unsupported":
            send({"id": m["id"], "error": {"code": -32601, "message": "method not found"}})
        else:
            thread_name = params["name"]
            send({"id": m["id"], "result": {}})
    elif method == "turn/start":
        send({"id": m["id"], "result": {"turn": {"id": "now"}}})
        pics = ["그림 " + p["path"] for p in params["input"] if p["type"] == "localImage"]
        text = params["input"][0]["text"]
        if text == "history-probe":
            text = "temporary" if ephemeral else thread_name or "kept"
        turn(" ".join([text] + pics), before)
