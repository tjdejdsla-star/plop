#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""한 줄 나누기 시험(dispatch.py, 1.16.11). 가짜 Claude(tests/fake_dispatch.py) 로 돈다. python3 tests/dispatch_test.py
- 처음 짓는 프로젝트 이름은 후보로만(일은 묶지 않음), 같은 갈래가 두 번째로 오면 프로젝트가 되고 앞 줄도 옮겨진다.
- 나누는 AI 가 고른 줄에 일이 이어지고, 그 줄의 앞 결과를 받는다(carry).
- 한 번짜리 일은 프로젝트 없는 줄.
- 줄 목록·줄 하나(대화와 일, 단계별 AI)·프로젝트 카드 API, 옮기기는 예시로 기억되어 다음 나누기에 보인다.
- 대화만 오간 말은 뒤에서 한꺼번에 줄로 묶는다. 프로젝트 이름을 바꾸면 줄도 따라간다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubdisp-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 2, "sian": {"auto": False},
               "dispatch": {"sweep_sec": 2}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\ntee -a "%s/args.log" | "%s" "%s/fake_dispatch.py" "$@"\n' % (tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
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


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def q(sql, args=()):
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args).fetchall()]
    except sqlite3.OperationalError:
        return []
    finally:
        c.close()


def job(jid):
    r = q("SELECT * FROM jobs WHERE id=?", (jid,))
    return r[0] if r else {}


