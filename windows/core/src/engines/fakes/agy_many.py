#!/usr/bin/env python3
"""켜 둔 동안 여러 차례를 받는 가짜 agy. 대화 번호는 켜질 때 한 번만 알려 주고, 토큰은 처음부터 더해 준다. 꾸민 에이전트를 모르는 옛 판은 old 로 켠다."""
import json
import os
import sys

args = sys.argv[1:]
if args[0] == "models":
    sys.exit()
session = args[args.index("--conversation") + 1] if "--conversation" in args else "g%d" % os.getpid()
old = os.environ.get("AGY_OLD")


def say(message):
    print(json.dumps(message), flush=True)


def answer(by, text, turn=1):
    text = json.dumps({"by": by}) if "JSON Schema" in text else by + " " + text if text else by
    usage = {"input_tokens": 100 * turn, "output_tokens": 10 * turn, "cache_read_tokens": 0}
    say({"event": "result", "result": {"status": "SUCCESS", "response": text, "usage": usage}})


def acp():
    """윈도우에서 .cmd 로 켤 때 plop 이 한 번 묻는 길. 글이 명령줄이 아니라 JSON-RPC 로 온다."""
    results = {"initialize": {"protocolVersion": 1, "agentCapabilities": {}}, "session/new": {"sessionId": session}}
    for line in sys.stdin:
        asked = json.loads(line)
        if asked.get("method") == "session/prompt":
            by = json.dumps({"by": "cold"}) if "JSON Schema" in line else "cold"
            update = {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": by}}
            say({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": update}})
            say({"jsonrpc": "2.0", "id": asked["id"], "result": {"stopReason": "end_turn"}})
        elif "id" in asked:
            say({"jsonrpc": "2.0", "id": asked["id"], "result": results.get(asked.get("method"), {})})


if args[0] == "acp":
    acp()
    sys.exit()
if old and "--agent" in args:
    say({"event": "result", "result": {"status": "ERROR", "error": "failed to construct executor: unknown agent " + args[args.index("--agent") + 1]}})
    sys.exit(1)
say({"event": "init", "conversation_id": session})
if "--input-format" not in args:
    asked = next(a for a in args if a.startswith("--print="))
    answer("cold", asked if "JSON Schema" in asked else "")
    sys.exit()
for turn, line in enumerate(sys.stdin, 1):
    text = json.loads(line)["message"]["content"]
    if "die" in text:
        sys.exit(1)
    answer(str(os.getpid()), text, turn)
