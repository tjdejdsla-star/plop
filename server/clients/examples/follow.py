# -*- coding: utf-8 -*-
"""예 2: 이미 맡긴 일이 하는 말을 줄마다 따라 보기.  python3 clients/examples/follow.py 123 [거를 말]"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import plop  # noqa: E402

if len(sys.argv) < 2 or not sys.argv[1].isdigit():
    sys.exit("일 번호를 주세요. 예: python3 follow.py 123")
p = plop.Plop()
for line in p.follow(int(sys.argv[1]), filt=" ".join(sys.argv[2:])):
    print(line, flush=True)
print("--- %s" % p.job(int(sys.argv[1])).get("status"))
