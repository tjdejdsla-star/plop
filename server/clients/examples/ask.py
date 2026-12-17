# -*- coding: utf-8 -*-
"""예 1: 맡기고 끝날 때까지 기다려 결과 글 받기.  python3 clients/examples/ask.py "오늘 할 일 세 줄로 정리해 줘" """
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plop  # noqa: E402

p = plop.Plop()
jid = p.submit(" ".join(sys.argv[1:]) or "plop 이 잘 켜져 있는지 한 줄로 답해 줘")
if jid is None:
    print("대화로 받았어요(일 번호 없음).")
    sys.exit(0)
job = p.wait(jid, timeout=900)
r = p.result(jid)
print("%d번 %s · %s" % (jid, r["status"], r["title"]))
print(r["text"] or r["summary"] or r["error"])
sys.exit(0 if r["status"] == "done" else 1)
