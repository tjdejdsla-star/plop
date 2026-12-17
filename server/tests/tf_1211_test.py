#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""tf-1211: /health app_testflight. python3 tests/tf_1211_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="tf-1211-"))
os.makedirs(T + "/data")
os.makedirs(T + "/ios/build/tf")
json.dump({"app_src": T + "/ios"}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SIGNALS="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import server  # noqa: E402
n = 0


def check(name, cond, info=None):
    global n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", info)
        raise SystemExit(1)
    n += 1


f = T + "/ios/build/tf/testflight-결과.txt"
check("파일 없으면 빈 글", server._testflight_build() == "")
open(f, "w").write("plop TestFlight 올리기  2026-12-11 12:00  빌드 202612111200\n올렸어요. 10~20분 뒤 아이폰 TestFlight 앱에 새 빌드가 떠요.\n")
check("잘 올린 빌드 번호", server._testflight_build() == "202612111200", server._testflight_build())
time.sleep(0.02)
open(f, "w").write("plop TestFlight 올리기  2026-12-11 13:00  빌드 202612111300\n올리기가 안 됐어요. build/tf/export.log\n")
os.utime(f, (time.time() + 3, time.time() + 3))
check("실패한 판은 빈 글", server._testflight_build() == "")
print("통과 %d" % n)
