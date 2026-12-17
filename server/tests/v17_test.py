#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.7 시험: 여러 일을 동시에, 읽기 허락은 한 번만, 플롭 밖 현황, 플롭 피드백.  python3 tests/v17_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.setdefault("HUB_FEEDBACK_MODE", "note")   # 이 묶음은 예전(1.7) 방식: 플롭 의견을 적어만 둔다. 1.11.5 의 바로 고치기는 v1115_test.py   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub17-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="3", PYTHONDONTWRITEBYTECODE="1", HUB_PARALLEL="3")   # 이 묶음은 셋 기준 (기본 10 은 parallel10_test.py)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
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
            return r.status, (data.decode("utf-8") if raw else json.loads(data))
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


def status():
    return call("/status.txt", raw=True)[1]


def task(text):
    return call("/capture", {"text": text, "mode": "task"})[1]["parts"][0]["id"]


def ask_tool(tool, inp):
    """Claude Code 가 허락을 구할 때와 같은 길. 카드가 뜨면 pending, 그냥 통과하면 allowed."""
    aid = call("/internal/asks", {"tool_name": tool, "tool_input": inp})[1]["id"]
    return aid, call("/internal/asks/%d" % aid)[1]["status"]


def card(aid):
    return next((a for a in call("/state")[1]["asks"] if a["id"] == aid), None)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:   # polish-1210 포트가 다른 시험에 잡혀 있으면 서버는 다음 포트로 켜진다(server.main) → 실제로 연 포트(data/port)로 묻는다
    BASE = "http://127.0.0.1:%d" % int(open(tmp + "/data/port").read().strip())
except (OSError, ValueError):
    pass
