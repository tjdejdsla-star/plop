#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""예약 조각 시험: 예약과 반복, 하루 정리.  python3 tests/v113_schedule_test.py
1~3은 서버 없이(때 읽기), 4부터는 가짜 Claude 로 서버를 띄워 실제로 때가 되면 도는지 본다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error
from datetime import datetime, timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub113-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
os.makedirs(tmp + "/data", exist_ok=True)
with open(tmp + "/data/config.json", "w") as _f:
    _f.write('{"dispatch": {"talk_lines": false}}')   # 대화를 줄로 나누는 AI 는 제 박자로 돌아서 AI 부른 횟수를 흔든다
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", FAKE_PLAN_DELAY="0.1", HUB_SCHED_TICK="0.3", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
os.makedirs(WORK)
os.makedirs(tmp + "/data", exist_ok=True)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None, raw=False):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            data = r.read()
            return r.status, (data.decode("utf-8") if raw else json.loads(data)), dict(r.headers)
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}"), {}


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def state():
    return call("/state")[1]


def db(sql, args=()):
    """시험에서 시계를 돌리는 대신 저장소의 때를 고친다 (서버와 같은 파일, WAL)."""
    con = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    try:
        cur = con.execute(sql, args)
        rows = cur.fetchall()
        con.commit()
        return rows
    finally:
        con.close()


def talk_text(rid):
    return wait_for(lambda: next((x["text"] for x in state()["talk"] if x["id"] == rid and x["done"]), None))


def plop_msgs():
    return [m for m in state()["msgs"] if m["agent"] == "plop" and m["from"] == "agent"]


sys.path.insert(0, HUB)
os.environ["HUB_DATA"], os.environ["HUB_WORK_DIR"] = tmp + "/data", WORK
import when  # noqa: E402

NOW = datetime(2026, 11, 28, 13, 46)   # 토요일 낮


def f(text, now=NOW):
    return when.find(text, now)


