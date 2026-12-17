#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.9 시험: 부탁마다 내용을 보고 가장 잘할 AI 를 고른다 (route.py).  python3 tests/v19_test.py
고르는 방식은 v1.10 에서 능력 카드로 바뀌었고(tests/v110_test.py), 여기서는 1.9 에서 약속한 동작이 그대로인지 본다."""
import json, os, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
os.environ.setdefault("HUB_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub19-"))
PORT, LLM_PORT = 8961, 8962
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
ok_n = 0


def shim(name, script):
    with open("%s/%s" % (tmp, name), "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod("%s/%s" % (tmp, name), 0o755)
    return "%s/%s" % (tmp, name)


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


# ---------------------------------------------------------------- 가짜 로컬 모델 서버 (OpenAI 호환, 글만 답함)
class LLMHandler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        body = json.dumps({"data": [{"id": "fake-gemma"}]}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        d = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        allm = json.dumps(d["messages"], ensure_ascii=False)
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()
        if "받은 글:" in allm and not d.get("tools"):
            src = d["messages"][-1]["content"].split("<<<")[-1].split(">>>")[0].strip()
            t = json.dumps({"items": [{"raw": src, "title": "로컬이 다듬은 일", "cat": "작업실", "body": src, "plan": ["읽기", "만들기"], "size": "light"}]}, ensure_ascii=False)
        elif d.get("tools"):
            t = "[검토]\n요약: 로컬이 처리함\n파일: 없음"
        else:
            t = "로컬이 답합니다"
        self.wfile.write(("data: " + json.dumps({"choices": [{"index": 0, "delta": {"content": t}}]}, ensure_ascii=False) + "\n\n").encode())
        self.wfile.write(b"data: [DONE]\n\n")


llm = ThreadingHTTPServer(("127.0.0.1", LLM_PORT), LLMHandler)
llm.daemon_threads = True
threading.Thread(target=llm.serve_forever, daemon=True).start()

CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "cats": [{"name": "비밀", "match": "비밀일기", "desc": "밖으로 나가면 안 되는 것"}],
    "local_only_cats": ["비밀"],
    "engines": {
        "claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")},
        "gemini": {"type": "agy", "bin": shim("agy", "fake_agy.py")},
        "local": {"type": "openai", "base_url": "http://127.0.0.1:%d/v1" % LLM_PORT, "model": "fake-gemma", "label": "Gemma"},
    },
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet", "gemini"], "work": ["claude", "gemini", "local"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
}
json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1", FAKE_PLAN_DELAY="0.2")
env.pop("HUB_PARALLEL", None)
env["HUB_CARDS"] = os.environ["HUB_CARDS"] = HERE + "/cards-test.json"   # 못박아 둔 시험용 능력 카드 (진짜 값이 바뀌어도 시험은 그대로)

# ---------------------------------------------------------------- 1. 고르는 규칙만 따로 (서버 없이)
print("1. 고르는 규칙")
os.environ["HUB_DATA"] = tmp + "/data"
sys.path.insert(0, HUB)
import route  # noqa: E402


class E:
    def __init__(self, name, type_, label, auth="subscription", conf=None):
        self.name, self.type, self.label, self.auth, self.conf = name, type_, label, auth, conf or {}


C, G, L = E("claude", "claude_code", "Claude"), E("gemini", "agy", "Gemini"), E("local", "openai", "Gemma", "local")
both = [(C, ""), (G, "")]


def who(text, cands=both, **kw):
    return route.rank(cands, route.request(text), **kw)[1]


for text, want in [("요즘 동호회 음악 모임 동향 조사해줘", "gemini"), ("이 pdf 읽고 요약해줘", "gemini"), ("안내문 초안 써줘", "claude"),
                   ("로그인 버그 고쳐줘", "claude"), ("다운로드 폴더 정리해줘", "claude"), ("포스터 이미지 만들어줘", "gemini"),
                   ("모임 구조 설계해줘", "claude"), ("여행기 10회 해설 써줘", "claude")]:
    check("「%s」 → %s" % (text, want), who(text)["engine"] == want)
check("까닭이 한 줄로 나온다", who("요즘 동향 조사해줘")["why"] == "찾아보고 조사하는 일이라 Gemini에게 맡겼어요.")
p = who("이것 좀 해줘")
check("가릴 것이 없으면 적힌 순서대로", p["engine"] == "claude" and p["by"] == "order" and "순서" in p["why"])
check("순서를 바꿔 적으면 가릴 것이 없을 때 그 순서를 따른다", who("이것 좀 해줘", [(G, ""), (C, "")])["engine"] == "gemini")
check("순서가 뒤여도 더 잘하는 AI 가 맡는다", who("안내문 초안 써줘", [(G, ""), (C, "")])["engine"] == "claude")
check("맡길 AI 가 하나뿐이면 그 AI", who("조사해줘", [(C, "")])["by"] == "only")
check("로컬만 있어도 고른다", who("조사해줘", [(L, "")])["engine"] == "local")
check("쉬운 일은 가벼운 AI 에게", route.rank([(C, ""), (L, "")], route.request("x", need="simple", level="easy"))[1]["engine"] == "local")
check("로컬은 인터넷 조사를 못 한다고 본다", route.rank([(L, ""), (C, "")], route.request("최신 동향 조사해줘"))[1]["engine"] == "claude")
p = who("로그인 버그 고쳐줘", used={"claude": 99})
check("한도를 거의 다 썼으면 가벼운 일은 양보한다", p["engine"] == "gemini" and p["by"] == "save" and "99%" in p["why"] and "Claude가 더 맞지만" in p["why"])
p = who("이것 좀 해줘", used={"claude": 96})
check("가릴 것이 없는 일도 한도가 찼으면 양보하고 까닭을 바르게 적는다", p["engine"] == "gemini" and p["by"] == "save" and "96%" in p["why"] and "순서" not in p["why"])
check("유튜브 주소만 보내도 영상을 볼 수 있는 AI 에게", who("https://youtube.com/watch?v=abc")["engine"] == "gemini")
check("한도가 넉넉하면 양보하지 않는다", who("로그인 버그 고쳐줘", used={"claude": 70})["engine"] == "claude")
check("큰 일은 한도가 차도 잘하는 AI 에게", route.rank(both, route.request("x", need="code", size="heavy"), used={"claude": 99})[1]["engine"] == "claude")
check("나누는 AI 의 판단이 낱말 규칙보다 앞선다", route.rank(both, route.request("버그 고쳐줘", need="research"))[1]["engine"] == "gemini")
check("하던 대화는 가릴 것이 없으면 잇는다", route.rank([(G, ""), (C, "")], route.request("그건 왜?", role="talk"), stick="claude")[1]["by"] == "stick")
check("하던 대화가 있어도 뚜렷이 더 맞는 AI 가 있으면 바꾼다", route.rank(both, route.request("요즘 환율 어때?", role="talk"), stick="claude")[1]["engine"] == "gemini")
check("AI 를 짚어 말하면 알아듣는다", route.named("제미나이로 조사해줘", [C, G, L]) == "gemini" and route.named("클로드한테 맡겨줘", [C, G, L]) == "claude"
      and route.named("젬마 말고 Gemma로 해줘", [C, G, L]) == "local")
check("AI 이름이 나와도 시키는 말이 아니면 넘어간다", route.named("제미나이가 뭐야", [C, G, L]) is None and route.named("클로드 요금 알아봐줘", [C, G, L]) is None)
G2 = E("gemini", "agy", "Gemini", conf={"good": {"write": 3, "research": 0}})
check("설정의 good 으로 잘하는 일을 바꿀 수 있다", "write" in route.goods(G2) and "research" not in route.goods(G2)
      and route.goods(E("x", "acp", "X", conf={"good": ["code"]})) == ["code"])
att = "회의 내용 정리해줘\n\n[첨부]\n- 음성: /x/a.m4a\n  받아쓴 글: 없음 (화면에서 받아쓰지 못했다)"
check("받아쓰지 못한 음성이 붙으면 들을 수 있는 AI 에게", who(att)["engine"] == "gemini")
check("받아쓴 글이 있는 음성은 평소대로", who("안내문 써줘\n\n[첨부]\n- 음성: /x/a.m4a\n  받아쓴 글: 안녕하세요")["engine"] == "claude")


# ---------------------------------------------------------------- 2. 서버에서
def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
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


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def done(jid, sec=40):
    return wait_for(lambda: (lambda j: j if j["status"] in ("done", "failed") else None)(job(jid)), sec)


def cap(text, **kw):
    c, d = call("/capture", dict({"text": text}, **kw))
    assert c == 200, d
    return d


def talk_done(rid, sec=25):
    return wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x["done"]), None), sec)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("2. 일: 내용을 보고 고른다")
    check("버전 1.9 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 9))
    e = call("/engines")[1]
    check("고르는 방식이 보인다 (기본: 가장 잘할 AI)", {k: e["route"][k] for k in ("mode", "save")} == {"mode": "best", "save": "balance"})
    check("엔진마다 잘하는 일이 보인다", "찾아보고 조사하기" in next(x for x in e["engines"] if x["name"] == "gemini")["good"]
          and "글쓰기" in next(x for x in e["engines"] if x["name"] == "claude")["good"])
    d = cap("요즘 동호회 음악 모임 동향 조사해줘")
    p = d["parts"][0]
    check("받자마자 누가 맡을지와 까닭이 온다", p["pick"]["engine"] == "gemini" and p["pick"]["why"].startswith("찾아보고 조사하는 일이라"))
    j = done(p["id"])
    check("조사하는 일은 Gemini 가 끝낸다", j["status"] == "done" and j["engine"] == "gemini" and [r["engine"] for r in j["runs"] if r["kind"] != "gate"] == ["gemini"])   # gate: 1.15.1 보고 고쳐 쓰기
    check("끝난 일에도 까닭이 남는다", next(x for x in call("/state")[1]["done"] if x.get("id") == p["id"])["pick"]["label"] == "Gemini")
    d = cap("안내문 초안 써줘")
    j = done(d["parts"][0]["id"])
    check("글쓰기는 Claude 가 끝낸다", j["status"] == "done" and j["engine"] == "claude" and j["pick"]["need"] == "write")
    check("계획의 이름표도 고른 AI", all(s["who"] == "Claude" for s in j["plan"]))
    d = cap("이것 좀 해줘 need=research")
    p = d["parts"][0]
    check("낱말로 못 가리면 처음에는 적힌 순서", p["pick"]["engine"] == "claude")
    j = done(p["id"])
    check("나누는 AI 가 성격을 적어 주면 다시 고른다", j["engine"] == "gemini" and j["pick"]["by"] == "ai" and j["pick"]["need"] == "research")
    check("분석하려고 AI 를 따로 부르지 않는다 (받은 글 하나에 나누기 한 번)", sum(r["runs"] for r in call("/usage/detail")[1]["by_engine"] if r["kind"] == "plan") == 3)
    d = cap("요즘 동향 조사해줘", engine="claude")
    j = done(d["parts"][0]["id"])
    check("직접 고르면 그 AI 가 맡는다", j["engine"] == "claude" and j["pick"]["by"] == "user" and "직접 고르셔서" in j["pick"]["why"])
    d = cap("제미나이로 안내문 초안 써줘")
    j = done(d["parts"][0]["id"])
    check("글에서 AI 를 짚어 말하면 그 AI 가 맡는다", j["engine"] == "gemini" and j["pick"]["by"] == "user")
    d = cap("비밀일기 정리해줘")
    j = done(d["parts"][0]["id"])
    check("내 컴퓨터에서만 하기로 한 분류는 로컬 모델이", j["engine"] == "local" and j["pick"]["by"] == "local")
    check("그런 글은 나누기도 바깥 AI 에게 보내지 않는다", sum(r["runs"] for r in call("/usage/detail")[1]["by_engine"] if r["kind"] == "plan") == 5
          and not [r for r in j["runs"] if r["engine"] != "local"])

    print("3. 바로 답하기도 고른다")
    d = cap("오늘 뭐 하면 좋을까?")
    t = talk_done(d["talk"]["reply_id"])
    check("가릴 것이 없는 물음은 적힌 순서의 첫 AI", t and t.get("engine") == "claude" and "순서" in (t.get("why") or ""))
    d = cap("요즘 환율 시세 어때?")
    t = talk_done(d["talk"]["reply_id"])
    check("찾아봐야 하는 물음은 Gemini 가 답한다", t and t.get("engine") == "gemini" and t["why"].startswith("찾아보고 조사하는 일이라"))
    d = cap("그건 왜 그럴까?")
    t = talk_done(d["talk"]["reply_id"])
    check("이어지는 물음은 하던 AI 가 잇는다", t and t.get("engine") == "gemini" and "이어서" in t["why"])

    print("4. 한도와 넘기기")
    call("/internal/usage", {"five": 99, "fiveReset": time.time() + 3600})
    d = cap("로그인 버그 고쳐줘")
    p = d["parts"][0]
    check("Claude 한도가 거의 찼으면 가벼운 일은 Gemini 에게", p["pick"]["engine"] == "gemini" and "99%" in p["pick"]["why"])
    j = done(p["id"])
    check("그 일은 Gemini 가 끝낸다", j["status"] == "done" and j["engine"] == "gemini")
    check("품질만 보기로 바꾸면", call("/engines", {"route": {"save": "quality"}})[1]["route"]["save"] == "quality")
    d = cap("로그인 버그 또 고쳐줘")
    check("한도가 차도 잘하는 AI 에게 맡긴다", d["parts"][0]["pick"]["engine"] == "claude")
    done(d["parts"][0]["id"])
    call("/engines", {"route": {"save": "balance"}})
    call("/internal/usage", {"five": 10, "fiveReset": time.time() + 3600})
    d = cap("한도시험 안내문 초안 써줘")
    j = done(d["parts"][0]["id"])
    check("고른 AI 가 한도에 닿으면 다음 AI 가 이어받는다", j["status"] == "done" and [r["engine"] for r in j["runs"] if r["kind"] != "gate"] == ["claude", "gemini"]
          and j["pick"]["by"] == "handoff" and "Claude가 한도에 닿아 Gemini가 이어받았어요" in j["pick"]["why"])
    d = cap("안내문 초안 써줘")
    p = d["parts"][0]
    check("가장 맞는 AI 가 쉬는 중이면 그 사정을 적고 다음 AI 에게", p["pick"]["engine"] == "gemini" and p["pick"]["by"] == "cool" and "쉬는 중" in p["pick"]["why"])
    done(p["id"])

    print("5. 예전 방식으로 되돌리기")
    check("순서대로 하기로 바꾸면", call("/engines", {"route": {"mode": "order"}})[1]["route"]["mode"] == "order")
    check("설정 파일에 남는다", json.load(open(tmp + "/data/config.json"))["route"]["mode"] == "order")
    check("역할 순서는 그대로다", [r["engine"] for r in call("/engines")[1]["roles"]["work"]] == ["claude", "gemini", "local"])
    call("/engines", {"roles": {"work": ["gemini", "claude"]}})
    d = cap("회의록 초안 써줘")
    p = d["parts"][0]
    check("내용과 상관없이 적힌 순서의 첫 AI", p["pick"]["engine"] == "gemini" and p["pick"]["by"] == "order")
    done(p["id"])
    check("틀린 값은 거절", call("/engines", {"route": {"mode": "random"}})[0] == 400 and call("/engines", {"route": {}})[0] == 400)
    call("/engines", {"route": {"mode": "best"}, "roles": {"work": ["claude", "gemini", "local"]}})
    check("한 번에 방식과 순서를 함께 바꿀 수 있다", call("/engines")[1]["route"]["mode"] == "best" and len(call("/engines")[1]["roles"]["work"]) == 3)

    print("6. 구독 없이 로컬만")
    call("/engines", {"roles": {"plan": ["local"], "talk": ["local"], "work": ["local"]}})
    d = cap("요즘 동향 조사해줘")
    j = done(d["parts"][0]["id"])
    check("로컬 하나뿐이면 로컬이 맡는다", j["status"] == "done" and j["engine"] == "local" and j["pick"]["by"] == "only")
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
