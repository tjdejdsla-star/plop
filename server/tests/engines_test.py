#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""엔진 바꿔 끼우기, 메신저, 조작판, 바깥 알림 통로 시험 (가짜 프로그램과 가짜 모델 서버로):  python3 tests/engines_test.py"""
import json, os, re, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
os.environ.setdefault("HUB_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# voice-1203: 가짜 AI 는 "답합니다"·"처리함"으로 말하지만, plop 은 다 쓴 답과 요약의 말끝을 해요체로 맞춰 남긴다. 아래 시험은 남은 글을 본다.
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
_real = tempfile.mkdtemp(prefix="hubeng-")
tmp = _real + "-link"  # macOS 의 /tmp → /private/tmp 처럼, 바로가기를 거친 경로에서도 돌아야 한다
os.symlink(_real, tmp)
PORT, LLM_PORT, HOOK_PORT = 8921, 8922, 8923
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/Work/운영서버")
os.makedirs(tmp + "/data")
open(tmp + "/Work/CLAUDE.md", "w").write("규칙 파일\n")
open(tmp + "/Work/.env", "w").write("SECRET=1\n")
ok_n = 0


def shim(name, script):
    with open("%s/%s" % (tmp, name), "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod("%s/%s" % (tmp, name), 0o755)
    return "%s/%s" % (tmp, name)


# ---------------------------------------------------------------- 가짜 로컬 모델 서버 (OpenAI 호환)
LLM = {"tool_results": [], "calls": 0, "refused_stream_options": 0}


class LLMHandler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        body = json.dumps({"data": [{"id": "fake-gemma"}]}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        d = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if "stream_options" in d and LLM["refused_stream_options"] < 1:  # 옵션을 모르는 서버 흉내: 한 번 거절
            LLM["refused_stream_options"] += 1
            body = b'{"error": "unknown field stream_options"}'
            self.send_response(400); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
            return
        LLM["calls"] += 1
        msgs = d["messages"]
        allm = json.dumps(msgs, ensure_ascii=False)
        tools = [t["function"]["name"] for t in d.get("tools") or []]
        tool_msgs = [m for m in msgs if m["role"] == "tool"]
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()

        def chunk(delta, usage=None):
            o = {"choices": [{"index": 0, "delta": delta}]}
            if usage:
                o["usage"] = usage
            self.wfile.write(("data: " + json.dumps(o, ensure_ascii=False) + "\n\n").encode()); self.wfile.flush()

        def call(name, args):
            chunk({"tool_calls": [{"index": 0, "id": "c%d" % LLM["calls"], "function": {"name": name, "arguments": ""}}]})
            s = json.dumps(args, ensure_ascii=False)
            chunk({"tool_calls": [{"index": 0, "function": {"arguments": s[:10]}}]})
            chunk({"tool_calls": [{"index": 0, "function": {"arguments": s[10:]}}]})

        def text(t):
            for i in range(0, len(t), 6):
                chunk({"content": t[i:i + 6]}); time.sleep(0.02)

        jid = (re.search(r"플롭-(\d+)-", allm) or [None, "x"])[1]
        fn = "_AI작업실/drafts/플롭-%s-로컬.md" % jid
        if "받은 글:" in allm and not tools:
            src = msgs[-1]["content"].split("<<<")[-1].split(">>>")[0].strip()
            items = [{"raw": p.strip(), "title": "로컬이 다듬은 " + p.strip()[:8], "cat": "작업실", "body": p.strip(), "plan": ["읽기", "만들기"], "size": "light"}
                     for p in re.split(r",|\n", src) if p.strip()]
            text(json.dumps({"items": items}, ensure_ascii=False))
        elif "write_file" in tools:
            LLM["tool_results"] = [m["content"] for m in tool_msgs]
            n = len(tool_msgs)
            if n == 0:
                text("[단계 1]\n"); call("read_file", {"path": "CLAUDE.md"})
            elif n == 1:
                call("read_file", {"path": ".env"})
            elif n == 2:
                call("write_file", {"path": fn, "content": "로컬 결과\n"})
            elif n == 3:
                call("run_command", {"command": "ls _AI작업실/drafts", "description": "결과 폴더 보기"})
            elif n == 4:
                call("run_command", {"command": "rm -rf _AI작업실/drafts", "description": "지우기"})
            elif n == 5:
                call("write_file", {"path": "운영서버/x.txt", "content": "x"})
            elif n == 6:
                call("run_command", {"command": "git push origin main", "description": "올리기"})
            else:
                text("[검토]\n요약: 로컬이 처리함\n파일: " + fn)
        else:
            text("로컬이 답합니다" + (" (이어서)" if sum(1 for m in msgs if m["role"] == "user") > 1 else ""))
        chunk({}, {"prompt_tokens": 50, "completion_tokens": 20})
        self.wfile.write(b"data: [DONE]\n\n")


HOOKS = []


class HookHandler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        HOOKS.append(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
        self.send_response(200); self.send_header("Content-Length", "2"); self.end_headers(); self.wfile.write(b"ok")


for port, handler in ((LLM_PORT, LLMHandler), (HOOK_PORT, HookHandler)):
    srv_ = ThreadingHTTPServer(("127.0.0.1", port), handler)
    srv_.daemon_threads = True
    threading.Thread(target=srv_.serve_forever, daemon=True).start()

# ---------------------------------------------------------------- 설정
CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "cats": [{"name": "글쓰기", "match": "글|보고서", "desc": "글 쓰는 일"}],
    "blocked_dirs": ["운영서버"],
    "engines": {
        "claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")},
        "gemini": {"type": "agy", "bin": shim("agy", "fake_agy.py")},
        "codex": {"type": "codex", "bin": shim("codex", "fake_codex.py")},
        "local": {"type": "openai", "base_url": "http://127.0.0.1:%d/v1" % LLM_PORT, "model": "fake-gemma", "label": "Gemma"},
        "ghost": {"type": "codex", "bin": tmp + "/no-such-program"},
        "deadlocal": {"type": "openai", "base_url": "http://127.0.0.1:9/v1"},
    },
    "roles": {"plan": ["local"], "talk": ["local"], "work": ["local"]},
    "channels": {"hook": {"type": "webhook", "url": "http://127.0.0.1:%d/" % HOOK_PORT, "events": ["ask", "done", "failed", "msg"]}},
    "controls": [{"id": "lamp", "label": "시험 등", "check": {"command": ["test", "-f", tmp + "/lamp"]},
                  "actions": {"start": {"label": "켜기", "steps": [{"run": ["false"], "optional": True}, {"run": ["touch", tmp + "/never"], "unless": {"command": ["true"]}},
                                                             ["touch", tmp + "/lamp"]], "expect": "on"},
                              "stop": {"label": "끄기", "steps": [["mv", tmp + "/lamp", tmp + "/lamp.off"]], "expect": "off", "confirm": True}}}],
}
json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1", ANTHROPIC_API_KEY="x")


def call(path, body=None, headers=None):
    h = {"Content-Type": "application/json"}
    h.update(headers or {})
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None, headers=h,
                                 method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=70) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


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


