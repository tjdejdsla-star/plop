#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""올리기까지 끝내기 시험(shipgate.py, 2026-12-01). 가짜 Claude 로 돈다. python3 tests/shipgate_test.py
- 일 지시문에 [올리기까지] 안내가 붙고, 운영 서비스를 고치는 부탁·올려 달라는 부탁이면 그 말이 더 붙는다.
- 끝맺는 줄에 '올리기:'가 있거나, 올려 달라는 부탁인데 '올리지 않았다'로 끝나면 올리기 카드가 뜨고, 일이 끝나도 카드가 남는다.
- 카드를 허용하면 그 일에 이어서 [올리기 허락] 차례가 돌고, 그 차례 동안만 운영 서버 폴더를 다룰 수 있다.
- 거절하면 그대로 두고 쪽지를 남긴다. 올릴 것이 없는 일은 카드가 없다.
- 모두 맡기기에서 운영 서버 폴더를 읽기만 하는 명령은 지나가고, 쓰는 명령은 그대로 거절된다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubship-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="5",
           HUB_REPORT_GATE="0")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 2, "sian": {"auto": False},
               "blocked_dirs": ["shop-host", "photo-host", "meeting_agent", "shop-ai"],
               "live_services": ["shop-host", "photo-host", "meeting_agent", "shop-ai"],   # 운영 서비스 이름·말은 설정에서
               "live_words": ["shop", "책장", "캡션", "caption", "회의", "meeting", "회원들?이\\s*쓰", "회원\\s*화면"]}, f)
os.environ["HUB_CONFIG"] = tmp + "/data/config.json"   # 아래 import shipgate 도 같은 설정을 읽게
# 가짜 Claude 를 한 겹 감싼다: 지시에 'ZSHIP1'이 있으면 끝맺는 줄에 올리기 줄을, 'ZSHIP2'이면 '올리지 않았어' 글을 붙인다
with open(tmp + "/ship_fake.py", "w") as f:
    f.write(r'''
import json, subprocess, sys
prompt = sys.stdin.read()
p = subprocess.run([sys.executable, %r] + sys.argv[1:], input=prompt, capture_output=True, text=True)
first = prompt.split("[지금 함께 진행 중인 다른 일]")[0]
for line in p.stdout.splitlines():
    try:
        d = json.loads(line)
    except ValueError:
        print(line); continue
    if d.get("type") == "result" and d.get("result") and "[올리기 허락]" in first:   # 플롭-600 올리기 차례의 결과 글
        if "ZSHIP3" in first:
            d["result"] = "이미 10:36에 다 올라가 있어 새로 올리지 않았고, 지금도 잘 도는 것을 확인했어요. 올리기 전 상태는 백업해 뒀어요.\n\n" + d["result"]
        elif "ZSHIP4" in first:
            d["result"] = "권한이 막혀 아직 못 올렸어요. 올리기 전 상태는 백업해 뒀어요.\n\n" + d["result"]
        elif "ZSHIP5" in first:
            d["result"] = "서버는 이미 올렸고, 아이폰 앱은 권한 거절로 아직 못 올렸어요.\n\n" + d["result"]
        else:
            d["result"] = "운영 새 판으로 바꾸고 첫 화면을 확인했어요. 올리기 전 상태는 백업해 뒀어요.\n\n" + d["result"]
    elif d.get("type") == "result" and d.get("result") and "[올리기 허락]" not in first:
        if "ZSHIP2" in first:
            d["result"] = "고친 코드는 작업 폴더에만 있어. 운영에는 아직 올리지 않았어.\n\n" + d["result"]
        elif "ZTITLE" in first and "[이어서 시키는 말]" in first:
            d["result"] += "\n제목: 고른 안내문 완성하기"
        elif "ZSHIP1" in first:
            d["result"] += "\n올리기: SHOP 운영에 도화지 보정 | 커밋 abc123 을 운영 절차대로 올리고 첫 화면을 확인해요. 안 되면 앞 판으로 되돌려요."
    print(json.dumps(d, ensure_ascii=False))
sys.stderr.write(p.stderr)
sys.exit(p.returncode)
''' % (HERE + "/fake_claude.py"))
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s\\n----\\n" "$*" >> "%s/args.log"\ntee -a "%s/args.log" | "%s" "%s/ship_fake.py" "$@"\n' % (tmp, tmp, sys.executable, tmp))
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