print("1. 때가 붙은 부탁을 알아듣는다 (서버 없이)")
r = f("내일 아침 8시에 날씨 알려 줘")
check("내일 아침 8시에 … → 한 번, 내일 08:00, 남은 글", r and r["rule"] == {"type": "once"} and r["next"] == datetime(2026, 11, 29, 8, 0) and r["rest"] == "날씨 알려 줘")
check("읽은 때를 사람 말로 돌려준다: " + r["say"], r["say"] == "내일(11월 29일 일요일) 오전 8시")
r = f("매주 월요일마다 주간 학습 안내 초안 만들어 줘")
check("매주 월요일마다 … → 주마다 월요일, 때를 안 말하면 오전 8시", r and r["rule"] == {"type": "weekly", "days": [0], "at": "08:00"} and r["next"] == datetime(2026, 11, 30, 8, 0))
r = f("평일에는 아침 7시 30분에 오늘 일정 알려 줘")
check("평일에는 아침 7시 30분에 … → 월~금 07:30", r and r["rule"] == {"type": "weekly", "days": [0, 1, 2, 3, 4], "at": "07:30"} and r["rest"] == "오늘 일정 알려 줘")
r = f("매달 말일 저녁 6시에 이번 달 정리해 줘")
check("매달 말일 저녁 6시 → 달마다 말일 18:00, 첫 차례 11월 30일", r and r["rule"] == {"type": "monthly", "day": -1, "at": "18:00"} and r["next"] == datetime(2026, 11, 30, 18, 0))
r = f("30분 뒤에 회의 자료 정리해 줘")
check("30분 뒤에 … → 지금부터 30분 뒤", r and r["next"] == datetime(2026, 11, 28, 14, 16) and r["rest"] == "회의 자료 정리해 줘")
r = f("2시간마다 메일 확인해 줘")
check("2시간마다 … → 120분 간격", r and r["rule"] == {"type": "every", "min": 120})
check("너무 잦은 되풀이(10분마다)는 받지 않는다", f("10분마다 메일 확인해 줘") is None)
r = f("주간 안내 초안을 매주 월요일 8시에 만들어 줘")
check("때가 글 가운데 있어도 되풀이는 알아듣는다", r and r["rule"]["type"] == "weekly" and r["rest"] == "주간 안내 초안을 만들어 줘")
r = f("날씨 알려 줘 내일 아침 8시")
check("때가 글 끝에 있어도 알아듣는다", r and r["next"] == datetime(2026, 11, 29, 8, 0) and r["rest"] == "날씨 알려 줘")
r = f("월요일이랑 목요일마다 8시에 알려 줘")
check("요일 여럿", r and r["rule"]["days"] == [0, 3] and r["rest"] == "알려 줘")
r = f("매주 화목 8시에 준비물 알려 줘")
check("매주 화목", r and r["rule"]["days"] == [1, 3])
check("오전·오후를 안 말한 9시는 지난 오전 대신 오늘 밤 9시", f("9시에 뉴스 정리해 줘")["next"] == datetime(2026, 11, 28, 21, 0))
check("3시는 오후 3시", f("3시에 뉴스 정리해 줘")["next"] == datetime(2026, 11, 28, 15, 0))
check("이미 지난 때는 내일로", f("오전 9시에 뉴스 정리해 줘")["next"] == datetime(2026, 11, 29, 9, 0))
check("밤 12시는 다음 날 0시", f("밤 12시에 백업 확인해 줘")["next"] == datetime(2026, 11, 29, 0, 0))
check("금요일 3시 → 다가오는 금요일", f("금요일 3시에 주간 정리해 줘")["next"] == datetime(2026, 12, 4, 15, 0))
check("다음 주 월요일 오전 10시", f("다음 주 월요일 오전 10시에 안내문 초안 써 줘")["next"] == datetime(2026, 11, 30, 10, 0))
check("12월 3일 오후 2시", f("12월 3일 오후 2시에 회의록 양식 만들어 줘")["next"] == datetime(2026, 12, 3, 14, 0))
check("해를 넘기는 날짜 (1월 5일)", f("1월 5일 오전 9시에 새 학기 계획 정리해 줘")["next"] == datetime(2027, 1, 5, 9, 0))
check("아침마다 → 매일 08:00", f("아침마다 날씨 알려 줘")["rule"] == {"type": "daily", "at": "08:00"})
check("21:30 처럼 적어도", f("21:30에 정리해 줘")["next"] == datetime(2026, 11, 28, 21, 30))
r = f("주간 안내 초안 만들기 월요일로 예약해 줘")
check("\"예약해 줘\"가 있으면 때 없이 날만 말해도 (오전 8시)", r and r["next"] == datetime(2026, 11, 30, 8, 0) and r["rest"] == "주간 안내 초안 만들기")

print("2. 때가 내용을 꾸미는 말이면 예약으로 보지 않는다")
for t in ["내일 9시 회의 자료 만들어 줘", "내일 모임 자료 만들어 줘", "3시에 있는 회의 자료 만들어 줘", "내일 8시까지 보고서 써 줘",
          "매일 8시까지 출석부 정리해 줘", "매일 일기 쓰는 방법 알려 줘", "오늘 3시에 뭐 했어?", "내일 아침에 먹을 식단 짜 줘", "회의 30분 후 정리본 만들어 줘",
          "30분 뒤 회의 자료 만들어 줘", "3시부터 5시까지 회의 일정 넣어 줘", "2시간 동안 할 수 있는 활동 알려 줘", "8시 뉴스 요약해 줘",
          "3일 치 식단 짜 줘", "식당 예약 취소 방법 알려 줘", "2월 30일 9시에 알려 줘", "25시에 알려 줘", "오늘 1시에 알려 줘", "한시적 규정 정리해 줘"]:
    check("예약 아님: " + t, f(t) is None)