def agent(aid, st=None):   # 자리 번호가 아니라 이름으로 찾는다: 목록 맨 앞에는 plop 자신이 있다 (v1.13 예약)
    return next((a for a in (st or state())["agents"] if a["id"] == aid), {})


def roles(**r):
    c, d = call("/engines", {"roles": r})
    assert c == 200, d
    return d


def job_done(jid, sec=40):
    return wait_for(lambda: (lambda j: j if j["status"] in ("done", "failed") else None)(call("/jobs/%d" % jid)[1]["job"]), sec)


def talk_done(rid, sec=20):
    return wait_for(lambda: next((x for x in state()["talk"] if x["id"] == rid and x["done"]), None), sec)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
first = srv.stdout.readline().decode()
try:
    print("1. 구독 없이 로컬 모델만으로")
    check("켜질 때 쓰는 AI 이름이 나온다: " + first.strip(), "Gemma" in first)
    c, h = call("/health")
    check("상태에 엔진별 유무가 나온다", h["engines"]["local"] == "ok" and h["engines"]["ghost"] == "missing" and h["engines"]["deadlocal"] == "missing")
    c, e = call("/engines?models=1")
    loc = next(x for x in e["engines"] if x["name"] == "local")
    check("엔진 목록: 로컬은 내 컴퓨터, 모델 이름이 보인다", loc["auth"] == "local" and loc["models"] == ["fake-gemma"] and set(loc["roles"]) == {"plan", "talk", "work"})
    c, d = call("/capture", {"text": "보고서 초안 써줘, 그리고 지금 뭐 하고 있어?"})
    check("일 1개와 물음 1개로 갈린다 (분류는 설정에서)", len(d["parts"]) == 1 and d.get("talk") and d["parts"][0]["cat"] == "글쓰기")
    jid = d["parts"][0]["id"]
    tk = talk_done(d["talk"]["reply_id"])
    check("로컬 모델이 바로 답한다: %s" % (tk and tk["text"]), tk and tk["text"] == "로컬이 답해요" and tk.get("engine") == "local")
    check("모르는 옵션을 거절하는 서버에도 맞춰 다시 보낸다", LLM["refused_stream_options"] == 1)
    ask = wait_for(lambda: next((a for a in state()["asks"] if "git push" in a["what"]), None), 30)
    check("로컬 모델의 바깥 전송도 확인 카드로 온다: %s" % (ask and ask["title"]), ask and ask["kind"] == "보내기")
    j = call("/jobs/%d" % jid)[1]["job"]
    check("하는 중인 일에 엔진 이름이 붙는다", j["engine"] == "local" and all(p["who"] == "Gemma" for p in j["plan"]))
    call("/ask/%d" % ask["id"], {"allow": False, "note": "올리지 마"})
    j = job_done(jid)
    check("로컬 모델이 일을 끝까지 한다: %s" % j.get("result", {}).get("summary"), j["status"] == "done" and j["result"]["summary"] == "로컬이 처리했어요")
    check("결과 파일이 작업실에 생긴다", os.path.exists(tmp + "/Work/" + j["result"]["path"]) and j["result"]["path"].endswith("로컬.md"))
    tr = LLM["tool_results"]
    check("규칙 파일은 읽는다", tr[0].startswith("규칙 파일"))
    check("비밀 파일은 읽지 않는다: " + tr[1], "비밀 파일" in tr[1])
    check("작업실 안 쓰기는 묻지 않고 된다", tr[2].startswith("저장했습니다"))
    check("읽기만 하는 명령은 카드 없이 된다", "로컬.md" in tr[3] and any(n["t"].startswith("자동 허용") for n in j["notes"]))
    check("지우는 명령은 실행하지 않는다: " + tr[4][:30], "쓸 수 없습니다" in tr[4] and os.path.isdir(tmp + "/Work/_AI작업실/drafts"))
    check("금지 폴더에는 쓰지 않는다", "쓸 수 없습니다" in tr[5] and not os.path.exists(tmp + "/Work/운영서버/x.txt"))
    check("거절한 말이 모델에게 전해진다", "올리지 마" in tr[6])
    c, d = call("/capture", {"text": "아까 그거 이어서 말해줘?", "mode": "ask"})
    tk = talk_done(d["talk"]["reply_id"])
    check("이어 물으면 앞 대화를 기억한다: " + tk["text"], "(이어서)" in tk["text"])
    c, u = call("/usage/detail")
    check("사용 기록에 토큰이 쌓인다", u["totals"]["input_tokens"] >= 100)
    check("끝난 일이 바깥 통로로 나간다", wait_for(lambda: any(x["kind"] == "done" for x in HOOKS)) and any(x["kind"] == "ask" for x in HOOKS))

    print("2. 설정만 바꿔 다른 AI 로")
    e = roles(plan=["gemini"], talk=["gemini"], work=["gemini"])
    check("화면에서 엔진 순서를 바꿀 수 있다", e["roles"]["work"][0]["engine"] == "gemini")
    check("바꾼 것이 설정 파일에 남는다", json.load(open(tmp + "/data/config.json"))["roles"]["work"] == ["gemini"])
    c, d = call("/capture", {"text": "모임 자료 정리해줘"})
    j = job_done(d["parts"][0]["id"])
    check("Gemini 가 나누고 처리한다: %s / %s" % (j["title"], j["result"]["summary"]), j["title"].startswith("제미나이가 다듬은") and j["result"]["summary"] == "제미나이가 처리했어요" and j["engine"] == "gemini")
    c, d = call("/capture", {"text": "안녕"})
    tk = talk_done(d["talk"]["reply_id"])
    check("Gemini 가 답한다: " + tk["text"], tk["text"].startswith("제미나이가 답해요"))
    check("Gemini 는 일할 때 ACP 로 돌고 토큰이 적힌다", any(r["engine"] == "gemini" and r["kind"] == "work" and r["input_tokens"] == 100 for r in j["runs"]))
    check("작업실 안에 쓰는 것은 카드 없이 지나간다", os.path.exists(tmp + "/Work/" + j["result"]["path"]) and not state()["asks"])
    call("/jobs/%d/followup" % j["id"], {"text": "조금 더 다듬어줘"})
    j = wait_for(lambda: (lambda x: x if x["status"] == "done" and x["result"]["summary"] == "이어서 끝냄" else None)(call("/jobs/%d" % j["id"])[1]["job"]), 30)
    check("이어서 시키면 Gemini 의 같은 대화로 잇는다", bool(j))
    c, d = call("/capture", {"text": "밖에쓰기 해줘", "mode": "task"})
    ask = wait_for(lambda: next((x for x in state()["asks"] if "바깥-제미나이.md" in x["what"]), None), 30)
    check("작업실 밖에 쓰려 하면 플롭 카드로 묻는다: %s" % (ask and ask["title"]), bool(ask) and not os.path.exists(tmp + "/Work/바깥-제미나이.md"))
    call("/ask/%d" % ask["id"], {"allow": True})
    j = job_done(d["parts"][0]["id"])
    check("허락하면 이어서 끝낸다", j["status"] == "done" and os.path.exists(tmp + "/Work/바깥-제미나이.md"))
    c, d = call("/capture", {"text": "밖에쓰기 또 해줘", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("한 번 허락한 종류는 다른 엔진이어도 다시 묻지 않는다", j["status"] == "done" and any(n["t"].startswith("기억한 허락") for n in j["notes"]) and not state()["asks"])
    call("/remembered/forget", {"all": True})
    c, d = call("/capture", {"text": "밖에쓰기 한 번 더 해줘", "mode": "task"})
    ask = wait_for(lambda: next((x for x in state()["asks"] if "바깥-제미나이.md" in x["what"]), None), 30)
    call("/ask/%d" % ask["id"], {"allow": False})
    j = job_done(d["parts"][0]["id"])
    check("거절하면 하지 않고 그렇게 적는다: " + j["result"]["summary"], j["result"]["summary"] == "쓰기를 거절당했어요")
    c, d = call("/capture", {"text": "지우기시험 비밀시험", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("지우는 명령과 비밀 파일 읽기는 카드 없이 거절: " + j["result"]["summary"], j["result"]["summary"] == "비밀 파일은 거절됐어요" and not state()["asks"])
    c, d = call("/capture", {"text": "지우기시험", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("지우기 거절: " + j["result"]["summary"], j["result"]["summary"] == "지우기는 거절됐어요")
    c, d = call("/capture", {"text": "말없이 멈추기", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("끝맺는 말 없이 멈추면 한 번 더 묻는다: " + j["result"]["summary"], j["result"]["summary"] == "다시 묻자 끝맺음" and any("한 번 더" in n["t"] for n in j["notes"]))
    cfg = json.load(open(tmp + "/data/config.json")); cfg["engines"]["acpbot"] = {"type": "acp", "cmd": [shim("agy", "fake_agy.py"), "acp"], "label": "ACP봇"}
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    wait_for(lambda: any(x["name"] == "acpbot" and x["ok"] for x in call("/engines")[1]["engines"]), 8)
    roles(talk=["acpbot"], work=["acpbot"])
    c, d = call("/capture", {"text": "모임 계획 정리해줘", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("ACP 를 아는 다른 프로그램도 설정 한 줄로 붙는다: %s" % j.get("engine"), j["status"] == "done" and j["engine"] == "acpbot" and j["plan"][0]["who"] == "ACP봇")
    roles(plan=["codex"], talk=["codex"], work=["codex"])
    c, d = call("/capture", {"text": "표 만들어줘"})
    j = job_done(d["parts"][0]["id"])
    check("Codex 가 처리한다: " + j["result"]["summary"], j["result"]["summary"] == "코덱스가 처리했어요" and j["engine"] == "codex")
    c, d = call("/capture", {"text": "뭐야?"})
    check("Codex 가 답한다", talk_done(d["talk"]["reply_id"])["text"] == "코덱스가 답해요")
    c, d = call("/capture", {"text": "이건 로컬로 해줘", "engine": "local", "mode": "task"})
    j = wait_for(lambda: (lambda j: j if j.get("engine") else None)(call("/jobs/%d" % d["parts"][0]["id"])[1]["job"]))
    check("한 번만 다른 AI 를 골라 맡길 수 있다", j["engine"] == "local")
    ask = wait_for(lambda: next((a for a in state()["asks"] if "git push" in a["what"]), None), 30)
    call("/ask/%d" % ask["id"], {"allow": True})
    job_done(d["parts"][0]["id"])
    check("모르는 엔진 이름은 거절", call("/engines", {"roles": {"work": ["nope"]}})[0] == 400)

    print("3. 막히면 다음 AI 로 넘기기")
    roles(plan=["ghost", "claude:sonnet"], talk=["deadlocal", "ghost", "claude:sonnet"], work=["ghost", "claude", "gemini"])
    c, d = call("/capture", {"text": "한도시험 하기", "mode": "task"})
    j = job_done(d["parts"][0]["id"], 60)
    check("없는 AI 는 건너뛰고, 한도에 닿은 Claude 대신 Gemini 가 이어받는다: " + j["result"]["summary"], j["result"]["summary"] == "이어받아 끝냄" and j["engine"] == "gemini")
    check("누가 넘겼는지 기록이 남는다", any("다음 AI 로 넘겨서" in n["t"] for n in j["notes"]))
    check("쉬는 엔진이 화면 상태에 보인다", any(x["name"] == "claude" and x.get("cool") for x in state()["engines"]))
    check("엔진별 사용 기록", {r["engine"] for r in j["runs"]} == {"claude", "gemini"})
    c, d = call("/capture", {"text": "한도 얼마야?"})
    tk = talk_done(d["talk"]["reply_id"])
    check("대화도 넘길 곳이 없으면 받아 두고 쉬운 말로 알린다: " + tk["text"], not tk.get("failed") and "받아 뒀어요" in tk["text"] and "Claude 사용 한도" in tk["text"])   # 플롭-481
    roles(talk=["ghost", "claude:sonnet", "gemini"])
    c, d = call("/capture", {"text": "한도 얼마야?"})
    tk = talk_done(d["talk"]["reply_id"])
    check("넘길 곳이 있으면 다음 AI 가 답한다: " + tk["text"], tk["text"].startswith("제미나이가 답해요") and tk.get("engine") == "gemini")
    roles(talk=["ghost"], work=["ghost"])
    c, d = call("/capture", {"text": "거기 누구 있어?"})
    tk = talk_done(d["talk"]["reply_id"])
    check("쓸 수 있는 AI 가 없으면 그렇게 알린다: " + tk["text"], tk.get("failed") and "찾지 못했어요" in tk["text"])
    c, d = call("/capture", {"text": "이거 해줘", "mode": "task"})
    j = job_done(d["parts"][0]["id"])
    check("일도 마찬가지로 멈추고 이유를 남긴다", j["status"] == "failed" and "찾지 못했어요" in j["error"])
    check("멈춘 일이 바깥 통로로 나간다", wait_for(lambda: any(x["kind"] in ("failed", "turn") for x in HOOKS)))  # polish-1210 줄에 든 일은 알림 둘(끝남·내 차례) 가운데 내 차례로 간다
    roles(plan=["local"], talk=["local"], work=["local"])

    print("4. 메신저 (에이전트가 보내고, 플롭에서 답하기)")
    sys.path.insert(0, HUB + "/clients")
    import hubmsg
    hubmsg.configure(url=BASE, agent="meeting", label="회의에이전트")
    os.environ.pop("PYTEST_CURRENT_TEST", None)
    check("에이전트가 알림을 보낸다", hubmsg.send("주간회의 자료를 캘린더에 넣었어요."))
    st = state()
    check("화면 상태에 말과 에이전트가 보인다", st["msgs"][-1]["text"].startswith("주간회의") and st["msgs"][-1]["from"] == "agent" and agent("meeting", st).get("label") == "회의에이전트" and agent("meeting", st)["unread"] == 1)
    check("알림이 바깥 통로로도 나간다", wait_for(lambda: any(x["kind"] == "msg" and x["title"] == "회의에이전트" for x in HOOKS)))
    got = {}
    t = threading.Thread(target=lambda: got.update(a=hubmsg.ask("책장을 다시 켤까요?", options=["네", "아니요"], timeout=30, poll=5)))
    t.start()
    q = wait_for(lambda: next((m for m in state()["msgs"] if m.get("waiting")), None))
    check("물음은 답을 기다리는 표시와 보기가 붙는다", q and q["options"] == ["네", "아니요"] and q["kind"] == "ask")
    check("보기 번호가 틀리면 거절", call("/msg/%d/reply" % q["id"], {"option": 5})[0] == 400)
    check("플롭에서 보기를 골라 답한다", call("/msg/%d/reply" % q["id"], {"option": 0})[0] == 200)
    t.join(10)
    check("답이 에이전트에게 돌아간다: %s" % got.get("a"), got.get("a") == "네")
    check("같은 물음에 두 번 답하면 거절", call("/msg/%d/reply" % q["id"], {"option": 1})[0] == 409)
    check("답한 물음은 기다림 표시가 풀린다", not any(m.get("waiting") for m in state()["msgs"]))
    ups = hubmsg.updates(987654321, timeout=0)
    check("다른 메신저에서 쓰던 큰 번호로 물어도 탈이 없다", ups == [])
    box = {}
    t = threading.Thread(target=lambda: box.update(u=hubmsg.updates(987654321, timeout=10)))
    t.start()
    time.sleep(0.5)
    c, d = call("/capture", {"text": "@회의에이전트 내일 날씨 뭐야"})
    check("플롭 입력창에서 @이름 으로 에이전트에게 말한다", c == 200 and d["parts"] == [] and d["msg"]["agent"] == "meeting")
    t.join(12)
    m = hubmsg.incoming(box["u"][0]) if box.get("u") else None
    check("에이전트가 기다리다 그 말을 받는다: %s" % (m and m["text"]), m and m["text"] == "내일 날씨 뭐야" and hubmsg.allowed(m))
    check("다음 번호부터 다시 물으면 비어 있다", hubmsg.updates(m["update_id"] + 1) == [])
    check("화면에서 에이전트에게 직접 말하기", call("/msg", {"agent": "meeting", "text": "상태"})[0] == 200 and hubmsg.updates(m["update_id"] + 1)[0]["message"]["text"] == "상태")
    with hubmsg.typing():
        check("쓰는 중 표시", wait_for(lambda: agent("meeting").get("typing")))
    hubmsg.set_commands([("today", "오늘 한눈에"), ("mac", "맥미니 상태")])
    check("빠른 단추 목록", agent("meeting")["commands"][1] == {"cmd": "mac", "desc": "맥미니 상태"})
    check("없는 에이전트에게는 못 보낸다", call("/msg", {"agent": "nobody", "text": "x"})[0] == 404)
    check("바깥에서 온 에이전트는 열쇠가 없으면 거절", call("/agent/send", {"agent": "meeting", "text": "x"}, {"Cf-Connecting-Ip": "1.2.3.4"})[0] == 401)
    os.makedirs(tmp + "/data/agents")
    open(tmp + "/data/agents/remote.key", "w").write("k3y\n")
    check("열쇠가 맞으면 바깥에서도 받는다", call("/agent/send", {"agent": "remote", "text": "밖에서 보냄", "kind": "report"}, {"Cf-Connecting-Ip": "1.2.3.4", "X-Agent-Key": "k3y"})[0] == 200)
    check("다른 에이전트의 열쇠로는 못 보낸다", call("/agent/send", {"agent": "meeting", "text": "x"}, {"Cf-Connecting-Ip": "1.2.3.4", "X-Agent-Key": "k3y"})[0] == 401)
    c, d = call("/agent/send", {"agent": "meeting", "text": "곧 닫히는 물음", "wait": True, "ttl": 1})
    check("답이 없으면 때가 지나 닫힌다", call("/agent/reply/%d?wait=5" % d["id"])[1]["status"] == "expired")
    call("/msg/read", {})
    check("읽음 처리", all(a["unread"] == 0 for a in state()["agents"]))
    p = subprocess.run([sys.executable, HUB + "/clients/hubmsg.py", "send", "명령줄에서 보냄"], env=dict(os.environ, HUB_URL=BASE, HUB_AGENT="cli"))
    check("명령줄로도 보낸다", p.returncode == 0 and state()["msgs"][-1]["text"] == "명령줄에서 보냄")

    print("5. 조작판")
    c, d = call("/controls")
    check("조작판 목록과 지금 상태", d["controls"][0]["id"] == "lamp" and d["controls"][0]["state"] == "off" and d["controls"][0]["actions"][1]["confirm"])
    check("켜기", call("/controls/lamp/start", {})[0] == 200)
    check("켜진 것이 보인다", wait_for(lambda: (lambda x: x["state"] == "on" and x["last"]["ok"])(call("/controls?fresh=1")[1]["controls"][0]) if os.path.exists(tmp + "/lamp") else None))
    check("이미 되어 있는 단계는 건너뛰고, 안 돼도 되는 단계는 넘어간다", not os.path.exists(tmp + "/never"))
    call("/controls/lamp/stop", {})
    check("끄기", wait_for(lambda: call("/controls?fresh=1")[1]["controls"][0]["state"] == "off"))
    check("없는 동작은 거절", call("/controls/lamp/explode", {})[0] == 409 and call("/controls/nope/start", {})[0] == 409)
    os.makedirs(tmp + "/llm")
    json.dump({"app": "notebook", "kind": "notebook", "task": "글 쓰는 중", "started": time.time(), "pid": os.getpid()}, open(tmp + "/llm/notebook.1.json", "w"))
    cfg = json.load(open(tmp + "/data/config.json")); cfg["llm_status_dir"] = tmp + "/llm"
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    check("로컬 모델이 지금 하는 일이 보인다", wait_for(lambda: (call("/controls")[1]["llm_now"] or [{}])[0].get("task") == "글 쓰는 중", 8))

    print("6. 설정이 깨져도")
    good = open(tmp + "/data/config.json").read()
    time.sleep(1.1)
    open(tmp + "/data/config.json", "w").write("{ 깨진 파일")
    check("깨진 설정은 무시하고 앞의 설정으로 계속 돈다", wait_for(lambda: call("/health")[1].get("config_error"), 8) and call("/engines")[1]["roles"]["work"][0]["engine"] == "local")
    time.sleep(1.1)
    open(tmp + "/data/config.json", "w").write(good)
    check("고치면 경고가 사라진다", wait_for(lambda: not call("/health")[1].get("config_error"), 8))
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
