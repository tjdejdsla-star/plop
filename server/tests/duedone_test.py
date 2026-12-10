#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""학교 마감 끝냄 표시(duedone.py) 시험. 플롭은 임시 자리·다른 포트로 띄운다.  python3 tests/duedone_test.py"""
import json, os, subprocess, sys, tempfile, urllib.request, urllib.error
from datetime import datetime
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubdue-")
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/plop/작업실")
os.makedirs(tmp + "/data")
ok_n = 0
TODAY = datetime.now().strftime("%Y-%m-%d")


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
    s, _ = call("/agent/today", {"agent": "classroom", "day": TODAY, "title": "학교", "due": [
        {"title": "원서접수", "day": TODAY, "key": "evt1", "cal": "c1@group.calendar.google.com"},
        {"title": "독서기록장 제출", "day": TODAY},
        {"title": "보고서", "day": TODAY, "sub": "할 일", "key": "todo:3"}]})
    check("오늘 자료에 key·cal 을 실어 보낼 수 있다", s == 200)
    due = call("/state")[1]["today"]["agents"][0]["due"]
    check("key 는 그대로, 없으면 날|제목", [d["key"] for d in due] == ["evt1", TODAY + "|독서기록장 제출", "todo:3"])
    check("처음엔 끝낸 것 없음", not any(d.get("done") for d in due) and call("/state")[1].get("dueDone") == [])

    s, r = call("/due/done", {"agent": "classroom", "key": "evt1", "title": "원서접수", "day": TODAY, "cal": "c1@group.calendar.google.com", "done": True})
    check("끝냄 표시", s == 200 and r["done"] is True)
    st = call("/state")[1]
    check("state.dueDone 에 실림", [d["key"] for d in st["dueDone"]] == ["evt1"] and st["dueDone"][0]["title"] == "원서접수")
    check("오늘 자료 줄에 done", [bool(d.get("done")) for d in st["today"]["agents"][0]["due"]] == [True, False, False])
    check("/today 에도", call("/today")[1]["agents"][0]["due"][0].get("done") is True)

    s, r = call("/agent/due/done?agent=classroom")
    check("에이전트가 받아 감(캘린더 id 함께)", s == 200 and r["items"][0]["cal"].startswith("c1@") and r["items"][0]["done"] is True)

    call("/due/done", {"agent": "classroom", "key": TODAY + "|독서기록장 제출", "title": "독서기록장 제출", "day": TODAY, "done": True})
    check("key 없던 것도 날|제목으로", call("/state")[1]["today"]["agents"][0]["due"][1].get("done") is True)

    s, r = call("/due/done", {"agent": "classroom", "key": "evt1", "title": "원서접수", "day": TODAY, "done": False})
    st = call("/state")[1]
    check("되돌리기", r["done"] is False and [d["key"] for d in st["dueDone"]] == [TODAY + "|독서기록장 제출"])
    check("되돌린 것도 에이전트에겐 done=false 로", any(i["key"] == "evt1" and i["done"] is False for i in call("/agent/due/done?agent=classroom")[1]["items"]))

    check("이상한 agent 거절", call("/due/done", {"agent": "../x", "key": "a", "title": "b"})[0] == 400)
    check("제목 없으면 거절", call("/due/done", {"agent": "classroom", "key": "a"})[0] == 400)
    check("에이전트 이름 틀리면 거절", call("/agent/due/done?agent=../x")[0] == 400)
    print("모두 %d개 통과" % ok_n)
finally:
    srv.terminate()
