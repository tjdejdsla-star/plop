#!/usr/bin/env python3
"""휴대폰 폭과 컴퓨터가 같은 서버를 볼 때(turn-1223): 한쪽에서 답하거나 X 를 누르면 다른 쪽 내 차례에서도 빠지고, 되돌리면 두 쪽 다 다시 나온다.
python3 tests/inbox_sync_test.py   (AI 는 fake_shop.py, 화면은 inbox_sync_browser.cjs)"""
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import Shop  # noqa: E402
from _tools import Check  # noqa: E402

check = Check(stop=False)
with Shop() as s:
    s.call("/firstrun", {"done": True})   # 처음 안내를 마친 plop
    looked, talked = s.put("배치"), s.put("소개")
    s.finished(looked), s.running(talked)
    see, read, push = s.turn(s.thread(looked)), s.ask(talked, "Bash", {"command": "open -a Preview"}), s.ask(talked, "Bash", {"command": "git push origin main"})
    refs = {"see": see["ref"], "read": "ask:%d" % read["id"], "push": "ask:%d" % push["id"]}
    r = subprocess.run(["node", HERE + "/inbox_sync_browser.cjs", "http://127.0.0.1:%d" % s.port, json.dumps(refs)], timeout=90, capture_output=True, text=True)
    print(r.stdout + r.stderr[-1500:])
    check("두 화면이 서로 맞음", r.returncode == 0)
    check("이번만 허락이 서버에 닿음", s.asked(read["id"]) == "allowed")
    check("이번만으로 바꾼 것은 기억하지 않음", s.ask(talked, "Bash", {"command": "open -a Preview"})["status"] == "pending")
    s.call("/ask/%d" % (push["id"] + 1), {"allow": False})
    check("취소한 올리기는 허락되지 않음", s.asked(push["id"]) == "pending")
    left = [t["need"]["ref"] for t in s.inbox()["me"]]
    check("서버의 내 차례에 남은 것은 그 하나", s.inbox()["count"] == 1 and left == [refs["push"]], left)
print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad or ""))
sys.exit(1 if check.bad else 0)
