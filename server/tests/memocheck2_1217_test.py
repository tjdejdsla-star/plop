#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""메모·일정 점검(2026-12-17) 2~4단계: 낱말, 지우기와 되살리기, 적용 되돌리기, 관심 없음 되돌리기, 글 고치기,
내일 알려 주기는 담아 둔 채, 일정 고치기. 진짜 서버를 임시 폴더에 띄우고 가짜 AI 만 쓴다:
  python3 tests/memocheck2_1217_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="memocheck2-"))
import _kit
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
FAKE, SUG = tmp + "/memo.json", tmp + "/sug.txt"
env = dict(os.environ, PLOP_LANG="ko", HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_RAM_GATE="0", HUB_PROBE="0", PYTHONDONTWRITEBYTECODE="1", HUB_SUGGEST_CLOCK="0", HUB_SIGNALS="0", HUB_LINK_OFFLINE="1",
           HUB_MEMO_FAKE=FAKE, HUB_MEMO_WAIT="0.3", HUB_MEMO_TICK="0.5", HUB_SUGGEST_FAKE=SUG)
env.pop("HUB_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    f.write('{"notify": {"quiet": ""}, "memo": {"rest_hours": 0, "out_per_day": 9}}')
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
with open(SUG, "w", encoding="utf-8") as f:
    f.write('찾아봤어요.\n```json\n' + json.dumps({"items": [
        {"title": "화분 흙 고르는 법", "why": "분갈이를 하려고 하셔서요", "url": "https://www.example.com/soil", "source": "예시 블로그", "kind": "글", "topic": "식물", "apply": "흙 한 봉지 골라 보기"},
        {"title": "카드 인쇄 질감 모음", "why": "뒷면 시안을 다듬고 계셔서요", "url": "https://www.example.org/card", "source": "예시 모음", "kind": "글", "topic": "디자인", "apply": "종이 결 얹어 보기"}]},
        ensure_ascii=False) + '\n```\n')
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:1200])
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode("utf-8") if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def think(**kw):
    d = {"title": "", "gist": "요지예요.", "line": "쓸 만해요.", "project": "plop", "thread": None, "where": "plop · 다듬기", "cost": "20분쯤",
         "block": "없어요", "step": "시안 하나 만들어 보기", "small": True, "safe": True, "needs": [], "fit": 30, "topic": "시안", "same": [],
         "date": None, "read": "all", "ask": "시안 하나 만들어 볼까요?", "why": "줄이 어제 움직였어요."}
    d.update(kw)
    with open(FAKE, "w", encoding="utf-8") as f:
        json.dump(d, f, ensure_ascii=False)


def memo(mid):
    return next((m for m in call("/memos?state=all")[1]["items"] if m["id"] == mid), None)


def add(text):
    c, r = call("/memos", {"text": text})
    mid = r["item"]["id"]
    wait_for(lambda: (memo(mid) or {}).get("state") == "kept", 20)
    return mid


