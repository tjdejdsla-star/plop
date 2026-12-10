#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.14 말 나누기 시험: 갈 곳은 말 하나에 꼭 한 번 알리기(route), 옮기기(/reroute)와 기억, 미리 보기(/guess), 대화 기록에 남기기(trace).
가짜 Claude 로 돈다. python3 tests/v114_route_test.py"""
import json, os, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub114-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 1}, f)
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
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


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


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
threading.Thread(target=listen, daemon=True).start()
time.sleep(0.5)
try:
    print("1. 물음이 확실하면 처음부터 talk")
    st, r = call("/capture", {"text": "다음 주 회의 몇 시야?"})
    check("route.to = talk", st == 200 and r["route"]["to"] == "talk" and r["route"]["reply_id"] == r["talk"]["reply_id"])
    talk_done(r["talk"]["reply_id"])

    print("2. 애매한 말은 pending, 답이 시작되기 전에 route talk 가 꼭 한 번")
    st, r = call("/capture", {"text": "요즘 수업 분위기 어떤 것 같아"})
    rid = r["talk"]["reply_id"]
    check("route.to = pending", r["route"]["to"] == "pending")
    t = talk_done(rid)
    check("답이 왔다", t and "바로 답합니다" in t["text"])
    time.sleep(0.3)
    rs = routes_of(rid)
    check("route 는 한 번만: %s" % rs, len(rs) == 1 and rs[0]["to"] == "talk")
    ev_at = next(e[0] for e in EV if e[1] == "route" and e[2].get("reply_id") == rid)
    check("route 가 첫 글자보다 먼저 온다", ev_at <= (first_text_at(rid) or 1e18))

    print("3. 애매한 말을 대화 AI 가 일로 넘기면 route task 한 번, 대화가 먼저 열리지 않는다")
    st, r = call("/capture", {"text": "이것 좀 넘겨 볼까 싶은데"})
    rid = r["talk"]["reply_id"]
    check("pending", r["route"]["to"] == "pending")
    wait_for(lambda: routes_of(rid))
    time.sleep(0.5)
    rs = routes_of(rid)
    check("route task 한 번, 일 번호와 함께: %s" % rs, len(rs) == 1 and rs[0]["to"] == "task" and rs[0].get("jobs"))
    check("talk 줄에 넘김 표시 글자가 한 번도 안 보였다", not any(e[1] == "talk" and e[2].get("id") == rid and "[일로" in (e[2].get("text") or "") for e in EV))
    t = talk_done(rid)
    check("답 줄은 '일로 맡겼어요 · …' 와 moved", t["text"].startswith("일로 맡겼어요") and t.get("extra", {}).get("moved", {}).get("jobs") == rs[0]["jobs"])
    handed_job, handed_reply = rs[0]["jobs"][0], rid

    print("4. 확실한 일은 task, 대화 기록에 내 말과 '일로 맡겼어요' 한 줄")
    st, r = call("/capture", {"text": "2학기 수행평가 안내 가정통신문 써 줘"})
    check("route task", r["route"]["to"] == "task" and r["parts"])
    jid = r["parts"][0]["id"]
    L = call("/state")[1]["talk"]
    tr = [x for x in L if (x.get("extra") or {}).get("trace")]
    check("trace 줄이 있다", tr and tr[-1]["extra"]["trace"]["jobs"][0]["id"] == jid and tr[-1]["id"] == r["route"].get("trace_id"))
    check("그 앞에 내 말", any(x["role"] == "me" and "가정통신문" in x["text"] for x in L))

    print("5. 일로 간 말을 대화로 바꾸기: 일은 거두고 바로 답한다")
    st, o = call("/reroute", {"job": jid, "to": "talk"})
    check("옮겼다", st == 200 and o.get("talk"))
    j = call("/jobs/%d" % jid)[1]["job"]
    check("일은 그만둠", j["status"] == "canceled")
    t = talk_done(o["talk"]["reply_id"])
    check("대화로 답했다(넘기지 않음)", t and not t["text"].startswith("일로"))
    print("   같은 말이 다시 오면 처음부터 대화로")
    st, r = call("/capture", {"text": "2학기 수행평가 안내 가정통신문 써 줘"})
    check("route talk by you", r["route"]["to"] == "talk" and r["route"]["by"] == "you" and not r["parts"])
    talk_done(r["talk"]["reply_id"])
    st, g = call("/guess", {"text": "2학기 수행평가 안내 가정통신문 써줘"})
    check("미리 보기도 대화로: %s" % g, g["to"] == "talk" and g["by"] == "you")

    print("6. 대화로 간 말을 일로 바꾸기: 뒤늦게 오는 답은 버린다")
    st, r = call("/capture", {"text": "판화 수업 아이디어가 뭐가 있을까?"})
    rid = r["talk"]["reply_id"]
    st, o = call("/reroute", {"talk": rid, "to": "task"})
    check("일로 올렸다", st == 200 and o.get("parts"))
    time.sleep(3)
    t = talk(rid)
    check("답 줄은 '일로 바꿨어요' 그대로", t["text"] == "일로 바꿨어요." and t["extra"]["moved"]["to"] == "task")
    rs = routes_of(rid)
    check("route 는 여전히 한 번만: %s" % rs, len(rs) == 1)
    check("다른 기기에도 reroute 알림", any(e[1] == "reroute" for e in EV))

    print("7. 미리 보기")
    check("물음", call("/guess", {"text": "오늘 날씨 어때?"})[1]["to"] in ("talk",))
    check("일", call("/guess", {"text": "모의고사 해설 써 줘"})[1]["to"] == "task")
    check("내 할 일", call("/guess", {"text": "도서관 책 반납해야 해"})[1]["to"] == "mine")
    check("예약", call("/guess", {"text": "내일 아침 8시에 날씨 알려 줘"})[1]["to"] == "schedule")
    check("애매", call("/guess", {"text": "요즘 수업 분위기"})[1]["to"] == "unsure")
    check("틀린 to 는 400", call("/reroute", {"job": 1, "to": "x"})[0] == 400)

    print("8. 내 할 일")
    st, r = call("/capture", {"text": "도서관 책 반납해야 해"})
    check("route mine", r["route"]["to"] == "mine")
    L = call("/state")[1]["talk"]
    check("대화 기록에 '내 할 일에 적었어요'", any((x.get("extra") or {}).get("trace", {}).get("to") == "mine" for x in L))
    mid = next(p["id"] for p in r["parts"] if p.get("mine"))
    st, o = call("/reroute", {"mine": mid, "to": "drop"})
    check("되돌리기(지우기)", st == 200 and not any(m["id"] == mid for m in call("/state")[1].get("mine") or []))

    print("9. 일이 끝나면 대화 기록의 그 줄에 끝남")
    ok = wait_for(lambda: call("/jobs/%d" % handed_job)[1]["job"]["status"] == "done", 60)
    check("넘긴 일이 끝났다", ok)
    t = wait_for(lambda: (lambda x: x if x and x["text"].startswith("끝났어요") else None)(talk(handed_reply)), 10)
    check("'끝났어요 · …' 로 바뀌고 done 표시", t and t["extra"]["moved"]["jobs"][0].get("done"))
    print("\n모두 통과: %d" % ok_n)
finally:
    srv.terminate()