try:
    print("1. 여러 일을 동시에")
    check("버전 1.7 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 7))
    t0 = time.time()
    ids = [task("천천히 자료 %s 정리해줘" % n) for n in "가나다라"]
    both = wait_for(lambda: (lambda s: s if "지금 하는 일 3개" in s and "차례를 기다리는 일 1개" in s else None)(status()))
    check("셋이 함께 돌고 넷째는 차례를 기다린다", both is not None)
    check("현황 글에 일 이름과 단계가 보인다", "[작업, claude" in both or "[검토, claude" in both)
    check("하는 일 가운데 하나만 그만두기", call("/jobs/%d/cancel" % ids[1], {})[0] == 200)
    st = wait_for(lambda: (lambda s: s if len(s["done"]) == 3 else None)(call("/state")[1]), 30)
    took = time.time() - t0
    check("나머지 셋은 끝까지 간다 (%.1f초, 한 줄로 하면 12초 넘음)" % took, st is not None and took < 11.5)
    check("그만둔 일은 끝낸 일에 없다", ids[1] not in [d.get("id") for d in st["done"]])
    check("함께 도는 다른 일을 서로 알려 준다", any("(함께)" in (d.get("summary") or "") for d in st["done"]))
    check("일이 끝나면 쉬는 상태로 돌아온다", wait_for(lambda: call("/health")[1]["worker"] == "idle"))

    print("2. 엔진마다 동시에 맡는 수")
    json.dump({"engines": {"claude": {"max_parallel": 1}}}, open(tmp + "/data/config.json", "w"))
    time.sleep(4)
    a, b = task("천천히 하나 해줘"), task("천천히 둘 해줘")
    one = wait_for(lambda: (lambda s: s if "지금 하는 일 1개" in s and "차례를 기다리는 일 1개" in s else None)(status()))
    check("max_parallel 1 이면 그 엔진은 한 번에 하나만", one is not None)
    json.dump({"parallel": 1}, open(tmp + "/data/config.json", "w"))
    check("둘 다 끝난다", wait_for(lambda: len(call("/state")[1]["done"]) == 5, 30))
    time.sleep(3)
    a, b = task("천천히 셋 해줘"), task("천천히 넷 해줘")
    one = wait_for(lambda: (lambda s: s if "지금 하는 일 1개" in s and "차례를 기다리는 일 1개" in s else None)(status()))
    check("parallel 1 이면 예전처럼 한 줄로", one is not None)
    json.dump({}, open(tmp + "/data/config.json", "w"))
    check("모두 끝난다", wait_for(lambda: len(call("/state")[1]["done"]) == 7, 30))

    print("3. 읽기 허락은 처음 한 번만")
    aid, s = ask_tool("Read", {"file_path": "/tmp/h15/A.png"})
    c = card(aid)
    check("작업 폴더 밖 파일 읽기는 처음에 묻는다", s == "pending" and c and c.get("remember"))
    check("카드에 다음부터 묻지 않는 범위가 적혀 있다: " + c["what"][-40:], "/tmp" in c["what"] and "묻지 않" in c["what"])
    call("/ask/%d" % aid, {"allow": True})
    check("같은 자리의 다른 파일은 묻지 않는다", ask_tool("Read", {"file_path": "/tmp/h15/B.png"})[1] == "allowed")
    check("그 아래 다른 폴더도 묻지 않는다", ask_tool("Glob", {"pattern": "*.png", "path": "/tmp/other"})[1] == "allowed")
    aid, s = ask_tool("Read", {"file_path": "/opt/tool/readme.md"})
    check("다른 자리는 따로 묻는다", s == "pending")
    call("/ask/%d" % aid, {"allow": False})
    check("거절한 자리는 다음에도 묻는다", ask_tool("Read", {"file_path": "/opt/tool/other.md"})[1] == "pending")
    aid, s = ask_tool("Read", {"file_path": "/tmp/h15/telegram.json"})
    check("비밀 파일은 허락한 자리 안에 있어도 매번 묻는다", s == "pending" and not card(aid).get("remember"))
    call("/ask/%d" % aid, {"allow": False})
    home = os.path.expanduser("~")
    aid, s = ask_tool("Bash", {"command": "cd %s/Documents; head -c 5000 note.md; echo" % home})
    check("작업 폴더 밖을 읽기만 하는 명령은 처음에 묻는다", s == "pending" and card(aid).get("remember"))
    call("/ask/%d" % aid, {"allow": True})
    check("읽기만 하는 다른 명령은 묻지 않는다", ask_tool("Bash", {"command": "ls -la /usr/local/bin | head -20; wc -l /etc/hosts"})[1] == "allowed")
    check("고치는 명령은 여전히 묻는다", ask_tool("Bash", {"command": "cp /etc/hosts %s/Documents/hosts" % home})[1] == "pending")
    check("비밀 파일을 읽는 명령은 여전히 묻는다", ask_tool("Bash", {"command": "cat %s/.ssh/config" % home})[1] == "pending")
    check("결과를 파일로 쓰는 명령은 여전히 묻는다", ask_tool("Bash", {"command": "ls /etc > %s/list.txt" % home})[1] == "pending")
    for a in call("/state")[1]["asks"]:
        call("/ask/%d" % a["id"], {"allow": False})

    print("4. 플롭 밖에서 보는 현황")
    s = status()
    check("현황 글에 끝낸 일과 사용량이 있다", "오늘 끝난 일 7개" in s and "사용량:" in s)
    f = tmp + "/Work/_AI작업실/플롭-현황.md"
    check("작업실에 현황 파일이 생긴다", wait_for(lambda: os.path.exists(f) and "오늘 끝난 일 7개" in open(f, encoding="utf-8").read(), 30))

    print("5. 플롭에 남긴 플롭 피드백")
    c, d = call("/capture", {"text": "플롭 피드백: 끝낸 일 목록 글씨를 키워 주세요"})
    check("피드백이라고 쓰면 일로 돌리지 않고 적어 둔다", c == 200 and not d["parts"] and d["feedback"][0]["text"] == "끝낸 일 목록 글씨를 키워 주세요")
    tk = call("/state")[1]["talk"]
    check("받았다고 대화에 알린다", any(t["text"].startswith("plop 피드백으로 적어") for t in tk if t.get("kind") != "news"))  # polish-1210 voice-1203 앱 이름 'plop'. 같은 분에 끝난 일 소식(flow news)이 맨 끝에 붙어 [-1] 이 아닐 수 있음
    n_jobs = len(call("/state")[1]["jobs"])
    call("/capture", {"text": "플롭 글씨가 작아 보여"})
    check("AI 가 의견으로 알아본 말도 적어 둔다", wait_for(lambda: len(call("/feedback")[1]["items"]) == 2))
    d = call("/capture", {"text": "천천히 보고서 써줘, 플롭 화면 단추를 크게 해줘"})[1]
    check("일과 섞여 있으면 일은 일대로, 의견은 피드백으로", wait_for(lambda: len(call("/feedback")[1]["items"]) == 3)
          and wait_for(lambda: len(call("/state")[1]["done"]) == 8, 30))
    items = call("/feedback")[1]["items"]
    check("새 피드백만 고를 수 있다", len(call("/feedback?status=new")[1]["items"]) == 3)
    check("가져갔다고 표시하고 답을 단다", call("/feedback/%d" % items[-1]["id"], {"status": "taken", "note": "다음 화면 판에 넣습니다"})[1].get("ok"))
    st = call("/state")[1]
    check("state 에 피드백과 답이 보인다", [x for x in st["feedback"] if x["status"] == "taken" and x.get("note")])
    check("없는 번호는 거절", call("/feedback/999", {"status": "done"})[0] == 404)
    f = tmp + "/Work/_AI작업실/플롭-피드백.md"
    check("작업실에 피드백 파일이 생긴다", wait_for(lambda: os.path.exists(f) and "글씨를 키워" in open(f, encoding="utf-8").read()
                                              and "다음 화면 판에 넣습니다" in open(f, encoding="utf-8").read(), 30))
    check("현황 글에 새 피드백 수가 보인다", "plop 피드백 2개" in status())  # polish-1210 voice-1203 앱 이름 'plop'
    jid = task("천천히 플롭 단추 색 바꿔줘")
    r = call("/jobs/%d/feedback" % jid, {})[1]
    check("올라간 일을 피드백으로 옮길 수 있다", r.get("ok") and r.get("feedback") and
          wait_for(lambda: jid not in [j["id"] for j in call("/state")[1]["jobs"]], 15) and len(call("/feedback?status=new")[1]["items"]) == 3)
    check("화면에서 바로 남기면 대화에도 알린다", call("/feedback", {"text": "알림 소리를 바꿔 주세요", "say": True})[1].get("ok")
          and any("알림 소리" in t["text"] for t in call("/state")[1]["talk"] if t.get("kind") != "news"))  # polish-1210 같은 분의 끝난 일 소식이 맨 끝에 붙어 [-1] 이 아닐 수 있음
    import base64
    png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"0" * 64).decode()
    d = call("/capture", {"text": "플롭 피드백: 이 화면 단추가 잘려요", "files": [{"type": "image/png", "data": png}]})[1]
    check("의견에 붙인 화면 사진은 피드백에 함께 적힌다", d.get("files") == 1 and "[첨부]" in d["feedback"][0]["text"] and ".png" in d["feedback"][0]["text"])
    d = call("/capture", {"text": "천천히 이 사진 정리해줘", "mode": "task", "files": [{"type": "image/png", "data": png}]})[1]
    check("첨부가 붙은 일도 하나의 일로 올라가 끝난다", len(d["parts"]) == 1 and wait_for(lambda: d["parts"][0]["id"] in [x.get("id") for x in call("/state")[1]["done"]], 30))
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
