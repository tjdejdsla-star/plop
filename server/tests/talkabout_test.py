#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""끝난 일로 대화 시작하기 시험(talkabout.py): /talk/new {job}, 맥락 붙이기, about 을 실은 말은 그 일에 이어서 시키기, state.talk_about.
가짜 Claude 로 돈다. python3 tests/talkabout_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
import _tools
from _tools import check, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
import carryon   # noqa: E402
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plopabout-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_SERVER_PORT=str(PORT), PLOP_CLAUDE=tmp + "/claude",
           PLOP_AGY=tmp + "/none", PLOP_CODEX=tmp + "/none", PLOP_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           PLOP_SELF_RESTART="0", PLOP_SESSIONS_DIR=tmp + "/sessions", PLOP_RAM_GATE="0", PLOP_PROBE="0")
env.pop("PLOP_PARALLEL", None)
env.pop("PLOP_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 1}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s\\n----\\n" "$*" >> "%s/args.log"\ntee -a "%s/args.log" | "%s" "%s/fake_claude.py" "$@"\n' % (tmp, tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


call = _tools.caller(BASE)


def talk(tid):
    return next((t for t in call("/state")[1]["talk"] if t["id"] == tid), None)


def talk_done(tid, sec=25):
    return wait_for(lambda: (talk(tid) or {}).get("done") and talk(tid), sec)


EV = []   # (시각, 이름, 값) 화면이 받는 차례 그대로


def listen():
    with urllib.request.urlopen(BASE + "/events", timeout=600) as r:
        name = None
        for line in r:
            line = line.decode("utf-8").rstrip("\n")
            if line.startswith("event: "):
                name = line[7:]
            elif line.startswith("data: ") and name:
                try:
                    EV.append((time.time(), name, json.loads(line[6:])))
                except ValueError:
                    pass


def routes_of(reply):
    return [e[2] for e in EV if e[1] == "route" and e[2].get("reply_id") == reply]


def first_text_at(reply):
    return next((e[0] for e in EV if e[1] == "talk" and e[2].get("id") == reply and e[2].get("text")), None)


def args_log():
    try:
        return open(tmp + "/args.log", encoding="utf-8").read()
    except OSError:
        return ""


def job(jid):
    return call("/jobs/%d" % jid)[1]


def job_status(jid):
    st, j = call("/jobs/%d" % jid)
    return (j.get("job") or j).get("status") if st == 200 else None


def n_jobs():
    st, s = call("/state")
    return len(s.get("jobs") or []) + len(s.get("done") or [])


srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
threading.Thread(target=listen, daemon=True).start()
time.sleep(0.5)
try:
    print("0. 이 기능이 있는 plop 인지")
    st, s = call("/state")
    check("state.talk_about = true", s.get("talk_about") is True)
    check("놓고 이야기하는 결과는 아직 없음", s.get("talk_about_now") is None)

    print("1. 끝난 일 하나 만들기")
    st, r = call("/capture", {"text": "안내문 초안 써 줘", "mode": "task"})
    jid = r["parts"][0]["id"]
    check("끝났다", wait_for(lambda: job_status(jid) == "done", 60))
    title = job(jid).get("title") or (job(jid).get("job") or {}).get("title")

    print("2. 잘못된 부탁")
    st, r = call("/talk/new", {"job": 99999})
    check("없는 일은 404", st == 404)
    st, r = call("/talk/new", {"job": "abc"})
    check("번호가 아니면 400", st == 400)

    print("3. 끝난 일로 대화 시작하기")
    st, r = call("/talk/new", {"job": jid})
    check("ok 와 about: %s" % r, st == 200 and r.get("ok") and r["about"]["job"] == jid and r["about"]["title"])
    L = call("/state")[1]
    plop_line = next((t for t in L["talk"] if (t.get("extra") or {}).get("about")), None)
    check("대화 기록에 plop 말풍선 한 줄과 extra.about", plop_line and plop_line["role"] == "hub" and plop_line["extra"]["about"]["job"] == jid and "결과를 놓고" in plop_line["text"])
    check("state.talk_about_now 가 그 일", (L.get("talk_about_now") or {}).get("job") == jid)

    print("4. about 을 실은 물음: 대화 AI 가 그 결과를 맥락으로 받는다")
    open(tmp + "/args.log", "w").close()
    st, r = call("/capture", {"text": "이 결과에서 제일 중요한 게 뭐야?", "about": jid})
    rid = r["talk"]["reply_id"]
    check("대화로 갔고 about 이 붙음", r.get("about", {}).get("job") == jid and r["route"]["to"] in ("talk", "pending"))
    t = talk_done(rid)
    check("답이 왔다", t and "바로 답합니다" in t["text"])
    a = args_log()
    check("지시문에 결과 맥락이 들어감", "[이 대화가 놓고 이야기하는 결과]" in a and ("#%d" % jid) in a)
    check("이어서 시키는 안내도 들어감", "이 일에 이어서 시킨다" in a)

    print("5. about 을 실은 말을 대화 AI 가 일로 넘기면 새 일이 아니라 그 일에 이어서")
    before = n_jobs()
    st, r = call("/capture", {"text": "이거 표 모양으로 넘겨 줘", "about": jid})
    rid = r["talk"]["reply_id"]
    t = talk_done(rid)
    check("답 줄은 '일로 맡겼어요' 와 moved 가 그 일: %s" % (t and t.get("extra")), t and t.get("extra", {}).get("moved", {}).get("jobs") == [jid])
    check("새 일이 생기지 않음", n_jobs() == before)
    check("그 일이 다시 돌고 끝남", wait_for(lambda: job_status(jid) == "done" and "[이어서 시키는 말]" in args_log(), 60))
    check("이어서 시킨 말이 넘어감", "표 모양으로" in args_log().split("[이어서 시키는 말]")[-1][:400])
    time.sleep(0.5)

    print("6. about 을 실은 '맡기기'(mode task)는 바로 그 일에 이어서")
    before = n_jobs()
    st, r = call("/capture", {"text": "글씨 크기 표 하나 더 붙여 줘", "about": jid, "mode": "task"})
    check("parts 하나, followup, 그 일: %s" % r.get("parts"), r["parts"] and r["parts"][0]["id"] == jid and r["parts"][0].get("followup"))
    check("route task", r.get("route", {}).get("to") == "task")
    check("새 일이 생기지 않음", n_jobs() == before)
    check("다시 끝남", wait_for(lambda: job_status(jid) == "done", 60))

    print("7. about 없이 온 말은 예전 그대로 (새 일)")
    before = n_jobs()
    st, r = call("/capture", {"text": "다음 주 시간표 정리해 줘", "mode": "task"})
    j2 = r["parts"][0]["id"]
    check("새 일", j2 != jid and not r["parts"][0].get("followup"))
    wait_for(lambda: job_status(j2) == "done", 60)

    print("8. about 없이 이어지는 대화도 맥락은 받는다 (일로 넘기면 새 일에 쪽지)")
    open(tmp + "/args.log", "w").close()
    st, r = call("/capture", {"text": "그 결과 어땠는지 한 번 더 말해 줄래?", "mode": "ask"})
    talk_done(r["talk"]["reply_id"])
    a = args_log()
    check("맥락이 들어감", "[이 대화가 놓고 이야기하는 결과]" in a)
    check("이어서 시킨다는 안내는 없음", "이 일에 이어서 시킨다" not in a)

    print("9. 끝나지 않은 일로는 시작할 수 없음, 그냥 새 대화는 예전처럼")
    st, r = call("/capture", {"text": "오래 걸리는 일 하나 해 줘", "mode": "task"})
    j3 = r["parts"][0]["id"]
    st, r = call("/talk/new", {"job": j3})
    check("끝나지 않은 일은 409 (또는 이미 끝났으면 200): %s" % st, st == 409 or (st == 200 and job_status(j3) == "done"))
    st, r = call("/talk/new", {})
    check("빈 body 는 예전처럼 ok", st == 200 and r == {"ok": True})
    check("놓고 이야기하던 결과가 지워짐", call("/state")[1].get("talk_about_now") is None)
    req = urllib.request.Request(BASE + "/talk/new", data=b"", headers={"Content-Type": "application/json"}, method="POST")
    with urllib.request.urlopen(req, timeout=10) as rr:
        check("body 가 아예 없어도 ok", json.loads(rr.read()) == {"ok": True})
    open(tmp + "/args.log", "w").close()
    st, r = call("/capture", {"text": "오늘 날씨 어때?", "mode": "ask"})
    talk_done(r["talk"]["reply_id"])
    check("새 대화에는 맥락이 없음", "[이 대화가 놓고 이야기하는 결과]" not in args_log())

    print("10. 이어 시키는 말에서 권한이나 폴더를 다르게 고르면, 그 결과를 이어받는 새 일로")
    call("/permissions", {"level": "basic"})
    say = lambda **more: call("/capture", {"text": "제목만 굵게 해 줘", "about": jid, "mode": "task", **more})[1]["parts"][0]
    p = say(perm="read")
    check("다른 권한은 새 일로", p["id"] != jid and not p.get("followup"))
    with sqlite3.connect(tmp + "/data/plop.db") as cx:
        carried = json.loads(cx.execute("SELECT v FROM kv WHERE k=?", (carryon.CARRY % p["id"],)).fetchone()[0])
    check("앞 결과를 이어받음", carried["job"] == jid)
    wait_for(lambda: job_status(p["id"]) == "done", 60)
    p = say(perm="basic")
    check("같은 권한이면 그 일에 이어서", p["id"] == jid and p.get("followup"))
    wait_for(lambda: job_status(jid) == "done", 60)
    call("/permissions", {"project_level": {"project": "넓은 곳", "level": "super"}})
    with sqlite3.connect(tmp + "/data/plop.db") as cx:
        cx.execute("DELETE FROM thread_items WHERE kind='job' AND ref=?", (jid,))
        cx.execute("UPDATE jobs SET topic='넓은 곳' WHERE id=?", (jid,))
    p = say(capped=True)
    check("바깥에서 온 말은 넓은 권한의 일에 올라타지 못함", p["id"] != jid)

    print("\n모두 통과: %d개" % check.n)
finally:
    srv.terminate()