def db():
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    return c


def row(jid):
    with db() as c:
        r = c.execute("SELECT * FROM jobs WHERE id=?", (jid,)).fetchone()
        return dict(r) if r else {}


def status(jid):
    return row(jid).get("status")


def ship_asks(jid, st="pending"):
    with db() as c:
        return [dict(r) for r in c.execute("SELECT * FROM asks WHERE job_id=? AND kind='올리기' AND status=?", (jid, st))]


def log():
    try:
        return open(tmp + "/args.log", encoding="utf-8").read()
    except OSError:
        return ""


def clear():
    open(tmp + "/args.log", "w").close()


def tool(jid, command):
    st, r = call("/internal/asks", {"job_id": jid, "tool_name": "Bash", "tool_input": {"command": command, "description": "시험"}})
    return r.get("status")


import shipgate
print("0. 부탁의 올리기 뜻 읽기")
check("도화지 부탁(#277 원문)은 운영 서비스 고치기", shipgate.intent("shop의 도화지 보정기능을 수정해줘 지금 너무 그림들이 날아간다") == "live")
check("'운영에 올려줘'는 올려 달라는 말", shipgate.intent("고친 거 운영에 올려줘") == "said")
check("'배포까지 해'도", shipgate.intent("이거 배포까지 해") == "said")
check("'플롭 고치기로 바로 올려줘'는 아님", shipgate.intent("플롭 고치기로 바로 올려줘 내 말을 나눠야지") is None)
check("'안내문 써 줘'는 아님", shipgate.intent("안내문 초안 써 줘") is None)
check("올리기 줄 읽기", shipgate.parse("요약: 고침\n올리기: SHOP 운영 | 절차대로") == ("SHOP 운영", "절차대로"))
check("'올리기: 없음'은 없음", shipgate.parse("올리기: 없음") is None)

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/server.err", "w"))
srv.stdout.readline()
time.sleep(0.8)
try:
    print("1. 운영 서비스를 고치는 부탁: 지시에 안내, 끝나면 올리기 카드")
    clear()
    st, r = call("/capture", {"text": "shop 도화지 보정 고쳐줘 그림이 날아가 ZSHIP1 천천히", "mode": "task"})
    A = r["parts"][0]["id"]
    check("끝남", wait_for(lambda: status(A) == "done", 90))
    L = log()
    check("지시문에 [올리기까지]", "[올리기까지]" in L)
    check("운영 서비스라는 말", "지금 실제로 쓰고 있는 서비스를 고치는 부탁" in L)
    check("올리기 카드가 뜸", wait_for(lambda: ship_asks(A), 10))
    a = ship_asks(A)[0]
    check("카드 제목·내용: %s / %s" % (a["title"], a["what"][:60]), "올릴까요" in a["title"] and "SHOP 운영에 도화지 보정" in a["what"])
    more = json.loads(a["more"] or "{}")
    check("허용하면·거절하면 말", ("이어서 올리고" in more.get("if_yes", "") or "이어서 운영 서버에 넣고" in more.get("if_yes", ""))
          and "그대로" in more.get("if_no", ""))   # polish6-1210 운영 서비스는 '운영 서버에 넣고'로 말한다
    time.sleep(2.0)
    check("일이 끝나도 카드는 남음", ship_asks(A))
    st, s = call("/state")
    check("화면 상태(asks)에 카드가 보임", any(x.get("id") == a["id"] for x in (s.get("asks") or [])))

    print("2. 허락 전: 운영 서버 폴더에 쓰는 명령은 그대로 묻기(설정 '매번 묻기')")
    check("쓰기는 카드로 물음", tool(A, "mkdir -p ~/shop-host/releases/abc123") == "pending")

    print("3. 카드를 허용하면 이어서 올리기, 그 차례 동안만 운영 서버 폴더를 다룸")
    clear()
    st, r = call("/ask/%d" % a["id"], {"allow": True})
    check("허용 200", st == 200)
    check("이어서 도는 중", wait_for(lambda: status(A) == "running", 30))
    check("[올리기 허락] 지시", wait_for(lambda: "[올리기 허락]" in log(), 10))
    check("차례 중에는 운영 서버 쓰기가 통과", tool(A, "mkdir -p ~/shop-host/releases/abc123") == "allowed")
    check("지우기는 그대로 막힘", tool(A, "rm -rf ~/shop-host/releases/old") in ("denied", "pending"))
    check("끝남", wait_for(lambda: status(A) == "done", 60))
    time.sleep(0.5)
    check("끝나면 허락이 거둬짐", tool(A, "ln -sfn x ~/shop-host/current") == "pending")
    check("다 올렸으니 새 카드 없음", not ship_asks(A))
    check("쪽지", "올리기를 허락받아" in (row(A).get("notes") or ""))

    print("3-1. 플롭-600 올린 뒤에는 화면을 새로 열어도 '올리기'가 다시 뜨지 않음")
    def kv(k):
        with db() as c:
            r = c.execute("SELECT v FROM kv WHERE k=?", (k,)).fetchone()
        return json.loads(r[0]) if r and r[0] else None
    def ship_btn(jid):
        st, s = call("/state")
        d = next((x for x in (s.get("done") or []) if x.get("id") == jid), None) or {}
        return any(b.get("id") == "ship" for b in (d.get("next") or []))
    check("잘 올린 차례는 올라간 것으로 남김", (kv("ship_done:%d" % A) or {}).get("finished"))
    check("결과 글에 '올리기 전'이 있어도 단추 없음", not ship_btn(A))
    check("새로 열어도(다시 물어도) 단추 없음", not ship_btn(A))
    clear()
    st, r = call("/jobs/%d/followup" % A, {"text": "올려 줘. 이 일에서 준비해 둔 것을 올리고 잘 됐는지 확인까지 해 줘. ZSHIP3"})
    check("한 번 더 눌러도 받음: %s" % st, st == 200)
    check("다시 끝남", wait_for(lambda: status(A) == "done" and "[올리기 허락]" in log(), 60))
    time.sleep(0.8)
    check("'이미 올라가 있어 새로 올리지 않았어요'에는 새 카드 없음", not ship_asks(A))
    check("그 뒤에도 단추 없음", not ship_btn(A))

    print("3-2. 올리기에 실패하면 올라간 것으로 치지 않음")
    clear()
    st, r = call("/jobs/%d/followup" % A, {"text": "올려 줘. 이 일에서 준비해 둔 것을 올리고 잘 됐는지 확인까지 해 줘. ZSHIP4"})
    check("다시 끝남", wait_for(lambda: status(A) == "done" and "[올리기 허락]" in log(), 60))
    check("완료 대신 막힘을 기록", wait_for(lambda: (kv("ship_done:%d" % A) or {}).get("outcome") == "blocked", 10))
    check("못 올렸으면 승인 카드와 단추 없음", not ship_asks(A) and not ship_btn(A))
    import roundlog
    st, _ = call("/jobs/%d/followup" % A, {"text": roundlog.SHIP_SAY})
    check("오래 열어 둔 화면에서 다시 눌러도 작업을 반복하지 않음", st == 409 and status(A) == "done")
    clear()
    st, r = call("/jobs/%d/followup" % A, {"text": "올려 줘. 이 일에서 준비해 둔 것을 올리고 잘 됐는지 확인까지 해 줘. ZSHIP5"})
    check("일부만 올린 차례도 끝남", wait_for(lambda: status(A) == "done" and "ZSHIP5" in log(), 60))
    check("일부만 올렸으면 막힘", wait_for(lambda: (kv("ship_done:%d" % A) or {}).get("outcome") == "blocked", 10))
    check("일부만 올린 뒤에도 재승인 없음", not ship_asks(A) and not ship_btn(A))

    print("4. 올려 달라는 부탁인데 '올리지 않았어'로 끝나면 카드, 거절하면 그대로")
    st, r = call("/capture", {"text": "캡션 사이트 오류 고쳐서 운영에 올려줘 ZSHIP2", "mode": "task"})
    B = r["parts"][0]["id"]
    check("끝남", wait_for(lambda: status(B) == "done", 60))
    check("카드", wait_for(lambda: ship_asks(B), 10))
    b = ship_asks(B)[0]
    check("올려 달라고 하셨던 일이라는 말", "올려 달라고 하셨던" in b["what"])
    st, r = call("/ask/%d" % b["id"], {"allow": False})
    time.sleep(0.5)
    check("거절하면 일은 끝남 그대로", status(B) == "done")
    check("미뤘다는 쪽지", "올리기는 미뤘어요" in (row(B).get("notes") or ""))

    print("5. 올릴 것이 없는 일: 카드 없음, 안내에는 운영 말 없음")
    clear()
    st, r = call("/capture", {"text": "안내문 초안 써 줘", "mode": "task"})
    C = r["parts"][0]["id"]
    check("끝남", wait_for(lambda: status(C) == "done", 60))
    time.sleep(0.5)
    check("카드 없음", not ship_asks(C))
    check("운영 서비스 말은 안 붙음", "지금 실제로 쓰고 있는 서비스를 고치는 부탁" not in log())

    print("5-1. 이어 시킨 말로 하는 일이 바뀌면 일 이름도 바뀜")
    clear()
    st, r = call("/jobs/%d/followup" % C, {"text": "고른 안으로 실제 안내문 완성해 줘 ZTITLE"})
    check("이어 시키기 200: %s" % st, st == 200)
    check("다시 끝남", wait_for(lambda: status(C) == "done" and "[이어서 시키는 말]" in log(), 60))
    time.sleep(0.5)
    check("이름 안내가 지시에 붙음", "[일 이름]" in log())
    check("이름이 바뀜: %s" % row(C).get("title"), row(C).get("title") == "고른 안내문 완성하기")
    with db() as c:
        dt = c.execute("SELECT title FROM done WHERE job_id=? ORDER BY id DESC LIMIT 1", (C,)).fetchone()
    check("끝난 일 목록에도 새 이름", dt and dt[0] == "고른 안내문 완성하기")
    check("쪽지", "이름을 바꿨어요" in (row(C).get("notes") or ""))
    clear()
    st, r = call("/jobs/%d/followup" % C, {"text": "멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘."})
    check("하던 것 잇기만 하는 말은 끝남", wait_for(lambda: status(C) == "done" and "[이어서 시키는 말]" in log(), 60))
    check("이름 안내 없음", "[일 이름]" not in log())

    print("6. 모두 맡기기: 운영 서버 폴더 읽기는 지나가고, 쓰기는 거절")
    st, r = call("/permissions", {"allow_level": "every"})
    check("모두 맡기기 켬: %s" % st, st == 200)
    check("읽기만 하는 명령은 통과", tool(C, "readlink ~/shop-host/current; git -C ~/shop-host log -1 --format='%h %ci' 2>&1") == "allowed")
    check("쓰는 명령은 거절", tool(C, "mkdir -p ~/shop-host/releases/zz") == "denied")
    check("비밀 파일은 거절", tool(C, "cat ~/shop-host/.env") == "denied")

    print("\n모두 통과: %d개" % ok_n)
finally:
    srv.terminate()