def thread_of(jid):
    r = q("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (jid,))
    return r[0]["thread"] if r else None


def log():
    try:
        return open(tmp + "/args.log", encoding="utf-8").read()
    except OSError:
        return ""


def task(text):
    st, r = call("/capture", {"text": text, "mode": "task"})
    return r["parts"][0]["id"]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/server.err", "w"))
srv.stdout.readline()
time.sleep(0.5)
try:
    print("1. 처음 짓는 이름은 후보로만")
    A = task("전시 사진 오류 고치기 주제=MySite 목적=학생작품전시사이트")
    TA = wait_for(lambda: thread_of(A), 20)
    check("줄이 생김", bool(TA))
    t = q("SELECT * FROM threads WHERE id=?", (TA,))[0]
    check("줄은 후보 MySite, 프로젝트 없음", t["cand"] == "MySite" and not t["project"])
    check("일은 아직 묶지 않음(topic 없음)", not job(A).get("topic"))
    check("후보 카드에 목적", q("SELECT state, about FROM projects WHERE name='MySite'") == [{"state": "maybe", "about": "학생작품전시사이트"}])
    check("나누기 지시에 프로젝트 카드·열린 줄 자리", "프로젝트 카드:" in log() and "열린 줄:" in log())

    print("1-2. 한 말 안의 여러 일은 한 번으로 친다")
    st, r = call("/capture", {"text": "식단표 만들기 주제=식단\n장보기 목록 쓰기 주제=식단", "mode": "task"})
    e1 = job(r["parts"][0]["id"])["entry_id"]
    def two():
        ids = [x["id"] for x in q("SELECT id FROM jobs WHERE entry_id=? AND status!='canceled'", (e1,))]
        return len(ids) == 2 and all(thread_of(i) for i in ids)
    check("나누는 AI 가 두 일로, 둘 다 줄에", wait_for(two, 30))
    check("아직 후보", q("SELECT state FROM projects WHERE name='식단'") == [{"state": "maybe"}])

    print("2. 같은 갈래가 두 번째로 오면 프로젝트가 되고 앞 줄도 옮겨진다")
    B = task("전시 그리기 속도 줄이기 주제=MySite")
    TB = wait_for(lambda: thread_of(B), 20)
    check("나누기 지시에 후보가 보였음", "MySite (후보)" in log())
    check("프로젝트가 됨", wait_for(lambda: q("SELECT state FROM projects WHERE name='MySite'") == [{"state": "on"}], 10))
    check("두 일 모두 MySite 로 묶임", wait_for(lambda: job(A).get("topic") == "MySite" and job(B).get("topic") == "MySite", 10))
    check("앞 줄도 프로젝트로", q("SELECT project, cand FROM threads WHERE id=?", (TA,)) == [{"project": "MySite", "cand": None}])
    check("두 줄은 따로", TA != TB)

    print("3. 고른 줄에 이어지고 앞 결과를 받는다")
    check("앞 일 끝남", wait_for(lambda: job(A).get("status") == "done", 60))
    open(tmp + "/args.log", "w").close()
    C = task("사진 오류 그거 다시 봐줘 줄=%d" % TA)
    check("같은 줄에 붙음", wait_for(lambda: thread_of(C) == TA, 20) or (job(C).get("status") == "canceled" and thread_of(C) == TA))
    check("나누기 지시의 열린 줄에 그 줄이 보였음", ("L%d [MySite]" % TA) in log())
    check("주제를 비워도 줄의 프로젝트를 따름", job(C).get("topic") == "MySite" or job(C).get("status") == "canceled")
    check("앞 결과를 받게 적힘(carry) 또는 앞 일에 합쳐짐",
          bool(q("SELECT 1 FROM kv WHERE k=?", ("carry:%d" % C,))) or job(C).get("status") == "canceled")

    print("4. 한 번짜리 일은 프로젝트 없는 줄")
    D = task("맥미니 로컬 모델 조사")
    TD = wait_for(lambda: thread_of(D), 20)
    check("프로젝트 없음", q("SELECT project, cand FROM threads WHERE id=?", (TD,)) == [{"project": None, "cand": None}])

    print("5. API")
    st, r = call("/threads?project=MySite")
    check("MySite 줄 2개: %s" % [x["title"] for x in r.get("threads", [])], st == 200 and len(r["threads"]) == 2)
    st, r = call("/threads?project=-")
    check("프로젝트 없는 줄에 조사", any(x["id"] == TD for x in r["threads"]))
    st, r = call("/threads/%d" % TA)
    jobs = [i for i in r["items"] if i["kind"] == "job"]
    check("줄 하나: 일과 상태", st == 200 and len(jobs) >= 1 and r["project"] == "MySite" and r["state"])
    check("단계별 AI: %s" % jobs[0]["steps"], jobs[0]["steps"] and all(s["ai"] in ("claude", "gemini", "local", "codex", "tool") for s in jobs[0]["steps"]))
    st, r = call("/projects/cards")
    c = next((p for p in r["projects"] if p["name"] == "MySite"), {})
    check("카드: 목적과 줄", c.get("about") == "학생작품전시사이트" and len(c.get("threads") or []) == 2)
    st, r = call("/threads/999999")
    check("없는 줄은 404", st == 404)

    print("6. 옮기기는 예시로 기억되어 다음 나누기에 보인다")
    st, r = call("/threads/%d/move" % TB, {"project": ""})
    check("옮김", st == 200 and r["project"] is None)
    check("일도 묶음에서 빠짐", not job(B).get("topic"))
    open(tmp + "/args.log", "w").close()
    E = task("다른 부탁 하나")
    wait_for(lambda: thread_of(E), 20)
    check("다음 나누기 지시에 옮긴 예", "→ 프로젝트 없음" in log())
    st, r = call("/threads/%d/rename" % TD, {"title": "로컬 모델 고르기"})
    check("줄 이름 바꾸기", st == 200 and q("SELECT title FROM threads WHERE id=?", (TD,))[0]["title"] == "로컬 모델 고르기")

    print("7. 대화만 오간 말은 뒤에서 줄로")
    st, r = call("/capture", {"text": "오늘 날씨 어때? 묶음=new", "mode": "ask"})
    me = r["talk"]["id"]
    st, r2 = call("/capture", {"text": "고마워", "mode": "ask"})
    me2 = r2["talk"]["id"]
    check("묶는 AI 가 새 줄로", wait_for(lambda: q("SELECT thread FROM thread_items WHERE kind='talk' AND ref=?", (me,)), 40))
    tt = q("SELECT thread FROM thread_items WHERE kind='talk' AND ref=?", (me,))[0]["thread"]
    st, r = call("/threads/%d" % tt)
    check("줄에 내 말과 plop 답", [i["who"] for i in r["items"] if i.get("kind") == "talk"] == ["me", "plop"])  # polish-1210 줄에는 걸음·소식 줄도 섞인다
    check("인사는 줄을 만들지 않음", wait_for(lambda: me2 in json.loads((q("SELECT v FROM kv WHERE k='dispatch_talk_seen'") or [{"v": "[]"}])[0]["v"]), 30)
          and not q("SELECT 1 FROM thread_items WHERE kind='talk' AND ref=?", (me2,)))

    print("8. 프로젝트 이름을 바꾸면 줄도")
    st, r = call("/projects/rename", {"from": "MySite", "to": "씨악"})
    check("이름 바뀜", st == 200 and q("SELECT project FROM threads WHERE id=?", (TA,))[0]["project"] == "씨악")
    check("카드도", q("SELECT name FROM projects WHERE name='씨악'") == [{"name": "씨악"}])

    print("9. 줄 없는 일도 뒤에서 줄에 (나누기를 거치지 않은 일)")
    with sqlite3.connect(tmp + "/data/hub.db") as cx:
        cx.execute("INSERT INTO jobs(raw,title,cat,status,created,kind,topic) VALUES('빠른 부탁','빠른 부탁','작업실','done',?,'quick','씨악')", (time.time() - 120,))
        Q = cx.execute("SELECT MAX(id) FROM jobs").fetchone()[0]
    check("줄에 들어감", wait_for(lambda: thread_of(Q), 15))
    check("그 프로젝트의 줄", q("SELECT project FROM threads WHERE id=?", (thread_of(Q),))[0]["project"] == "씨악")

    print("10. 앞 일에 합쳐진 일은 그 일의 줄로, 빈 줄은 숨김")
    with sqlite3.connect(tmp + "/data/hub.db") as cx:
        cx.execute("INSERT INTO jobs(raw,title,cat,status,created,error) VALUES('합침','합침','작업실','canceled',?,?)", (time.time() - 120, "앞 일 #%d 에 반영했어요." % A))
        M = cx.execute("SELECT MAX(id) FROM jobs").fetchone()[0]
        cx.execute("INSERT INTO jobs(raw,title,cat,status,created,error) VALUES('버림','버림','작업실','canceled',?,'다른 일과 합쳐졌어요.')", (time.time() - 120,))
        X = cx.execute("SELECT MAX(id) FROM jobs").fetchone()[0]
    check("합쳐진 일은 앞 일의 줄", wait_for(lambda: thread_of(M) == TA, 15))
    time.sleep(3)
    check("거둔 일만 있는 일은 줄을 만들지 않음", not thread_of(X))
    st, r = call("/threads/%d" % TA)
    check("줄 화면에는 거둔 일이 안 보임", M not in [i["id"] for i in r["items"] if i["kind"] == "job"])

    err = open(tmp + "/server.err", encoding="utf-8").read()
    check("서버 오류 줄 없음(dispatch)", "dispatch" not in err and "줄 넣기 예외" not in err and "줄 자료 예외" not in err)
    print("\n모두 통과: %d개" % ok_n)
finally:
    srv.terminate()
