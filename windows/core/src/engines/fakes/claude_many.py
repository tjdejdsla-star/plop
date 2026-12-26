#!/usr/bin/env python3
"""켜 둔 동안 여러 차례를 받는 가짜 Claude. 답에 제 번호를 적어 같은 프로그램이 답했는지 알 수 있다."""
import json
import os
import sys

args = sys.argv[1:]
session = args[args.index("--resume") + 1] if "--resume" in args else "s%d" % os.getpid()


def answer(by, text, turn=1):
    end = {"type": "result", "result": "%s %s" % (by, text) if text else by, "session_id": session, "total_cost_usd": turn * 0.5}
    if "--json-schema" in args:
        end["structured_output"] = {"by": by}
    say(end)


def say(message):
    print(json.dumps(message), flush=True)


if "--input-format" not in args:
    sys.stdin.read()
    answer("cold", "")
    sys.exit()
for turn, line in enumerate(sys.stdin, 1):
    text = json.loads(line)["message"]["content"]
    if text == "die":
        sys.exit(1)
    say({"type": "system", "subtype": "init", "session_id": session})
    answer(str(os.getpid()), text, turn)
