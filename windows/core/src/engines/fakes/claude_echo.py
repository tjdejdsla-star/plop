#!/usr/bin/env python3
"""시험용 가짜 claude: 받은 것(모델, 노력, 지시문, 글)을 그대로 답에 적는다."""
import json, sys

args = sys.argv[1:]


def given(name):
    return args[args.index(name) + 1] if name in args else ""


heard = {"model": given("--model"), "effort": given("--effort"), "prompt": sys.stdin.buffer.read().decode("utf-8")}
paper = given("--append-system-prompt-file")
heard["system"] = open(paper, encoding="utf-8").read() if paper else given("--append-system-prompt")
usage = {"input_tokens": 10, "output_tokens": 20}
result = {"type": "result", "subtype": "success", "is_error": False, "result": json.dumps(heard, ensure_ascii=False), "usage": usage}
sys.stdout.buffer.write((json.dumps(result, ensure_ascii=False) + "\n").encode("utf-8"))
