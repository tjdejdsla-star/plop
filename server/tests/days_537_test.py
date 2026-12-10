#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-537 학사일정과 여러 날 보기 시험 (haksa.py, card.clean_today 의 events·school).
가짜 나이스(열쇠 없이 5줄까지만 주는 것)를 띄우고 plop 을 임시 자리·다른 포트로 띄운다.  python3 tests/days_537_test.py"""
import json, os, subprocess, sys, tempfile, threading, time, urllib.parse, urllib.request, urllib.error
from datetime import date, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
tmp = tempfile.mkdtemp(prefix="hubdays-")
PORT, NPORT = 8991, 8992
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/plop/작업실")
os.makedirs(tmp + "/data")
ok_n = 0
T = date.today()


def k(n):
    return (T + timedelta(days=n)).isoformat()


# 가짜 나이스: 오늘+1 ~ 오늘+10 에 8건(한 기간으로 물으면 5줄만 와서 나눠 물어야 다 받는다), 오늘+20 은 쉬는 날
EVENTS = [(k(1), "2학년 정기고사", ("N", "Y", "N"), "해당없음"), (k(2), "2학년 정기고사", ("N", "Y", "N"), "해당없음"),
          (k(3), "자치회의", ("Y", "Y", "Y"), "해당없음"), (k(4), "동아리 발표회", ("Y", "Y", "Y"), "해당없음"),
          (k(5), "진로활동", ("Y", "N", "N"), "해당없음"), (k(6), "학교 축제", ("Y", "Y", "Y"), "해당없음"),
          (k(7), "방학안전교육", ("Y", "Y", "Y"), "해당없음"), (k(9), "토요휴업일", ("Y", "Y", "Y"), "해당없음"),
          (k(10), "졸업식", ("N", "N", "Y"), "해당없음"), (k(20), "겨울방학", ("Y", "Y", "Y"), "휴업일")]
CALLS = []


class Neis(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        q = {a: b[0] for a, b in urllib.parse.parse_qs(u.query).items()}
        CALLS.append(u.path)
        if u.path.endswith("/schoolInfo"):
            body = {"schoolInfo": [{"head": [{"list_total_count": 1}]}, {"row": [{"ATPT_OFCDC_SC_CODE": "B10", "SD_SCHUL_CODE": "7000001",
                                                                                 "SCHUL_NM": "가나중학교", "SCHUL_KND_SC_NM": "중학교", "ORG_RDNMA": "서울"}]}]}
        else:
            a, b = q["AA_FROM_YMD"], q["AA_TO_YMD"]
            hit = [e for e in EVENTS if a <= e[0].replace("-", "") <= b]
            rows = [{"AA_YMD": e[0].replace("-", ""), "EVENT_NM": e[1], "ONE_GRADE_EVENT_YN": e[2][0], "TW_GRADE_EVENT_YN": e[2][1],
                     "THREE_GRADE_EVENT_YN": e[2][2], "SBTR_DD_SC_NM": e[3]} for e in hit]
            body = {"SchoolSchedule": [{"head": [{"list_total_count": len(rows)}, {"RESULT": {"CODE": "INFO-000"}}]}, {"row": rows[:5]}]} if rows \
                else {"RESULT": {"CODE": "INFO-200", "MESSAGE": "해당하는 데이터가 없습니다."}}
        out = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(out)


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


def days(a, b):
    return call("/days?from=%s&to=%s" % (a, b))


neis = ThreadingHTTPServer(("127.0.0.1", NPORT), Neis)
threading.Thread(target=neis.serve_forever, daemon=True).start()
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1",
           HUB_NEIS_URL="http://127.0.0.1:%d/hub" % NPORT)
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 오늘 자료의 events·school 다듬기")
    import card
    o = card.clean_today({"events": [{"title": "학부모 상담", "time": "15:00", "end": "16:00"}, {"title": "겨울방학", "off": True},
                                     {"title": ""}, "x"] + [{"title": "e%d" % i} for i in range(40)],
                          "school": {"office": "B10", "code": "7132148", "name": "가나중"}})
    check("시각 있는 일정·하루 종일·쉬는 날이 남고 빈 것은 버린다", o["events"][0]["time"] == "15:00" and o["events"][1] == {"title": "겨울방학", "off": True})
    check("일정은 20개까지", len(o["events"]) == 20)
    check("학교 번호는 모양이 맞을 때만", o["school"]["code"] == "7132148" and "school" not in card.clean_today({"school": {"office": "x", "code": "1"}}))

    print("2. 학교를 모를 때")
    s, r = days(k(0), k(6))
    check("여러 날을 한 번에 받는다", s == 200 and len(r["days"]) == 7 and r["days"][0]["day"] == k(0))
    check("학교를 모르면 학사일정은 비어 있고 나이스에 묻지 않는다", not r["school"]["on"] and all(d["haksa"] == [] for d in r["days"]) and not CALLS)
    check("기간이 틀리면 막는다", days(k(5), k(0))[0] == 400 and days(k(0), k(70))[0] == 400 and call("/days?from=x&to=y")[0] == 400)

    print("3. 에이전트가 학교와 일정을 알려 줄 때")
    s, r = call("/agent/today", {"agent": "classroom", "day": k(1), "title": "학교", "school": {"office": "B10", "code": "7000001", "name": "가나중학교"},
                                 "line": [{"time": "09:10", "end": "09:55", "tag": "1교시", "title": "1-1 미술"}],
                                 "events": [{"title": "학년 협의회", "time": "15:30"}, {"title": "수행평가 주간"}]})
    check("받는다", s == 200)
    s, r = call("/school")
    check("에이전트가 알려 준 학교를 쓴다", r["on"] and r["src"] == "agent" and r["name"] == "가나중학교")
    s, r = days(k(0), k(12))
    d1 = r["days"][1]
    a = [x for x in d1["agents"] if x["agent"] == "classroom"][0]
    check("그날 에이전트 일정이 그대로 온다", a["events"][0]["title"] == "학년 협의회" and a["line"][0]["tag"] == "1교시" and "school" not in a)
    end = time.time() + 10
    while time.time() < end:
        s, r = days(k(0), k(12))
        if not r["filling"] and r["days"][10]["haksa"]:
            break
        time.sleep(0.3)
    H = {d["day"]: d["haksa"] for d in r["days"]}
    check("나이스 학사일정이 날마다 붙는다(5줄 넘는 기간은 나눠 물음)",
          [x["title"] for x in H[k(1)]] == ["2학년 정기고사"] and H[k(4)][0]["title"] == "동아리 발표회" and H[k(10)][0]["title"] == "졸업식")
    check("학년만의 일은 학년이, 전교 일은 학년 없이", H[k(1)][0]["grades"] == "2학년" and "grades" not in H[k(3)][0] and H[k(10)][0]["grades"] == "3학년")
    check("토요휴업일은 뺀다", H[k(9)] == [])
    n = len(CALLS)
    days(k(0), k(12))
    time.sleep(0.5)
    check("받아 둔 날은 다시 묻지 않는다", len(CALLS) == n)
    check("하루 보기(/today)와 상태(state.today)에도 붙는다", call("/today?day=" + k(4))[1]["haksa"][0]["title"] == "동아리 발표회" and "haksa" in call("/state")[1]["today"])

    print("4. 설정으로 학교 정하기")
    s, r = call("/school/find?q=" + urllib.parse.quote("가나"))
    check("학교 이름으로 찾는다", s == 200 and r["items"][0]["code"] == "7000001")
    check("모양이 틀린 학교는 막는다", call("/school", {"office": "서울", "code": "1"})[0] == 400)
    s, r = call("/school", {"office": "B10", "code": "7000001", "name": "가나중학교"})
    check("설정에 적으면 설정이 먼저다", s == 200 and call("/school")[1]["src"] == "config")
    end = time.time() + 10
    while time.time() < end:
        s, r = days(k(18), k(22))
        if not r["filling"] and r["days"][2]["haksa"]:
            break
        time.sleep(0.3)
    check("쉬는 날은 off 로 온다", r["days"][2]["haksa"] == [{"title": "겨울방학", "off": True}])
    print("모두 통과 (%d)" % ok_n)
finally:
    srv.terminate()
    neis.shutdown()