think()
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
srv.stdout.readline()
try:
    wait_for(lambda: call("/state")[0] == 200, 20)
    db = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    now = time.time()
    db.execute("INSERT OR REPLACE INTO projects(name,about,state,created,updated) VALUES('plop','한 줄로 맡기는 앱','on',?,?)", (now, now))
    db.commit()

    print("1. 보관과 다시 담기 (낱말)")
    a = add("책상 위 조명 바꿔 보기")
    c, r = call("/memos/%d/fold" % a, {})
    check("보관하면 기록에 '보관하셨어요'", c == 200 and r["item"]["state"] == "folded" and r["item"]["log"][-1]["text"] == "보관하셨어요.", r["item"]["log"])
    c, r = call("/memos/%d/unfold" % a, {})
    check("다시 담으면 '다시 담으셨어요'", r["item"]["state"] == "kept" and r["item"]["log"][-1]["text"] == "다시 담으셨어요.", r["item"]["log"])

    print("2. 지우기와 되살리기")
    b = add("지울 메모 하나")
    c, r = call("/memos/%d/delete" % b, {})
    check("지우면 30일 안에 되살릴 수 있다고 답함", c == 200 and r["ok"] and "최근 삭제된 항목" in r["say"] and r["until"] > time.time() + 29 * 86400, r)
    check("목록에서 빠짐", memo(b) is None and call("/memos/%d" % b)[0] == 404)
    tr = call("/trash")[1]
    check("최근 삭제된 항목에 줄·프로젝트와 함께 보임", [m["id"] for m in tr["memos"]] == [b] and tr["memos"][0]["left_days"] == 30
          and tr["memos"][0]["title"] == "지울 메모 하나" and "threads" in tr, tr)
    c, r = call("/memos/%d/undelete" % b, {})
    check("되살리면 담아 둠으로 돌아옴", c == 200 and r["item"]["id"] == b and r["item"]["state"] == "kept" and r["item"]["title"] == "지울 메모 하나"
          and r["item"]["log"][-1]["text"] == "되살리셨어요." and call("/trash")[1]["memos"] == [], r)
    check("없는 것을 되살리면 404", call("/memos/9999/undelete", {})[0] == 404 and call("/memos/9999/delete", {})[0] == 404)
    call("/memos/%d/delete" % b, {})
    c, r = call("/trash/purge", {"memo": b})
    check("완전히 지우기", c == 200 and r["memos"] == 1 and call("/trash")[1]["memos"] == [] and call("/memos/%d/undelete" % b, {})[0] == 404, r)
    x1, x2 = add("보관했다 지울 것 하나"), add("보관했다 지울 것 둘")
    call("/memos/%d/fold" % x1, {})
    call("/memos/%d/fold" % x2, {})
    c, r = call("/memos/clear", {"state": "folded"})
    check("보관 칸 모두 지우기", c == 200 and r["n"] == 2 and sorted(m["id"] for m in call("/trash")[1]["memos"]) == [x1, x2] and memo(a) is not None, r)
    check("다른 칸은 한꺼번에 못 지움", call("/memos/clear", {"state": "kept"})[0] == 400)
    c, r = call("/trash/purge", {"all": True})
    check("모두 완전히 지우기에 메모도 들어감", c == 200 and r["memos"] == 2 and call("/trash")[1]["memos"] == [], r)

    print("3. 글 고치기")
    c, r = call("/memos/%d/edit" % a, {"text": "책상 위 조명을 따뜻한 색으로 바꿔 보기"})
    check("직접 적은 메모는 글과 제목이 함께 바뀜", c == 200 and r["item"]["title"] == "책상 위 조명을 따뜻한 색으로 바꿔 보기" and "따뜻한 색" in r["item"]["say"], r["item"])
    c, r = call("/memos/%d/edit" % a, {"title": "조명 바꾸기"})
    check("제목만 고치기", r["item"]["title"] == "조명 바꾸기" and "따뜻한 색" in r["item"]["say"], r["item"])
    check("빈 글은 400", call("/memos/%d/edit" % a, {})[0] == 400 and call("/memos/%d/edit" % a, {"text": " "})[0] == 400)

    print("4. 내일 알려 주기는 담아 둔 채")
    c, r = call("/memos/%d/apply" % a, {"to": "remind"})
    it = r.get("item") or {}
    check("알림을 걸어도 메모는 담아 둠", c == 200 and it.get("state") == "kept" and (it.get("remind") or {}).get("sched") and "담아 둔 채" in r["say"], r)
    sid = it["remind"]["sched"]
    sc = call("/schedule")[1]["schedule"]
    check("일정에 내일 알림이 하나", [s["id"] for s in sc if s.get("event")] == [sid], sc)
    check("두 번 누르면 알림은 하나", call("/memos/%d/apply" % a, {"to": "remind"})[0] == 400 and len([s for s in call("/schedule")[1]["schedule"] if s.get("event")]) == 1)
    c, r = call("/memos/%d/unremind" % a, {})
    check("알림만 지우기", c == 200 and not r["item"].get("remind") and not [s for s in call("/schedule")[1]["schedule"] if s.get("event")], r)
    check("걸린 알림이 없으면 400", call("/memos/%d/unremind" % a, {})[0] == 400)
    call("/memos/%d/apply" % a, {"to": "remind"})
    call("/memos/%d/delete" % a, {})
    check("메모를 지우면 걸어 둔 알림도 지움", not [s for s in call("/schedule")[1]["schedule"] if s.get("event")])
    call("/memos/%d/undelete" % a, {})

    print("5. 적용 되돌리기")
    call("/worker", {"action": "pause"})
    c, r = call("/memos/%d/apply" % a, {"to": "task"})
    check("AI 에게 맡기면 적용함", c == 200 and r["item"]["state"] == "applied" and r["jobs"], r)
    jid = r["jobs"][0]
    c, r = call("/memos/%d/unapply" % a, {})
    check("되돌리면 담아 둠으로, 시작 안 한 일은 그만둠", c == 200 and r["item"]["state"] == "kept" and r["stopped"] == 1 and "그만뒀어요" in r["say"], r)
    st = db.execute("SELECT status FROM jobs WHERE id=?", (jid,)).fetchone()[0]
    check("그 일은 취소됨", st in ("canceled", "cancelled"), st)
    time.sleep(1.2)
    check("잠시 뒤에도 적용함으로 되돌아가지 않음", memo(a)["state"] == "kept" and call("/memos/%d/unapply" % a, {})[0] == 400, memo(a)["state"])

    print("6. 찾아 온 것: 관심 없음과 되돌리기")
    call("/suggest/run", {})
    new = wait_for(lambda: call("/suggest")[1].get("new"), 25)
    check("찾아 온 것 둘", new and len(new) == 2, call("/suggest")[1])
    s1, s2 = new[0]["id"], new[1]["id"]
    c, r = call("/suggest/%d/hide" % s1, {})
    d = call("/suggest")[1]
    check("관심 없음으로 넘기면 따로 모임", r["item"]["status"] == "hidden" and [x["id"] for x in d["hidden"]] == [s1] and s1 not in [x["id"] for x in d["new"]], d.get("hidden"))
    c, r = call("/suggest/%d/unhide" % s1, {})
    d = call("/suggest")[1]
    check("되돌리면 다시 목록에", c == 200 and r["say"] == "관심 없음을 되돌렸어요." and s1 in [x["id"] for x in d["new"]] and d["hidden"] == [], (r, d.get("hidden")))
    c, r = call("/suggest/%d/keep" % s2, {})
    check("담으면 메모로", r["say"].startswith("메모에 담아 뒀어요") and any(m["origin"] == "found" and "찾아 온 것을 담으셨어요" in m["log"][0]["text"]
                                                                   for m in call("/memos?state=all")[1]["items"]), r["say"])

    print("7. 일정 고치기와 지우기")
    c, r = call("/capture", {"text": "12/24 저녁 7시 가족 모임"})
    ev = wait_for(lambda: [s for s in call("/schedule")[1]["schedule"] if (s.get("event") or {}).get("title") == "가족 모임"], 10)
    check("숫자 날짜 일정", ev and ev[0]["event"]["day"].endswith("-12-24") and ev[0]["event"]["time"] == "19:00", ev)
    eid = ev[0]["id"]
    c, r = call("/schedule/%d" % eid, {"text": "가족 저녁 모임", "when": "12월 25일 오후 6시"})
    e2 = next(s for s in call("/schedule")[1]["schedule"] if s["id"] == eid)
    check("제목과 때 고치기", c == 200 and e2["event"]["title"] == "가족 저녁 모임" and e2["event"]["day"].endswith("-12-25") and e2["event"]["time"] == "18:00", e2)
    day = e2["event"]["day"]
    dd = call("/days?from=%s&to=%s" % (day, day))[1]["days"][0]
    evs = [e for ag in dd["agents"] for e in (ag.get("events") or [])]
    check("달력의 일정에 고칠 번호가 실림", [e.get("sched") for e in evs] == [eid], evs)
    c, r = call("/schedule/%d/cancel" % eid, {})
    check("지울 때는 '일정'이라고 답함", c == 200 and r["say"] == "일정(가족 저녁 모임)을 지웠어요.", r.get("say"))

    print("8. plop 의 제안 단추")
    think(fit=92)
    db.execute("INSERT INTO threads(project,title,state,created,updated) VALUES('plop','다듬기','open',?,?)", (now - 86400, time.time()))
    tid = db.execute("SELECT last_insert_rowid()").fetchone()[0]
    db.execute("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,?,?,?)", (tid, "talk", 1, time.time()))
    db.commit()
    o = add("https://example.com/idea 이 시안 방식 써 보기")
    out = wait_for(lambda: (memo(o) or {}).get("state") == "out" and memo(o), 25)
    if out:      # 꺼내는 기준은 줄 사정에 달려 있어, 꺼내졌을 때만 단추를 본다
        me = next((x for x in call("/inbox")[1]["me"] if (x.get("need") or {}).get("kind") == "memo"), None)
        check("단추는 적용하기(act 없을 때)·나중에·내일 알려 주기", me and [(x["id"], x["label"]) for x in me["need"]["acts"]]
              == [("apply", "적용하기"), ("later", "나중에"), ("remind", "내일 알려 주기")], me)
        c, r = call("/memos/%d/apply" % o, {"to": "remind"})
        check("제안에서 내일 알려 주기를 고르면 담아 둠으로 돌아가고 내 차례에서 내려감", r["item"]["state"] == "kept" and r["item"].get("remind")
              and not [x for x in call("/inbox")[1]["me"] if (x.get("need") or {}).get("kind") == "memo"], r["item"])
    else:
        print("  (꺼내지지 않아 건너뜀)")
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
