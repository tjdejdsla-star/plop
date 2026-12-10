#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""relocate-1203 시험용 가짜 Claude: 대화(바로 답하기) 몇 가지만 직접 답하고, 나머지는 fake_dispatch.py 그대로."""
import json, os, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
data = sys.stdin.read()
a = sys.argv[1:]
prompt = data if data.strip() else (a[a.index("-p") + 1] if "-p" in a else "")
got = prompt.split("[받은 말]")[-1]
ANS = [("따로시험", "[일로 넘김] [따로] 주제=앱 앱 설정 화면 고쳐줘"),
       ("섞어따로", "물주기는 아침 8시로 돼 있어요.\n[일로 넘김] [따로] 주제=앱 앱 아이콘 바꿔줘"),
       ("통째따로", "[일로 넘김] [따로]"),
       ("이어시험", "[일로 넘김]"),
       ("zfbwhole", "[플롭 피드백]"),
       ("zfb", "[플롭 피드백] 주제=플롭 대화창 글씨 키워줘")]
hit = next((ans for k, ans in ANS if k in got), None) if "--include-partial-messages" in a else None
if hit is None:
    p = subprocess.run([sys.executable, os.path.join(HERE, "fake_dispatch.py")] + a, input=data, capture_output=True, text=True)
    sys.stdout.write(p.stdout)
    sys.stderr.write(p.stderr)
    sys.exit(p.returncode)
U = {"input_tokens": 10, "output_tokens": 5}


def out(d):
    print(json.dumps(d, ensure_ascii=False), flush=True)


out({"type": "system", "subtype": "init", "session_id": "talk-reloc"})
for i in range(0, len(hit), 4):
    out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": hit[i:i + 4]}}})
    time.sleep(0.03)
out({"type": "result", "subtype": "success", "is_error": False, "result": hit, "usage": U, "total_cost_usd": 0.01, "duration_ms": 300, "num_turns": 1})
