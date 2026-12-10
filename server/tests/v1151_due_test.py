#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.15.1 내 할 일의 기간 시험: 기한 말 읽기, AI 가 남긴 할 일은 기간이 저절로, 사람이 정하고 바꾸고 지우기(POST /mine/:id/due).
python3 tests/v1151_due_test.py  (가짜 claude 로 몇 초)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
from datetime import date, datetime, timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub1151-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_RAM_GATE="0", HUB_PROBE="0", HUB_SELF_RESTART="0",
           HUB_SESSIONS_DIR=tmp + "/sessions", HUB_SCHED_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
for d in (WORK + "/작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "parallel": 1}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        try:
            v = fn()
        except Exception:
            v = None
        if v:
            return v
        time.sleep(0.2)
    return None


import minedue  # noqa: E402

print("1. 기한 말 읽기")
now = datetime(2026, 11, 30, 1, 40)   # 월요일
R = lambda t: minedue.read(t, now)
check("내일", R("내일") == {"day": "2026-12-01", "time": None})
check("오늘 15시", R("오늘 15시") == {"day": "2026-11-30", "time": "15:00"})
check("금요일", R("금요일") == {"day": "2026-12-04", "time": None})
check("이번 주 → 이번 주 금요일", R("이번 주") == {"day": "2026-12-04", "time": None})
check("다음 주 → 다음 주 금요일", R("다음 주까지") == {"day": "2026-12-11", "time": None})
check("토요일의 이번 주 → 그날(주말)", minedue.read("이번 주", datetime(2026, 12, 5, 10)) == {"day": "2026-12-05", "time": None})
check("12월 5일 15시", R("12월 5일 15시") == {"day": "2026-12-05", "time": "15:00"})
check("12/5", R("12/5") == {"day": "2026-12-05", "time": None})
check("2026-12-03", R("2026-12-03") == {"day": "2026-12-03", "time": None})
check("1/3 은 내년", R("1/3") == {"day": "2027-01-03", "time": None})
check("없음·빈 말은 None", R("없음") is None and R("") is None and R(" ") is None)
check("때가 아닌 말은 None", R("결과 파일을 보고 골라 주세요") is None)
check("할 일 | 설명 | 기한 나누기", minedue.split_todo("서명하기 | 인쇄해서 서명 | 금요일") == ("서명하기", "인쇄해서 서명", "금요일"))
check("기한 없는 두 칸은 그대로", minedue.split_todo("고르기 | 파일 보고 골라 | 주세요") == ("고르기", "파일 보고 골라 | 주세요", ""))
check("설명만", minedue.split_todo("고르기 | 파일을 보세요") == ("고르기", "파일을 보세요", ""))
check("화면 값 다듬기", minedue.clean({"day": "2026-12-4", "time": "9:05"}) == {"day": "2026-12-04", "time": "09:05"})
check("화면 값: 시각 없음", minedue.clean({"day": "2026-12-04", "time": None}) == {"day": "2026-12-04", "time": None})
check("화면 값: 지우기", minedue.clean({"day": None}) is None)
for bad in ({"day": "12월"}, {"day": "2026-13-01"}, {"day": "2026-12-01", "time": "25:00"}, {"when": "언젠가"}, []):
    try:
        minedue.clean(bad)
        check("틀린 값은 거절 %r" % (bad,), False)
    except ValueError:
        check("틀린 값은 거절 %r" % (bad,), True)

p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
try:
    check("서버가 켜진다", wait_for(lambda: call("/health")[0] == 200, 20))
    today = date.today()
    tom = (today + timedelta(days=1)).isoformat()

    print("2. AI 가 남긴 할 일은 기간이 저절로")
    jid = call("/capture", {"text": "기한시험 서류 정리해줘", "mode": "task"})[1]["parts"][0]["id"]
    check("일이 끝난다", wait_for(lambda: call("/jobs/%d" % jid)[1]["job"]["status"] == "done"))
    mine = {m["title"]: m for m in call("/state")[1]["mine"]}
    fri = today + timedelta(days=(4 - today.weekday()) % 7)
    sign = mine.get("서류에 서명하기")
    check("기한을 준 것: 그 날, by auto", sign and sign.get("due") == {"day": fri.isoformat(), "time": None, "by": "auto"})
    check("설명에 기한이 섞이지 않는다", sign and sign.get("note") == "인쇄해서 서명해 주세요.")
    pick = mine.get("시안 고르기")
    check("기한을 안 준 것: 내일, by auto", pick and pick.get("due") == {"day": tom, "time": None, "by": "auto"})
    bank = mine.get("은행 앱 로그인")
    check("기한이 없음이면 설명의 때(오늘 15시)", bank and bank.get("due", {}).get("time") == "15:00" and bank["due"]["by"] == "auto")

    print("3. 대화에서 생긴 할 일은 사람이 정한다")
    d = call("/capture", {"text": "마트 가서 세제 사야 해"})[1]
    mid = next(x["id"] for x in d["parts"] if x.get("mine"))
    m = next(x for x in call("/state")[1]["mine"] if x["id"] == mid)
    check("때 없는 말은 기간이 비어 있다", "due" not in m)
    c, r = call("/mine/%s/due" % mid, {"day": "2026-12-04", "time": "18:30"})
    check("정하기", c == 200 and r["due"] == {"day": "2026-12-04", "time": "18:30", "by": "me"})
    m = next(x for x in call("/state")[1]["mine"] if x["id"] == mid)
    check("state 에 보인다", m.get("due") == {"day": "2026-12-04", "time": "18:30", "by": "me"})
    c, r = call("/mine/%s/due" % mid, {"when": "내일"})
    check("말로 바꾸기", c == 200 and r["due"] == {"day": tom, "time": None, "by": "me"})
    c, r = call("/mine/%s/due" % mid, {"day": None})
    m = next(x for x in call("/state")[1]["mine"] if x["id"] == mid)
    check("지우기", c == 200 and r["due"] is None and "due" not in m)
    check("틀린 값은 400", call("/mine/%s/due" % mid, {"day": "내일"})[0] == 400)
    c, r = call("/mine/%s" % mid, {"title": "  세제  두 통 사기 "})   # minetitle-1210 제목 고치기
    m = next(x for x in call("/state")[1]["mine"] if x["id"] == mid)
    check("제목만 고치기", c == 200 and m["title"] == "세제 두 통 사기" and not m["done"])
    check("빈 제목은 400", call("/mine/%s" % mid, {"title": " "})[0] == 400)
    check("아무것도 없으면 400", call("/mine/%s" % mid, {})[0] == 400)
    c, r = call("/mine/%s" % mid, {"title": "세제 사기", "done": True})
    m = next((x for x in call("/state")[1]["mine"] if x["id"] == mid), {})
    check("제목과 끝냄을 함께", c == 200 and m.get("title") == "세제 사기" and m.get("done") is True)
    call("/mine/%s" % mid, {"done": False})
    check("없는 할 일은 404", call("/mine/m99999/due", {"day": "2026-12-04"})[0] == 404)
    c, r = call("/mine/%s/due" % sign["id"], {"day": "2026-12-10"})
    check("AI 가 정한 것도 바꿀 수 있다", c == 200 and r["due"]["by"] == "me")
    d = call("/capture", {"text": "금요일까지 서류 제출해야 함"})[1]
    got = [x for x in d.get("parts") or [] if x.get("mine")]
    check("말에 때가 있으면 그대로(by 없음 = 말에서 읽음)", got and got[0].get("due", {}).get("day") == fri.isoformat())
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    p.terminate()
    try:
        p.wait(5)
    except Exception:
        p.kill()