print("3. 다음 차례 셈과 읽는 말")
check("31일을 고른 달마다는 짧은 달에 말일로", when.next_after({"type": "monthly", "day": 31, "at": "09:00"}, datetime(2027, 2, 1, 0, 0)) == datetime(2027, 2, 28, 9, 0))
check("주마다: 오늘 그 시각이 지났으면 다음 주", when.next_after({"type": "weekly", "days": [5], "at": "08:00"}, NOW) == datetime(2026, 12, 5, 8, 0))
check("매일: 오늘 남았으면 오늘", when.next_after({"type": "daily", "at": "21:00"}, NOW) == datetime(2026, 11, 28, 21, 0))
check("틀린 규칙은 None", when.next_after({"type": "weekly", "days": [], "at": "08:00"}, NOW) is None and when.next_after({"type": "once"}, NOW) is None)
check("읽는 말", when.say_rule({"type": "weekly", "days": [0, 2], "at": "07:30"}) == "매주 월·수요일 오전 7시 30분" and when.say_rule({"type": "every", "min": 90}) == "90분마다")
check("글 전체가 때인 것 읽기", when.read("저녁 9시", NOW)["next"] == datetime(2026, 11, 28, 21, 0) and when.read("매주 금요일 오후 4시", NOW)["rule"]["days"] == [4])
check("날짜 글자도 받는다", when.read("2026-12-01T08:00", NOW)["next"] == datetime(2026, 12, 1, 8, 0) and when.read("2020-01-01T08:00", NOW) is None)
check("때가 아닌 글은 None", when.read("아무 말이나", NOW) is None and when.read("내일 아침 8시에 날씨", NOW) is None)

def _h():
    try:
        return call("/health")[0] == 200
    except Exception:
        return False


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
# polish-1210 포트(8973)를 v113_test·v116_drafts 시험도 써서 잡혀 있으면 서버는 다음 포트로 켜지고, 남의 서버에 물을 수 있었다 → 실제로 연 포트(data/port)로
_pf = wait_for(lambda: os.path.exists(tmp + "/data/port") and open(tmp + "/data/port").read().strip(), 15)
if _pf:
    BASE = "http://127.0.0.1:%d" % int(_pf)
