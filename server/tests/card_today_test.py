#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""알림 카드(card)·조용한 보고(quiet)·오늘 자료(/agent/today) 시험. 플롭은 임시 자리·다른 포트로 띄운다.  python3 tests/card_today_test.py"""
import json, os, subprocess, sys, tempfile, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubcard-")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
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
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1")
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 카드")
    card = {"title": "메모리가 빠듯해요", "tone": "bad", "big": {"value": "8", "unit": "%", "label": "여유"},
            "rows": [{"title": "python", "sub": "15.9GB"}, {"title": ""}, "x"], "meter": {"value": 140, "label": "여유"},
            "open": {"path": "javascript:alert(1)"}, "evil": "<script>", "stats": [{"label": "a", "value": "1"}] * 5}
    s, r = call("/agent/send", {"agent": "tidy", "text": "램 빠듯함", "kind": "alert", "card": card, "options": ["그대로", "정리"]})
    check("카드를 붙여 보낼 수 있다", s == 200)
    m = call("/state")[1]["msgs"][-1]
    c = m.get("card") or {}
    check("글은 그대로 남는다", m["text"] == "램 빠듯함")
    check("모르는 칸·빈 줄·이상한 경로는 버린다", "evil" not in c and len(c["rows"]) == 1 and "open" not in c)
    check("막대는 0~100, 숫자 칸은 3개까지", c["meter"]["value"] == 100 and len(c["stats"]) == 3)
    s, r = call("/agent/send", {"agent": "tidy", "text": "카드 없음", "card": "글"})
    check("카드가 이상하면 글만 간다", s == 200 and "card" not in call("/state")[1]["msgs"][-1])

    print("2. 조용한 보고")
    call("/agent/send", {"agent": "tidy", "text": "시뮬레이터 1대 끔", "kind": "report", "quiet": True})
    check("정해진 보고는 quiet 로 보인다", call("/state")[1]["msgs"][-1].get("quiet") is True)
    call("/agent/send", {"agent": "tidy", "text": "정리할까요", "kind": "ask", "quiet": True, "options": ["예"]})
    m = call("/state")[1]["msgs"][-1]
    check("묻는 말은 조용히 보낼 수 없다", m.get("waiting") and not m.get("quiet"))

    print("3. 오늘 자료")
    day = __import__("datetime").datetime.now().strftime("%Y-%m-%d")   # polish-1210: 8일 지난 오늘 자료는 저절로 지워져 고정 날짜는 시험이 낡음
    s, r = call("/agent/today", {"agent": "meeting", "day": day, "title": "회사",
                                 "weather": {"temp": 4.4, "low": 3, "high": 14, "text": "구름 조금"},
                                 "line": [{"time": "09:10", "end": "09:55", "title": "1-4 음악", "tag": "1교시"}, {"title": "시각 없음"}],
                                 "events": [{"title": "진로 체험", "grades": "1·3팀"}],
                                 "due": [{"title": "독서기록장 제출", "day": day, "grades": "2팀"}], "facts": [{"label": "날씨", "value": "삼겹모듬구이", "more": ["쌀밥"]}]})
    check("오늘 자료를 보낼 수 있다", s == 200 and r["day"] == day)
    t = call("/today?day=" + day)[1]
    a = [x for x in t["agents"] if x["agent"] == "meeting"][0]
    check("일정과 마감의 팀이 남는다", a["events"][0]["grades"] == "1·3팀" and a["due"][0]["grades"] == "2팀")
    check("시각 없는 줄은 세로 줄에서 뺀다", len(a["line"]) == 1 and a["weather"]["temp"] == 4)
    check("에이전트 이름·받은 시각이 붙는다", a["agent"] == "meeting" and a["label"] and a["at"])
    call("/agent/today", {"agent": "tidy", "day": day, "facts": [{"label": "메모리 여유", "value": "35%"}]})
    call("/agent/today", {"agent": "meeting", "day": day, "title": "회사", "due": []})
    t = call("/today?day=" + day)[1]
    check("같은 날 다시 보내면 그 에이전트 몫만 바뀐다", len(t["agents"]) == 2 and "line" not in [x for x in t["agents"] if x["agent"] == "meeting"][0])
    check("상태에도 오늘(이 컴퓨터의 날짜) 자료가 실린다", "today" in call("/state")[1])
    s, r = call("/agent/today", {"agent": "../x"})
    check("이상한 이름은 막는다", s == 400)
    print("모두 통과 (%d)" % ok_n)
finally:
    srv.terminate()
