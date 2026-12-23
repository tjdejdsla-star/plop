#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""가짜 claude 로 서버 전체 흐름을 시험한다:  python3 tests/smoke.py"""
import json, os, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
os.environ.setdefault("PLOP_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="ploptest-")
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT="8911",
           PLOP_CLAUDE=tmp + "/claude", ANTHROPIC_API_KEY="should-be-removed", PYTHONDONTWRITEBYTECODE="1",
           PLOP_LANG="ko")
os.makedirs(tmp + "/Work")
with open(tmp + "/claude", "w") as f:  # 가짜 claude 를 실행 파일로 감싼다
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
BASE = "http://127.0.0.1:8911"
ok_n = 0


def start():
    p = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE)
    p.stdout.readline()
    return p


def call(path, body=None, headers=None, method=None):
    h = {"Content-Type": "application/json"}
    h.update(headers or {})
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None, headers=h,
                                 method=method or ("POST" if body is not None else "GET"))
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def wait_for(fn, sec=15):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


srv = start()
try:
    events = []
    def listen():
        with urllib.request.urlopen(BASE + "/events", timeout=60) as r:
            for line in r:
                if line.startswith(b"data:"):
                    ev = json.loads(line[5:])
                    if "jobs" in ev:
                        events.append(ev)
    threading.Thread(target=listen, daemon=True).start()

    t0 = time.time()
    c, d = call("/capture", {"text": "여행기 해설 써줘, 안내서 아이디어, 그리고 Mac 정리 방법 알려줘", "from": "hub"})
    check("일 2개와 물음 1개로 갈린다", c == 200 and len(d["parts"]) == 2 and d.get("talk"))
    check("6초 안에 답한다 (%.2f초)" % (time.time() - t0), time.time() - t0 < 6)
    check("규칙으로 문구가 다듬어진다: " + d["parts"][0]["title"], d["parts"][0]["title"] == "여행기 해설 쓰기")
    check("처음 단계는 받음(0)", call("/state")[1]["jobs"][0]["step"] in (0, 1, 2))
    st = wait_for(lambda: (lambda s: s if len(s["done"]) == 2 else None)(call("/state")[1]), 30)
    check("두 일이 모두 끝까지 간다", st is not None)
    _tk = lambda s: [t for t in s["talk"] if not (t.get("extra") or {}).get("trace")]   # v1.14: 일로 간 말의 기록 줄(trace)은 빼고 본다
    tk = wait_for(lambda: (lambda L: L if len(L) == 2 and L[1]["done"] else None)(_tk(call("/state")[1])))
    check("물음에는 바로 답한다: " + (tk[1]["text"] if tk else ""), tk and tk[0]["role"] == "me" and tk[1]["text"].startswith("바로 답합니다"))
    check("Claude 가 다듬은 문구로 바뀐다", st["done"][0]["title"].startswith("다듬은"))
    check("결과 파일 경로가 남는다", st["done"][0].get("path", "").startswith("_AI작업실/drafts/플롭-"))
    # 한 번에 하나씩 할 때(PLOP_PARALLEL=1)는 줄에서 기다리는 단계(1)도 보인다. 동시에 할 때는 바로 작업(2)으로 간다.
    need = {1, 2, 3, 4} if os.environ.get("PLOP_PARALLEL") == "1" else {2, 3, 4}
    wait_for(lambda: need <= {j["step"] for e in list(events) for j in e["jobs"]}, 5)  # 마지막 알림이 조금 늦게 닿을 수 있다
    steps = sorted({j["step"] for e in list(events) for j in e["jobs"]})
    check("실시간 알림에 단계 변화가 보인다 %s" % steps, need <= set(steps))
    check("과정 목록이 따라 바뀐다", any(p["s"] == "c" and i == 1 for e in events for j in e["jobs"] for i, p in enumerate(j["plan"])))
    check("한도 비율과 Gemini 횟수가 기록된다", st["usage"]["five"] == 37 and st["usage"]["week"] == 17 and st["usage"].get("weekReset") and st["usage"]["gemini"] == 2)
    check("끝낸 일 수가 오늘 칸에 들어간다", st["usage"]["days"][-1] == 2 and len(st["usage"]["days"]) == 7)
    c, d = call("/usage/detail")
    check("일별 사용 기록이 있다", d["totals"]["output_tokens"] >= 600 and d["top_jobs"])

    # 바로 답하기
    talks = []
    def listen_talk():
        with urllib.request.urlopen(BASE + "/events", timeout=60) as r:
            ev = None
            for line in r:
                if line.startswith(b"event:"):
                    ev = line[6:].strip()
                elif line.startswith(b"data:") and ev == b"talk":
                    talks.append(json.loads(line[5:]))
    threading.Thread(target=listen_talk, daemon=True).start()
    time.sleep(0.3)
    c, d = call("/capture", {"text": "르네상스랑 바로크 차이가 뭐야?"})
    check("물음은 일 목록에 올리지 않는다", d["parts"] == [] and d["talk"]["reply_id"])
    rid = d["talk"]["reply_id"]
    wait_for(lambda: any(x["id"] == rid and x["done"] for x in talks))
    mine = [x for x in talks if x["id"] == rid]
    live, fin = [x["text"] for x in mine[:-1]], (mine[-1]["text"] if mine else "")   # 쓰는 중에 온 글자들, 다 쓴 글
    check("답이 글자가 늘어나며 실시간으로 온다 (%d번)" % len(mine), len(mine) >= 3 and len(live[0]) < len(live[-1]) and all(b.startswith(a) for a, b in zip(live, live[1:])))
    # voice-1203: 쓰는 동안은 AI 가 쓴 글자 그대로, 말끝(해요체)은 다 쓴 뒤에만 맞춘다
    check("다 쓴 답만 말끝을 해요체로 맞춘다: " + fin[:9], live[-1].startswith("이어서 답합니다. ") and fin.startswith("이어서 답해요. "))
    c, d = call("/capture", {"text": "안녕"})
    check("인사도 일이 아니라 대화로 간다", d["parts"] == [] and d.get("talk"))
    c, d = call("/capture", {"text": "이건 넘겨"})
    rid = d["talk"]["reply_id"]
    tk = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x["done"]), None))
    check("대화 쪽에서 일로 보이면 일 목록으로 넘긴다: " + tk["text"], tk["text"].startswith("일로 맡겼어요") and (tk.get("extra") or {}).get("moved"))
    wait_for(lambda: not call("/state")[1]["jobs"], 20)
    c, d = call("/capture", {"text": "표 만들어줘", "mode": "ask"})
    check("물어보기로 정해 보내면 일로 넘기지 않는다", d["parts"] == [] and d.get("talk"))
    c, d = call("/capture", {"text": "이거 뭐야?", "mode": "task"})
    check("맡기기로 정해 보내면 물음도 일이 된다", len(d["parts"]) == 1 and not d.get("talk"))
    c, d = call("/capture", {"text": "한도 얼마야?"})
    rid = d["talk"]["reply_id"]
    tk = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x["done"]), None))
    check("한도에 닿으면 받아 두고 쉬운 말로 알린다: " + tk["text"], not tk.get("failed") and "받아 뒀어요" in tk["text"] and "한도" in tk["text"])   # 플롭-481
    wait_for(lambda: not call("/state")[1]["jobs"], 20)
    n_done = len(call("/state")[1]["done"])
    call("/capture", {"text": "한도시험 하기", "mode": "task"})
    check("일하다 한도에 닿으면 풀린 뒤 스스로 이어서 끝낸다", wait_for(lambda: len(call("/state")[1]["done"]) == n_done + 1, 90))

    # 승인 중계: 허용
    c, d = call("/capture", {"text": "저장소에 push 해줘"})
    ask = wait_for(lambda: (call("/state")[1]["asks"] or [None])[0])
    check("허락 요청이 확인 카드로 뜬다: %s / %s" % (ask and ask["kind"], ask and ask["title"]), ask and ask["kind"] == "보내기" and "git push" in ask["what"])
    check("기다리는 일에 표시가 붙는다", any(j.get("waiting") for j in call("/state")[1]["jobs"]))
    check("허용을 누른다", call("/ask/%d" % ask["id"], {"allow": True})[1].get("ok"))
    check("같은 카드에 두 번 답하면 거절", call("/ask/%d" % ask["id"], {"allow": True})[0] == 409)
    st = wait_for(lambda: (lambda s: s if s["done"] and s["done"][0].get("summary") == "push 했어요" else None)(call("/state")[1]))   # voice-1203: 요약도 해요체로 남는다
    check("허용 뒤 일이 이어져 끝난다", st is not None)
    jid = next(r for r in [call("/jobs/%d" % d["parts"][0]["id"])[1]["job"]])
    check("해가 없는 명령은 카드 없이 통과하고 기록이 남는다", any(n["t"].startswith("자동 허용") for n in jid["notes"]) and not call("/state")[1]["asks"])
    # 한 번 허락하면 기억 (v1.3)
    rem = call("/remembered")[1]["items"]
    check("허락한 종류가 기억된다: " + (rem[0]["sig"] if rem else ""), len(rem) == 1 and rem[0]["sig"].startswith("보내기:git push"))
    check("확인 카드에 기억 표시가 있었다", ask.get("remember") is True)
    c, d = call("/capture", {"text": "한 번 더 push 해줘"})
    st = wait_for(lambda: (lambda s: s if len([x for x in s["done"] if x.get("summary") == "push 했어요"]) == 2 else None)(call("/state")[1]), 30)
    check("같은 종류는 다시 묻지 않고 끝난다", st is not None and not st["asks"])
    check("기억한 허락이 기록에 남는다", any(n["t"].startswith("기억한 허락") for n in call("/jobs/%d" % d["parts"][0]["id"])[1]["job"]["notes"]))
    check("기억 지우기", call("/remembered/forget", {"sig": rem[0]["sig"]})[1].get("ok") and not call("/remembered")[1]["items"])
    # 승인 중계: 거절
    call("/capture", {"text": "다시 push 해줘"})
    ask = wait_for(lambda: (call("/state")[1]["asks"] or [None])[0])
    call("/ask/%d" % ask["id"], {"allow": False})
    check("거절한 것은 기억하지 않는다", not call("/remembered")[1]["items"])
    st = wait_for(lambda: (lambda s: s if s["done"] and "거절" in (s["done"][0].get("summary") or "") else None)(call("/state")[1]))
    check("거절하면 그 단계 없이 끝난다", st is not None)

    # 실패, 다시 하기, 순서
    call("/worker", {"action": "pause"})
    ids = [p["id"] for p in call("/capture", {"text": "가 하기, 나 하기, 다 하기"})[1]["parts"]]
    wait_for(lambda: all(j["step"] == 1 for j in call("/state")[1]["jobs"]))
    call("/order", {"ids": [ids[2], ids[0], ids[1]]})
    check("순서 바꾸기", [j["id"] for j in call("/state")[1]["jobs"]] == [ids[2], ids[0], ids[1]])
    srv.terminate(); srv.wait(); srv = start()
    check("껐다 켜도 순서와 일이 남는다", [j["id"] for j in call("/state")[1]["jobs"]] == [ids[2], ids[0], ids[1]])
    check("멈춤 상태도 남는다", call("/health")[1]["worker"] == "paused")
    call("/worker", {"action": "resume"})
    check("이어서 처리", wait_for(lambda: not call("/state")[1]["jobs"], 30))
    jid = call("/capture", {"text": "일부러 실패 하기"})[1]["parts"][0]["id"]
    j = wait_for(lambda: next((j for j in call("/state")[1]["jobs"] if j.get("failed")), None))
    check("실패가 화면 상태에 보인다: " + (j or {}).get("error", ""), j is not None)
    check("끝난 일에 이어서 시키기", call("/jobs/%d/followup" % ids[0], {"text": "표로 바꿔줘"})[0] == 200)
    check("이어서 시킨 일도 끝난다", wait_for(lambda: call("/jobs/%d" % ids[0])[1]["job"]["status"] == "done" and len([r for r in call("/jobs/%d" % ids[0])[1]["job"]["runs"] if r["kind"] != "gate"]) == 2))   # gate: 1.15 보고 고쳐 쓰기

    # 안쪽 통로
    c, d = call("/internal/asks", {"kind": "설치", "title": "이 도구 설치할까요", "what": "PDF 도구", "from": "이번 주 살펴볼 도구", "timeout": 0})
    aid = d["id"]
    check("바깥 조각이 카드 올리기", call("/internal/asks/%d" % aid)[1]["status"] == "pending")
    call("/ask/%d" % aid, {"allow": True})
    check("답 읽기", call("/internal/asks/%d?wait=5" % aid)[1]["status"] == "allowed")
    call("/internal/done", {"title": "이번 주 살펴볼 도구 2개 추림", "cat": "작업실", "path": "reports/weekly/2026-11-25.html"})
    check("끝낸 일 알림", call("/state")[1]["done"][0]["title"].startswith("이번 주"))
    c, d = call("/internal/asks", {"kind": "명령", "title": "t", "what": "w", "timeout": 1})
    check("답이 없으면 자동 거절", call("/internal/asks/%d?wait=5" % d["id"])[1]["status"] == "expired")
    call("/internal/usage", {"week": 42})
    check("사용량 써넣기", call("/state")[1]["usage"]["week"] == 42)

    # 내가 할 일 (v1.2)
    c, d = call("/capture", {"text": "내일 열쇠 반납해야 해"})
    check("내가 직접 할 일은 일 목록이 아니라 mine 으로 간다", d["parts"] and d["parts"][0].get("mine") is True and "talk" not in d)
    st = call("/state")[1]
    mid = d["parts"][0]["id"]
    check("state 에 mine 과 worker 가 있다", any(m["id"] == mid and not m["done"] for m in st["mine"]) and st["worker"] in ("idle", "busy", "paused"))
    check("mine 은 jobs 에 올라가지 않는다", not any("열쇠" in j["raw"] for j in st["jobs"]))
    call("/mine/%s" % mid, {"done": True})
    m = next(m for m in call("/state")[1]["mine"] if m["id"] == mid)
    check("내가 할 일 끝냄 표시", m["done"] and m.get("at") and m.get("day"))
    call("/mine/%s" % mid, {"done": False})
    check("끝냄 되돌리기", not next(m for m in call("/state")[1]["mine"] if m["id"] == mid)["done"])
    c, d2 = call("/capture", {"text": "은행 가서 입금해야 해", "mode": "task"})
    check("mode task 면 가르지 않고 일로", not d2["parts"][0].get("mine"))
    c, h = call("/mine/%s/hand" % mid, {})
    st = call("/state")[1]
    check("AI 일로 넘기기", c == 200 and not any(m["id"] == mid for m in st["mine"]) and call("/jobs/%d" % h["id"])[0] == 200)
    check("넘긴 뒤에는 없는 할 일", call("/mine/%s" % mid, {"done": True})[0] == 404)
    c, d3 = call("/capture", {"text": "안내문 초안 써줘, 내일 병원 예약 전화해야 해"})
    check("섞인 글은 일과 내가 할 일로 나뉜다", [bool(p.get("mine")) for p in d3["parts"]] == [False, True])
    wait_for(lambda: not call("/state")[1]["jobs"], 40)
    check("끝낸 일에 일 번호가 붙는다", isinstance(call("/state")[1]["done"][0].get("id"), int))

    # 잠금
    check("터널로 온 요청은 안쪽 통로 거절", call("/internal/done", {"title": "x"}, {"Cf-Connecting-Ip": "1.2.3.4"})[0] == 403)
    check("모르는 Host 거절", call("/state", headers={"Host": "evil.example"})[0] == 403)
    check("다른 사이트 Origin 거절", call("/capture", {"text": "x"}, {"Origin": "https://evil.example"})[0] == 403)
    req = urllib.request.Request(BASE + "/capture", data=b'{"text":"x"}', headers={"Content-Type": "text/plain"})
    try:
        urllib.request.urlopen(req); code = 200
    except urllib.error.HTTPError as e:
        code = e.code
    check("JSON 이 아닌 형식 거절", code == 415)
    check("단축어 키 파일이 없으면 거절", call("/capture", {"text": "x"}, {"X-Plop-Key": "abc"})[0] == 401)
    open(tmp + "/data/shortcut.key", "w").write("s3cret\n")
    check("단축어 키가 틀리면 거절", call("/capture", {"text": "x", "from": "shortcut"}, {"X-Plop-Key": "nope"})[0] == 401)
    check("터널로 온 단축어는 키가 없으면 거절", call("/capture", {"text": "x", "from": "shortcut"}, {"Cf-Connecting-Ip": "1.2.3.4"})[0] == 401)
    check("단축어 키가 맞으면 받는다", call("/capture", {"text": "메모 하나 정리해줘", "from": "shortcut"}, {"X-Plop-Key": "s3cret", "Cf-Connecting-Ip": "1.2.3.4"})[0] == 200)
    html = urllib.request.urlopen(BASE + "/").read().decode()
    check("화면에 PLOP_API 표시가 한 번 들어간다", html.count('<script>window.PLOP_API=""</script>') == 1 and html.find('window.PLOP_API=""') < 4200)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
