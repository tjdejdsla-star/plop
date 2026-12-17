#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시험용 가짜 codex (`codex exec --json`)."""
import json, os, re, sys

a = sys.argv[1:]
assert a[0] == "exec" and "--json" in a and a[-1] == "-"
prompt = sys.stdin.read()
import re as _re1166
prompt = _re1166.sub(r"\n*\[이 일을 맡기기 전에 나눈 대화[^\n]*\n(?:[^\n]+\n?)*", "\n", prompt)  # 1.16.6 앞 대화 덩이는 보지 않는다 (앞 시험의 낱말에 끌리지 않게)


def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()


out({"type": "thread.started", "thread_id": "codex-thread-1"})
out({"type": "turn.started"})
if "[맡은 일]" in prompt:
    assert a[a.index("-s") + 1] == "workspace-write"
    out({"type": "item.completed", "item": {"id": "i0", "type": "agent_message", "text": "[단계 1]"}})
    m = re.search(r"플롭-(\d+)-", prompt)
    fn = "_AI작업실/drafts/플롭-%s-코덱스.md" % (m.group(1) if m else "x")
    out({"type": "item.started", "item": {"id": "i1", "type": "command_execution", "command": "write " + fn}})
    os.makedirs("_AI작업실/drafts", exist_ok=True)
    open(fn, "w").write("코덱스 결과\n")
    out({"type": "item.completed", "item": {"id": "i1", "type": "command_execution", "aggregated_output": "", "exit_code": 0}})
    out({"type": "item.completed", "item": {"id": "i2", "type": "agent_message", "text": "[검토]\n요약: 코덱스가 처리함\n파일: " + fn}})
else:
    assert a[a.index("-s") + 1] == "read-only"
    out({"type": "item.completed", "item": {"id": "i0", "type": "agent_message", "text": "코덱스가 답합니다"}})
out({"type": "turn.completed", "usage": {"input_tokens": 120, "cached_input_tokens": 80, "output_tokens": 30}})