check("서버가 켜진다", wait_for(_h, 15))
try:
    print("4. 받은 글에서 예약을 적는다")
    st = state()
    check("state 에 schedule 과 daily 가 있다", isinstance(st.get("schedule"), list) and st.get("daily", {}).get("on") is True and st["daily"]["at"] == "21:00")
    check("하루 정리가 예약 한 줄로 들어 있다", len(st["schedule"]) == 1 and st["schedule"][0]["kind"] == "daily" and st["schedule"][0]["repeat"])
    c, d, _ = call("/capture", {"text": "내일 아침 8시에 날씨 알려 줘"})
    check("때가 붙은 부탁은 지금 일로 만들지 않는다", c == 200 and d["parts"] == [] and len(d.get("schedule") or []) == 1)
    sid1 = d["schedule"][0]["id"]
    t = talk_text(d["talk"]["reply_id"])
    check("무엇을 언제 하기로 했는지 바로 답한다: " + t.split("\n")[0], "예약했어요" in t and "오전 8시" in t and "날씨 알려 줘" in t and "%d번 예약 취소" % sid1 in t)
    st = state()
    check("일 목록은 비어 있고 예약에 보인다", not st["jobs"] and any(x["id"] == sid1 and x["text"] == "날씨 알려 줘" and not x["repeat"] for x in st["schedule"]))
    c, d, _ = call("/capture", {"text": "매주 월요일 8시에 주간 학습 안내 초안 만들어 줘"})
    sid2 = d["schedule"][0]["id"]
    check("되풀이 예약", d["parts"] == [] and d["schedule"][0]["repeat"] and d["schedule"][0]["say"] == "매주 월요일 오전 8시")
    c, d, _ = call("/capture", {"text": "내일 9시 회의 자료 만들어 줘", "mode": "task"})
    check("때가 내용인 부탁은 그대로 지금 일이 된다", len(d["parts"]) == 1 and not d.get("schedule"))
    c, d, _ = call("/capture", {"text": "내일 3시에 병원 가야 해"})
    check("내가 직접 하는 일은 그때 시키는 예약이 아니라 일정으로", d["parts"] == [] and d["schedule"][0]["kind"] == "remind" and d["schedule"][0]["event"]["time"] == "15:00")
    c, d, _ = call("/capture", {"text": "내일 9시에 회의 있어"})
    check("부탁이 아닌 말은 그때 시키지 않고 일정으로", d["parts"] == [] and d["schedule"][0]["kind"] == "remind" and d["schedule"][0]["event"]["title"].startswith("회의"))
    c, d, _ = call("/capture", {"text": "모레 오전 9시에 학급 소식 초안 써 줘\n지금 출석부 양식 만들어 줘"})
    check("여러 줄이면 때가 붙은 줄만 예약하고 나머지는 지금 한다", len(d.get("schedule") or []) == 1 and len(d["parts"]) == 1 and "출석부" in d["parts"][0]["raw"])
    sid3 = d["schedule"][0]["id"]
    wait_for(lambda: not state()["jobs"], 30)

    print("5. 예약을 말로 보고 지운다 (AI 없이)")
    runs0 = db("SELECT COUNT(*) FROM runs")[0][0]
    c, d, _ = call("/capture", {"text": "예약 뭐 있어?"})
    t = talk_text(d["talk"]["reply_id"])
    check("예약 목록을 답한다", d["parts"] == [] and "%d번" % sid1 in t and "날씨 알려 줘" in t and "매주 월요일" in t and "하루 정리" in t)
    c, d, _ = call("/capture", {"text": "%d번 예약 취소" % sid3})
    t = talk_text(d["talk"]["reply_id"])
    check("번호로 지운다: " + t, "지웠어요" in t and not any(x["id"] == sid3 for x in state()["schedule"]))
    c, d, _ = call("/capture", {"text": "99번 예약 취소"})
    check("없는 번호면 없다고 하고 목록을 보여 준다", "99번 예약은 없어요" in talk_text(d["talk"]["reply_id"]))
    c, d, _ = call("/capture", {"text": "예약 취소"})
    check("여럿인데 번호 없이 지우라고 하면 어느 것인지 묻는다", "번호로 말해 주세요" in talk_text(d["talk"]["reply_id"]) and len(state()["schedule"]) == 5)
    check("이런 말들에 AI 를 부르지 않았다", db("SELECT COUNT(*) FROM runs")[0][0] == runs0)
    c, d, _ = call("/capture", {"text": "식당 예약 취소 방법 알려 줘"})
    check("예약이라는 말이 든 보통 물음은 가로채지 않는다", not d.get("schedule") and d.get("talk") and "지웠어요" not in talk_text(d["talk"]["reply_id"]))

    print("6. 주소로 만들고 고친다")
    c, d, _ = call("/schedule", {"text": "분기 보고서 초안 써 줘", "when": "매달 1일 오전 9시"})
    check("POST /schedule {text, when}", c == 200 and d["item"]["say"] == "매달 1일 오전 9시" and "예약했어요" in d["say"])
    sid4 = d["item"]["id"]
    check("when 을 못 읽으면 400", call("/schedule", {"text": "뭔가 해 줘", "when": "언젠가"})[0] == 400)
    check("때가 없으면 400", call("/schedule", {"text": "그냥 해 줘"})[0] == 400)
    check("글이 너무 길면 413", call("/schedule", {"text": "가" * 2001, "when": "내일 8시"})[0] == 413)
    check("지난 때는 400", call("/schedule", {"text": "해 줘", "when": "2020-01-01T08:00"})[0] == 400)
    c, d, _ = call("/schedule/%d/pause" % sid4, {})
    check("멈추기", c == 200 and d["item"]["status"] == "paused")
    c, d, _ = call("/schedule/%d/resume" % sid4, {})
    check("다시 켜기", d["item"]["status"] == "on" and d["item"].get("next"))
    c, d, _ = call("/schedule/%d" % sid4, {"when": "매주 금요일 오후 4시", "text": "주간 보고서 초안 써 줘"})
    check("때와 글 고치기", d["item"]["say"] == "매주 금요일 오후 4시" and d["item"]["text"] == "주간 보고서 초안 써 줘")
    check("없는 예약은 404", call("/schedule/9999/cancel", {})[0] == 404)
    check("GET /schedule", len(call("/schedule")[1]["schedule"]) == 6)
    call("/schedule/%d/cancel" % sid4, {})

    print("7. 때가 되면 보통 부탁처럼 돈다")
    soon = (datetime.now() + timedelta(seconds=2)).strftime("%Y-%m-%dT%H:%M:%S")
    c, d, _ = call("/schedule", {"text": "예약시험 파일 만들어 줘", "when": soon})
    sid5 = d["item"]["id"]
    n_done = len(state()["done"])
    job = wait_for(lambda: next((j for j in state()["jobs"] if "예약시험" in (j.get("raw") or j["title"])), None), 10)
    check("때가 되자 일이 생긴다", job is not None)
    check("한 번짜리는 돌고 나면 목록에서 빠진다", not any(x["id"] == sid5 for x in state()["schedule"]))
    check("그 일이 끝난다", wait_for(lambda: len(state()["done"]) == n_done + 1, 40))
    row = db("SELECT status, runs, last_ref FROM sched WHERE id=?", (sid5,))[0]
    check("한 번만 돌았고 어느 일인지 적혀 있다", row[0] == "done" and row[1] == 1 and json.loads(row[2])["jobs"] == [job["id"]])
    check("예약에서 온 글은 예약으로 다시 읽지 않는다", db("SELECT COUNT(*) FROM sched WHERE text LIKE '%예약시험%'")[0][0] == 1)

    print("8. 알림과 예약한 물음")
    c, d, _ = call("/capture", {"text": "내일 오후 3시에 열쇠 반납하라고 알려 줘"})
    sid6 = d["schedule"][0]["id"]
    check("\"~라고 알려 줘\"는 알림으로 적는다", d["schedule"][0]["kind"] == "remind" and d["schedule"][0]["text"] == "열쇠 반납")
    wait_for(lambda: not state()["jobs"], 30)   # 앞의 일이 화면에서 빠질 때까지
    runs0 = db("SELECT COUNT(*) FROM runs")[0][0]
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 1, sid6))
    m = wait_for(lambda: next((x for x in plop_msgs() if x["text"].startswith("알림: 열쇠 반납")), None), 10)
    check("때가 되면 메신저의 플롭이 알림을 보낸다 (읽지 않음 표시)", m is not None and m.get("unread") and m["kind"] == "alert")
    check("알림에는 AI 를 쓰지 않는다", db("SELECT COUNT(*) FROM runs")[0][0] == runs0 and not state()["jobs"])
    check("플롭이 메신저에 보이고 빠른 단추가 있다", any(a["id"] == "plop" and a["label"] == "plop" and len(a.get("commands") or []) == 2 for a in state()["agents"]))  # polish-1210 voice-1203 앱 이름 'plop'(이름표 플롭→plop)
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 1, sid1))   # "날씨 알려 줘"
    m = wait_for(lambda: next((x for x in plop_msgs() if x["text"].startswith("예약한 것: 날씨 알려 줘")), None), 30)
    check("예약한 물음의 답은 대화에 쓰이고 메신저로도 온다", m is not None and len(m["text"]) > 30)
    check("대화에는 예약에서 온 물음이라고 적힌다", any(x["role"] == "me" and x["text"] == "(예약) 날씨 알려 줘" for x in state()["talk"]))

    print("9. 되풀이, 놓친 때, 겹침")
    nxt0 = db("SELECT next FROM sched WHERE id=?", (sid2,))[0][0]
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 60, sid2))
    job = wait_for(lambda: next((j for j in state()["jobs"] if "주간 학습" in (j.get("raw") or j["title"])), None), 10)
    row = db("SELECT status, runs, next FROM sched WHERE id=?", (sid2,))[0]
    check("되풀이는 돌고 나서 다음 차례로 넘어간다", job is not None and row[0] == "on" and row[1] == 1 and abs(row[2] - nxt0) < 1)
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 60, sid2))
    wait_for(lambda: "아직 안 끝나" in (db("SELECT last_note FROM sched WHERE id=?", (sid2,))[0][0] or ""), 5)
    row = db("SELECT runs, last_note FROM sched WHERE id=?", (sid2,))[0]
    check("앞 차례가 안 끝났으면 이번 차례는 건너뛴다: " + str(row[1]), row[0] == 1 and "건너뜀" in row[1])
    wait_for(lambda: not state()["jobs"], 120)
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 3 * 3600, sid2))
    wait_for(lambda: "꺼져 있어" in (db("SELECT last_note FROM sched WHERE id=?", (sid2,))[0][0] or ""), 5)
    row = db("SELECT runs, last_note, status FROM sched WHERE id=?", (sid2,))[0]
    check("되풀이가 2시간 넘게 늦었으면 그 차례는 넘어간다", row[0] == 1 and "건너뜀" in row[1] and row[2] == "on" and not state()["jobs"])
    c, d, _ = call("/schedule", {"text": "놓친시험 자료 정리해 줘", "when": "내일 오전 8시"})
    sid7 = d["item"]["id"]
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 5 * 3600, sid7))
    m = wait_for(lambda: next((x for x in plop_msgs() if "못 했어요. 지금 할까요?" in x["text"]), None), 10)
    check("한 번짜리를 크게 놓치면 멋대로 하지 않고 묻는다", m is not None and m.get("waiting") and m.get("options") == ["지금 하기", "넘어가기"] and not state()["jobs"])
    c, d, _ = call("/msg/%d/reply" % m["id"], {"option": 0})
    job = wait_for(lambda: next((j for j in state()["jobs"] if "놓친시험" in (j.get("raw") or j["title"])), None), 10)
    check("\"지금 하기\"를 누르면 시작한다", c == 200 and job is not None)
    wait_for(lambda: not state()["jobs"], 40)
    c, d, _ = call("/schedule", {"text": "밀린 출석부 정리해 줘", "when": "내일 오전 8시"})
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 5 * 3600, d["item"]["id"]))
    m = wait_for(lambda: next((x for x in plop_msgs() if "밀린 출석부" in x["text"] and x.get("waiting")), None), 10)
    call("/msg/%d/reply" % m["id"], {"option": 1})
    check("\"넘어가기\"를 누르면 하지 않는다", wait_for(lambda: db("SELECT status FROM sched WHERE id=?", (d["item"]["id"],))[0][0] == "cancelled", 5) and not state()["jobs"])
    c, d, _ = call("/msg", {"agent": "plop", "text": "예약 목록"})
    m = wait_for(lambda: next((x for x in plop_msgs() if x["text"].startswith("예약 ") and "개" in x["text"].split("\n")[0]), None), 5)
    check("메신저에서 플롭에게 \"예약 목록\"이라고 하면 메신저로 답한다", m is not None)
    n = db("SELECT COUNT(*) FROM sched")[0][0]
    call("/msg", {"agent": "plop", "text": "모레 오전 7시에 준비물 알려 줘"})
    check("메신저로 온 예약은 한 번만 적힌다", wait_for(lambda: db("SELECT COUNT(*) FROM sched")[0][0] == n + 1, 5) and (time.sleep(1) or db("SELECT COUNT(*) FROM sched")[0][0] == n + 1))

    print("10. 하루 정리")
    call("/internal/usage", {"five": 38, "week": 59})
    call("/capture", {"text": "<script>alert(1)</script> 자료 정리해 줘", "mode": "task"})
    wait_for(lambda: any("script" in x["title"] for x in state()["done"]), 40)
    c, body, hd = call("/daily", raw=True)
    check("GET /daily 는 한 장짜리 화면", c == 200 and "하루 정리" in body and "끝난 일" in body and "남은 한도" in body and hd.get("Content-Type", "").startswith("text/html"))
    u = state()["usage"]   # 가짜 Claude 가 일할 때마다 한도 안내를 내므로 지금 값으로 견준다
    check("남은 한도는 100에서 쓴 만큼을 뺀 값 (5시간 %d%%, 이번 주 %d%%)" % (100 - u["five"], 100 - u["week"]), "%d%%" % (100 - u["five"]) in body and "%d%%" % (100 - u["week"]) in body)
    check("제목의 꺾쇠는 글자로 나온다 (스크립트로 돌지 않음)", "<script>alert" not in body and "&lt;script&gt;" in body)
    check("스크립트를 막는 머리글이 붙는다", "default-src 'none'" in hd.get("Content-Security-Policy", "") and "script-src" not in hd.get("Content-Security-Policy", ""))
    c, txt, _ = call("/daily.txt", raw=True)
    check("GET /daily.txt", c == 200 and txt.startswith("하루 정리") and "끝난 일" in txt and "5시간 %d%%" % (100 - u["five"]) in txt)
    c, d, _ = call("/daily.json")
    check("GET /daily.json", c == 200 and len(d["done"]) >= 4 and d["usage"]["five"] == u["five"] and any("준비물" in x["text"] for x in d["ahead"]) is False and isinstance(d["ahead"], list))
    runs0 = db("SELECT COUNT(*) FROM runs")[0][0]
    c, d, _ = call("/capture", {"text": "하루 정리"})
    check("\"하루 정리\"라고 하면 바로 답한다 (AI 없이)", talk_text(d["talk"]["reply_id"]).startswith("하루 정리") and db("SELECT COUNT(*) FROM runs")[0][0] == runs0)
    did = db("SELECT id FROM sched WHERE kind='daily'")[0][0]
    db("UPDATE sched SET next=? WHERE id=?", (time.time() - 1, did))
    m = wait_for(lambda: next((x for x in plop_msgs() if x["text"].startswith("하루 정리 ·") and x["kind"] == "report"), None), 10)
    check("때가 되면 메신저로 하루 정리가 온다", m is not None and "끝난 일" in m["text"])
    last = state()["daily"].get("last") or {}
    check("state.daily.last 에 그날 정리가 남는다", last.get("day") == time.strftime("%Y-%m-%d") and last.get("url") == "/daily/" + last.get("day", "") and last.get("done", 0) >= 4)
    c, body, _ = call(last["url"], raw=True)
    check("그날의 한 장을 다시 열 수 있다", c == 200 and "끝난 일" in body and os.path.isfile(tmp + "/data/daily/%s.html" % last["day"]))
    check("없는 날은 404", call("/daily/2020-01-01")[0] == 404)
    c, d, _ = call("/capture", {"text": "하루 정리 저녁 8시로 바꿔 줘"})
    t = talk_text(d["talk"]["reply_id"])
    check("받는 때를 말로 바꾼다: " + t, "매일 오후 8시" in t and state()["daily"]["at"] == "20:00")
    c, d, _ = call("/capture", {"text": "하루 정리 꺼 줘"})
    talk_text(d["talk"]["reply_id"])
    check("끄기", state()["daily"]["on"] is False)
    c, d, _ = call("/capture", {"text": "하루 정리 켜 줘"})
    talk_text(d["talk"]["reply_id"])
    check("다시 켜기", state()["daily"]["on"] is True and state()["daily"]["at"] == "20:00")

    print("11. 껐다 켜도 남고, 같은 차례가 두 번 돌지 않는다")
    before = sorted((x["id"], x["status"], x.get("next")) for x in state()["schedule"])
    srv.terminate()
    srv.wait(timeout=10)
    srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    wait_for(_h, 15)
    after = sorted((x["id"], x["status"], x.get("next")) for x in state()["schedule"])
    check("다시 켜도 예약이 그대로다 (%d개)" % len(after), before == after and len(after) >= 3)
    check("하루 정리 줄이 하나뿐이다 (다시 만들지 않음)", db("SELECT COUNT(*) FROM sched WHERE kind='daily' AND status IN ('on','paused')")[0][0] == 1)
    time.sleep(1.5)
    runs_now = [r[0] for r in db("SELECT runs FROM sched ORDER BY id")]
    time.sleep(1.5)   # 시계가 몇 바퀴 돌게 둔다
    check("다시 켠 뒤 지난 것을 또 돌리지 않는다 (막 끝난 일만 잠깐 보임)", all(j.get("step") == 4 for j in state()["jobs"])
          and [r[0] for r in db("SELECT runs FROM sched ORDER BY id")] == runs_now and db("SELECT runs FROM sched WHERE id=?", (sid5,))[0][0] == 1)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
    try:
        out = srv.communicate(timeout=5)[0].decode("utf-8", "replace")
    except Exception:
        out = ""
    bad = [x for x in out.splitlines() if "Traceback" in x or "[hub] error" in x or "예약 조각" in x or "schedule" in x]
    if bad:
        print("서버 기록에 남은 것:\n" + "\n".join(bad[:20]))
