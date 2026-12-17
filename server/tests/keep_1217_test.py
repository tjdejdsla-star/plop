#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""사람이 하는 일로 들리는 말 시험(keep.py): 때가 있으면 일정, 없으면 메모. 체크하는 할 일 목록은 만들지 않는다.
python3 tests/keep_1217_test.py  (가짜 claude 로 몇 초)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub206-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_RAM_GATE="0", HUB_PROBE="0", HUB_SELF_RESTART="0",
           HUB_SESSIONS_DIR=tmp + "/sessions", HUB_SCHED_TICK="99999", HUB_MEMO_TICK="99999", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "parallel": 1}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
os.environ["HUB_DATA"] = tmp + "/data"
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


import rules  # noqa: E402

print("1. 규칙: 할 일이라고 짚은 말")
T = rules.todo
for s, want in [("할 일: 우유 사기", "우유 사기"), ("할일 서류 제출", "서류 제출"), ("할 일 목록에 추가해 줘: 거래처 상담 준비", "거래처 상담 준비"),
                ("거래처 상담 준비 할 일에 추가해 줘", "거래처 상담 준비"), ("할 일에 우유 사기 넣어 줘", "우유 사기"), ("할일 추가해줘 택배 반품", "택배 반품"),
                ("보고서 검토은 내가 할 일", "보고서 검토"), ("할 일: 보고서 써 줘", "보고서 써 줘"), ("todo: 택배 반품", "택배 반품"),
                ("다음주 할 일 보고서 검토", "보고서 검토")]:
    check("내 할 일 %r → %r" % (s, want), T(s)[0] == "mine" and rules.mine_title(s) == want and rules.is_mine(s))
check("애매하면 ask (올리되 묻는다)", T("보고서 검토 할 일")[0] == "ask" and rules.is_mine("보고서 검토 할 일"))
for s in ["할 일 뭐 남았어", "할 일 정리해 줘", "해야 할 일이 너무 많아", "이건 네가 할 일이야", "발표 자료 만들어 줘", "할 일로 올려 줘", "AI 가 할 일: 보고서"]:
    check("할 일이 아니다 %r" % s, T(s)[0] is None)
check("예전 말은 그대로: 마트 가서 세제 사야 해", rules.is_mine("마트 가서 세제 사야 해") and not rules.is_mine("안내문 만들어 줘"))

import keep  # noqa: E402
from datetime import datetime, timedelta  # noqa: E402

print("1-2. 때 읽기와 알릴 때")
now = datetime(2026, 11, 30, 10, 0)   # 월요일
for s, want in [("내일", ("2026-12-01", None)), ("금요일 3시", ("2026-12-04", "15:00")), ("12월 10일 15시", ("2026-12-10", "15:00")),
                ("12/5", ("2026-12-05", None)), ("2026-12-05", ("2026-12-05", None)), ("2026-12-05 15:00", ("2026-12-05", "15:00"))]:
    got = keep.read(s, now)
    check("%r → %s" % (s, want), got and (got["day"], got["time"]) == want)
check("없음·빈 글은 때가 아니다", keep.read("없음", now) is None and keep.read("", now) is None and keep.read("2026-13-40", now) is None)
A = lambda d, t=None: keep.remind_at({"day": d, "time": t}, now)
check("시각이 있으면 30분 전", A("2026-12-01", "15:00") == datetime(2026, 12, 1, 14, 30))
check("30분이 안 남았으면 그 시각", A("2026-11-30", "10:20") == datetime(2026, 11, 30, 10, 20))
check("날짜만 있으면 그날 아침 8시", A("2026-12-01") == datetime(2026, 12, 1, 8, 0))
check("오늘이고 아침이 지났으면 저녁 6시", A("2026-11-30") == datetime(2026, 11, 30, 18, 0))
check("지난 때는 알리지 않는다", A("2026-11-29") is None and A("2026-11-30", "9:00") is None)

# 할 일 목록이 있던 판의 자료: 열려 있던 두 가지가 켤 때 한 번 옮겨져야 한다
import sqlite3, store  # noqa: E402
far = (datetime.now() + timedelta(days=3)).strftime("%Y-%m-%d")
st0 = store.Store(tmp + "/data/hub.db")
old = [st0.add_mine("옛 우산 사기", quiet=True), st0.add_mine("옛 치과 가기", quiet=True)]
st0.x("UPDATE mine SET due=? WHERE id=?", (json.dumps({"day": far, "time": "15:00"}), old[1]))
chk = st0.add_mine("새 화면 켜 보기", quiet=True)
st0.x("UPDATE mine SET kind='check' WHERE id=?", (chk,))
st0.db.close()

p = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=open(tmp + "/server.log", "w"), stderr=subprocess.STDOUT)
try:
    check("서버가 켜진다", wait_for(lambda: call("/health")[0] == 200, 20))
    state = lambda: call("/state")[1]
    sched = lambda: {(x.get("event") or {}).get("title") or x["text"]: x for x in state()["schedule"]}
    memos = lambda: [m["title"] for m in call("/memos?state=all")[1]["items"]]

    print("2. 옛 할 일은 지우지 않고 옮긴다")
    check("때가 있던 것은 일정으로", (sched().get("옛 치과 가기") or {}).get("event") == {"title": "옛 치과 가기", "day": far, "time": "15:00"})
    check("때가 없던 것은 메모로", any("옛 우산 사기" in m for m in memos()))
    check("확인할 것만 남는다", [m["title"] for m in state()["mine"]] == ["새 화면 켜 보기"])

    print("3. 때가 있는 말은 일정으로")
    c, d = call("/capture", {"text": "내일 오후 3시에 책 반납"})
    tom = (datetime.now() + timedelta(days=1)).strftime("%Y-%m-%d")
    check("갈 곳은 일정, 일은 없다", c == 200 and d["route"]["to"] == "schedule" and d["parts"] == [])
    check("달력에 보일 날과 시각", d["schedule"][0]["event"] == {"title": "책 반납", "day": tom, "time": "15:00"} and d["schedule"][0]["next"][11:16] == "14:30")
    check("무엇을 적었는지 답한다", any("일정에 적었어요" in x["text"] and "책 반납" in x["text"] for x in state()["talk"]))
    c, d = call("/capture", {"text": "내일 3시 치과 기억해 줘"})
    check("기억해 달라는 말도 때가 있으면 일정", d["route"]["to"] == "schedule" and "치과" in sched())

    print("4. 때가 없는 말은 메모로")
    d = call("/capture", {"text": "할 일: 우유 사기, 서류 제출"})[1]
    check("일은 만들지 않는다", d["parts"] == [] and d.get("memo") == "add")
    check("늘어놓은 것 모두 메모에", all(any(w in m for m in memos()) for w in ("우유 사기", "서류 제출")))
    check("확인할 것에는 쌓이지 않는다", len(state()["mine"]) == 1)
    check("미리 보기도 메모로", call("/guess", {"text": "할 일: 택배 반품"})[1]["to"] == "memo")

    print("5. 잘못 간 일을 일정·메모로 옮기기 (옛 앱의 mine 도)")
    for name, word in (("keep", "모레 2시 거래처 안내문 써 줘"), ("mine", "모레 4시 발표 대본 써 줘")):
        j = call("/capture", {"text": word, "mode": "task"})[1]["parts"][0]["id"]
        c, r = call("/reroute", {"job": j, "to": name})
        check("to %s" % name, c == 200 and r["kept"]["to"] == "schedule")

    print("6. 대화 AI 가 적어 두기로 가른 말")
    jobs = len(state()["jobs"]) + len(state()["done"])
    for word, want in (("적기만 은행 볼일", ["메모에 담았어요"]), ("적고답 세탁소 몇 시까지 해?", ["8시까지", "일정에 적었어요", "메모에 담았어요"])):
        r = call("/capture", {"text": word, "mode": "auto"})[1]
        rid = r["talk"]["reply_id"]
        got = wait_for(lambda: next((x for x in state()["talk"] if x["id"] == rid and x["done"]), None))
        check("%s: 적은 곳을 답한다" % word[:3], got and all(w in got["text"] for w in want) and "[적어" not in got["text"])
    check("일로 올리지 않는다", len(state()["jobs"]) + len(state()["done"]) == jobs)
    check("일정과 메모에 있다", "세탁소 들르기" in sched() and any("은행 볼일" in m for m in memos()))

    print("7. 없앤 주소")
    for path in ("/mine/m1/due", "/mine/m1/hand", "/todo/choose"):
        check(path, call(path, {"key": "x"})[0] == 404)
    c, r = call("/mine/m%d" % chk, {"done": True})
    check("확인할 것은 그대로 끝낼 수 있다", c == 200 and all(m["done"] for m in state()["mine"]))
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    p.terminate()
    try:
        p.wait(5)
    except Exception:
        p.kill()
