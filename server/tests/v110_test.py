#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.10 시험: AI 이름으로 정해 둔 표가 아니라 능력 카드와 부탁에 필요한 것을 맞춰 고르고, 결과로 배운다.  python3 tests/v110_test.py"""
import json, os, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
os.environ.setdefault("HUB_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub110-"))
PORT, LLM_PORT = 8971, 8972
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


# ---------------------------------------------------------------- 가짜 로컬 모델 서버 (LM Studio 흉내: /api/v0/models 로 모델의 사실을 알려 준다)
class LLMHandler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        if self.path.startswith("/api/v0/models"):
            d = {"data": [{"id": "embed-x", "type": "embeddings", "max_context_length": 2048, "state": "not-loaded"},
                          {"id": "fake-gemma-26b", "type": "vlm", "max_context_length": 262144, "loaded_context_length": 32768,
                           "capabilities": ["tool_use"], "state": "loaded"}]}
        else:
            d = {"data": [{"id": "fake-gemma-26b"}]}
        body = json.dumps(d).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        d = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.send_response(200); self.send_header("Content-Type", "text/event-stream"); self.end_headers()
        t = "[검토]\n요약: 로컬이 처리함\n파일: 없음" if d.get("tools") else "로컬이 답합니다"
        self.wfile.write(("data: " + json.dumps({"choices": [{"index": 0, "delta": {"content": t}}]}, ensure_ascii=False) + "\n\n").encode())
        self.wfile.write(b"data: [DONE]\n\n")


llm = ThreadingHTTPServer(("127.0.0.1", LLM_PORT), LLMHandler)
llm.daemon_threads = True
threading.Thread(target=llm.serve_forever, daemon=True).start()

CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {
        "claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")},
        "gemini": {"type": "agy", "bin": shim("agy", "fake_agy.py")},
        "local": {"type": "openai", "base_url": "http://127.0.0.1:%d/v1" % LLM_PORT, "label": "Gemma"},
    },
    "roles": {"plan": ["claude:sonnet"], "talk": ["gemini", "claude:sonnet"], "work": ["gemini", "claude", "local"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
}
json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1", FAKE_PLAN_DELAY="0.2")
env.pop("HUB_PARALLEL", None)
env["HUB_CARDS"] = HERE + "/cards-test.json"   # 못박아 둔 시험용 능력 카드 (진짜 값이 바뀌어도 시험은 그대로)

# ---------------------------------------------------------------- 1. 고르는 방식만 따로 (서버 없이)
os.environ["HUB_DATA"] = tmp + "/data"
os.environ["HUB_CARDS"] = HERE + "/cards-test.json"
sys.path.insert(0, HUB)
import route  # noqa: E402


class E:
    def __init__(self, name, type_, label, auth="subscription", **conf):
        self.name, self.type, self.label, self.auth, self.conf = name, type_, label, auth, conf


C, G, X = E("claude", "claude_code", "Claude"), E("gemini", "agy", "Gemini"), E("codex", "codex", "Codex")
S = E("small", "openai", "Phi", "local", model="phi-4-mini-3.8b")
M = E("mid", "openai", "Gemma", "local", model="google/gemma-4-26b-a4b")
B = E("big", "openai", "Qwen", "local", model="qwen3-72b")
A = E("hermes", "acp", "Hermes")
K = E("gpt", "openai", "GPT", "key", model="some-model")


def pick(cands, text, used=None, learned=None, stick=None, **kw):
    return route.rank(cands, route.request(text, **kw), used=used, learned=learned, stick=stick)[1]


print("1. 능력 카드")
c = route.card(C)
check("알려진 AI 는 처음 값이 있다 (인터넷·파일·그림·읽는 양·등급)", c["web"] and c["tools"] and c["see"] and c["hear"] is False and c["context"] == 200 and c["level"] == 5)
check("값마다 어디서 왔는지 적힌다", c["src"]["level"] in ("default", "auto") and c["cost"] == "subscription" and c["local"] is False)
check("모델에 따라 등급이 달라진다", route.card(C, "sonnet")["level"] == 4 and route.card(C, "haiku")["level"] == 3 and route.card(C, "sonnet")["src"]["level"] == "auto")
check("내 컴퓨터의 모델은 크기로 등급을 짐작한다", [route.card(e)["level"] for e in (S, M, B)] == [1, 2, 3] and route.card(M)["cost"] == "local" and route.card(M)["local"])
check("내 컴퓨터의 모델은 인터넷을 못 본다고 본다", route.card(M)["web"] is False and route.card(M)["tools"] is True)
check("처음 보는 AI 는 모르는 것을 모른다고 둔다", route.card(A)["web"] is None and route.card(A)["level"] == 3 and route.goods(A) == [])
U = E("hermes", "acp", "Hermes", card={"web": True, "level": 5, "context": 300, "note": "조사 전문"}, good=["research"])
c = route.card(U)
check("설정에서 고친 값이 가장 앞선다", c["web"] is True and c["level"] == 5 and c["context"] == 300 and c["note"] == "조사 전문" and c["src"]["web"] == "user" and route.goods(U) == ["research"])
check("틀린 값은 무시한다", route.card(E("x", "acp", "X", card={"level": "높음", "web": "yes", "context": -3}))["level"] == 3)
check("도구를 끈 엔진은 파일을 못 다룬다고 본다", route.card(E("x", "openai", "X", "local", no_tools=True))["tools"] is False)

print("2. 부탁에 필요한 것")
r = route.request("요즘 동호회 음악 모임 동향 조사해줘")
check("낱말로 가른다: 조사는 인터넷이 필요하다", r["kind"] == "research" and r["web"] and r["by"] == "rule" and r["level"] == 3)
r = route.request("설문 조사 결과 정리해줘", need="write", level="hard", uses=["long"], size="heavy")
check("나누는 AI 가 적어 준 것이 앞선다", r["kind"] == "write" and r["by"] == "ai" and not r["web"] and r["long"] and r["level"] == 5 and r["heavy"])
check("쉬운 일은 낮은 등급이면 된다", route.request("이거 번역해줘")["level"] == 2 and route.request("x", need="think", level="easy")["level"] == 2)
r = route.request("이거 봐줘\n\n[첨부]\n- 사진: /x/a.jpg")
check("사진이 붙으면 그림을 봐야 한다", r["see"] and not r["hear"] and r["kind"] is None)
check("주소가 있으면 인터넷이 필요하다", route.request("https://example.com 이거 뭐야")["web"])
check("모르는 값은 버린다", route.request("x", need="magic", level="extreme", uses=["fly", "web"])["web"] and route.request("x", need="magic")["kind"] is None)

print("3. 어떤 AI 를 붙였든 같은 방식으로")
p = pick([(M, ""), (C, "")], "오늘 서울 날씨 알아봐줘")
check("인터넷이 필요한 일은 인터넷을 볼 수 있는 AI 에게", p["engine"] == "claude" and p["by"] == "can" and p["why"] == "인터넷에서 찾아봐야 하는 일이라 인터넷을 볼 수 있는 Claude에게 맡겼어요.")
p = pick([(M, ""), (G, "")], "이 사진 봐줘\n\n[첨부]\n- 사진: /x/a.jpg")
check("그림을 봐야 하는 일은 그림을 볼 수 있는 AI 에게", p["engine"] == "gemini" and p["by"] == "can" and "그림을 볼 수 있는" in p["why"])
p = pick([(S, ""), (M, ""), (B, "")], "오늘 서울 날씨 알아봐줘")
check("해낼 AI 가 없으면 그 사정을 적고 가장 가까운 AI 에게", p["engine"] == "big" and p["by"] == "none" and "인터넷을 볼 수 있는 AI 가 없어서" in p["why"])
locals3 = [(S, ""), (M, ""), (B, "")]
check("로컬 모델만 여럿: 보통 일은 해낼 만한 모델에게", pick(locals3, "안내문 초안 써줘")["engine"] == "big")
p = pick(locals3, "이거 번역해줘")
check("로컬 모델만 여럿: 쉬운 일은 그 일을 해낼 가장 가벼운 모델에게", p["engine"] == "mid" and p["by"] == "level" and "가벼운" in p["why"])
p = pick(locals3, "x", need="think", level="hard")
check("로컬 모델만 여럿: 어려운 일은 가장 센 모델에게", p["engine"] == "big" and p["by"] == "level" and p["why"].startswith("어려운 일이라"))
check("순서를 바꿔 적어도 결과가 같다", pick([(B, ""), (S, ""), (M, "")], "x", need="think", level="hard")["engine"] == "big")
p = pick([(G, ""), (C, "")], "x", need="code", level="hard", size="heavy")
check("어렵고 큰 일은 등급이 높은 AI 에게", p["engine"] == "claude")
p = pick([(C, ""), (G, "")], "x", need="simple", level="easy")
check("쉬운 일은 등급이 남는 AI 보다 가벼운 AI 에게", p["engine"] == "gemini" and p["by"] == "level")
check("쉬운 일인지 모르면 순서를 따른다", pick([(C, ""), (G, "")], "이것 좀 해줘")["by"] == "order")
check("처음 보는 AI 는 할 수 있는지 몰라 조금 뒤로", pick([(A, ""), (G, "")], "오늘 서울 날씨 알아봐줘")["engine"] == "gemini")
check("그 AI 의 카드를 고치면 달라진다", pick([(G, ""), (U, "")], "오늘 서울 날씨 알아봐줘", need="research", level="hard", size="heavy")["engine"] == "hermes")
check("긴 자료는 한 번에 많이 읽는 AI 에게", pick([(C, ""), (G, "")], "x", need="write", uses=["long"])["engine"] == "claude"
      and pick([(X, ""), (G, "")], "x", uses=["long"])["engine"] == "gemini")
check("쓴 만큼 내는 AI 는 비슷하면 뒤로", pick([(K, ""), (A, "")], "이것 좀 해줘")["engine"] == "hermes")
check("같은 AI 도 모델이 다르면 따로 본다", pick([(C, "haiku"), (G, "")], "x", need="think", level="hard")["engine"] == "gemini")

print("4. 처음 값은 자료 파일에서 (cards.json)")
check("자료 파일이 읽힌다", "claude_code" in route.data()["engines"] and route.data()["models"])
alt = tmp + "/cards-alt.json"
json.dump({"updated": "2099-01-01", "status": "시험",
           "engines": {"agy": {"card": {"web": True, "tools": True, "see": True, "hear": True, "context": 1000, "level": 5}, "good": ["code"],
                               "evidence": [{"about": "code", "text": "시험용 근거", "url": "https://example.com/bench"}]},
                       "claude_code": {"card": {"web": True, "tools": True, "see": True, "hear": False, "context": 200, "level": 3}, "good": ["research"]}},
           "models": [{"match": "opus", "engine": "claude_code", "card": {"level": 4}, "good": ["write"]}]}, open(alt, "w"), ensure_ascii=False)
route.CARDS = alt
route._data_cache["v"] = None
check("파일만 바꾸면 고르는 기준이 바뀐다 (코드를 고치지 않는다)", pick([(C, ""), (G, "")], "로그인 버그 고쳐줘")["engine"] == "gemini"
      and pick([(G, ""), (C, "")], "요즘 동향 조사해줘")["engine"] == "claude")
check("근거가 카드에 함께 온다", route.card(G)["evidence"][0]["url"] == "https://example.com/bench" and route.card(G)["level"] == 5)
check("모델마다 따로 적을 수 있다", route.card(C, "opus")["level"] == 4 and route.goods(C, "opus") == ["write"] and route.goods(C) == ["research"])
route.CARDS = tmp + "/none.json"
route._data_cache["v"] = None
check("파일이 없어도 돈다", pick([(C, ""), (G, "")], "요즘 동향 조사해줘")["engine"] == "gemini" and route.card(M)["level"] == 2)
route.CARDS = os.path.join(HUB, "cards.json")
route._data_cache["v"] = None
d = route.data()
check("진짜 자료 파일이 바르게 읽히고 근거가 달려 있다", all(k in d["engines"] for k in ("claude_code", "agy", "codex", "acp", "openai:local", "openai:key"))
      and len(d["models"]) >= 5 and all(e.get("text") and (not e.get("url") or e["url"].startswith("https://")) for k in ("claude_code", "agy") for e in d["engines"][k]["evidence"])
      and route.card(C)["evidence"] and d.get("updated"))
check("진짜 자료의 특기는 모두 아는 종류다", all(k in route.TRAITS for e in list(d["engines"].values()) + d["models"] for k in (e.get("good") or {}))
      and all(k in route.NEEDS for e in d["engines"].values() for k in (e.get("by_kind") or {})))
route.CARDS = HERE + "/cards-test.json"
route._data_cache["v"] = None


class EM(E):   # 내놓는 모델 목록을 가진 엔진
    def models(self):
        return ["gemini-test-neon", "gemini-test-argon"]


GM = EM("gemini", "agy", "Gemini")
order, p = route.rank([(C, ""), (GM, "")], route.request("요즘 동향 조사해줘"))
check("같은 AI 안에서도 일에 맞는 모델을 고른다", p["engine"] == "gemini" and p["model"] == "gemini-test-argon" and order[0][1] == "gemini-test-argon")
order, p = route.rank([(C, ""), (GM, "")], route.request("포스터 이미지 만들어줘"))
check("권하는 모델이 없는 종류는 기본 모델로", p["engine"] == "gemini" and "model" not in p and order[0][1] == "")
check("모델을 못박아 적었으면 그대로 둔다", route.rank([(C, ""), (GM, "gemini-test-neon")], route.request("요즘 동향 조사해줘"))[0][0][1] == "gemini-test-neon"
      and route.model_for(EM("gemini", "agy", "Gemini", model="x"), "research") == "" and route.model_for(EM("gemini", "agy", "Gemini", by_kind=False), "research") == "")
check("그 엔진이 내놓지 않는 모델은 쓰지 않는다", route.model_for(G, "research") == "" and route.model_for(EM("gemini", "agy", "Gemini", by_kind={"research": "없는-모델"}), "research") == "")
check("설정에서 일의 종류별 모델을 바꿀 수 있다", route.model_for(EM("gemini", "agy", "Gemini", by_kind={"code": "gemini-test-neon"}), "code") == "gemini-test-neon")
check("AI 가 하나뿐이어도 일에 맞는 모델을 고른다", route.rank([(GM, "")], route.request("요즘 동향 조사해줘"))[1].get("model") == "gemini-test-argon")
W = E("w", "acp", "W", card={"web": True, "see": True}, good={"write": 1, "code": 0.5})
check("특기에는 정도가 있다 (뚜렷이 앞섬 1, 조금 앞섬 0.5)", route.good_w(W) == {"write": 1.0, "code": 0.5} and route.goods(W) == ["write", "code"]
      and route.good_w(E("w", "acp", "W", good=["think"])) == {"think": 1.0})
H = E("h", "acp", "H", card={"web": True, "see": True}, good={"code": 1})
check("조금 앞선 AI 보다 뚜렷이 앞선 AI 에게", pick([(W, ""), (H, "")], "로그인 버그 고쳐줘")["engine"] == "h" and pick([(H, ""), (W, "")], "안내문 초안 써줘")["engine"] == "w")

print("5. 결과로 배우기")
check("기록이 없으면 0", route.learn_adj() == 0)
check("말없이 끝난 일이 많아도 조금만 오른다", 0 < route.learn_adj(done=50) < 0.25)
check("좋아요는 올리고 별로와 실패는 내린다", route.learn_adj(done=3, up=3) > 0.4 and route.learn_adj(done=3, down=2) < -0.5 and route.learn_adj(failed=3) < -0.4)
check("별로가 실패보다 무겁다", route.learn_adj(done=2, down=2) < route.learn_adj(failed=2))
one = {("claude", "write"): route.learn_adj(done=1, down=1), ("claude", None): route.learn_adj(done=1, down=1)}
check("별로 한 번으로는 뒤집히지 않는다", pick([(C, ""), (G, "")], "안내문 초안 써줘", learned=one)["engine"] == "claude")
two = {("claude", "write"): route.learn_adj(done=2, down=2), ("claude", None): route.learn_adj(done=2, down=2)}
p = pick([(C, ""), (G, "")], "안내문 초안 써줘", learned=two)
check("별로가 거듭되면 다른 AI 에게 넘어간다", p["engine"] == "gemini" and p["by"] == "learn" and "그동안 결과가 더 좋았던" in p["why"])
check("그 종류의 일에서만 크게 반영된다", pick([(C, ""), (G, "")], "로그인 버그 고쳐줘", learned={("claude", "write"): -1.0})["engine"] == "claude")
up = {("gemini", "write"): route.learn_adj(done=4, up=4), ("gemini", None): route.learn_adj(done=4, up=4)}
check("좋아요가 쌓이면 특기가 아니던 AI 도 맡는다", pick([(C, ""), (G, "")], "안내문 초안 써줘", learned=up)["engine"] == "gemini")
check("꼭 필요한 것을 못 하는 AI 는 기록이 좋아도 맡지 않는다", pick([(M, ""), (C, "")], "오늘 날씨 알아봐줘", learned={("mid", "research"): 1.5, ("mid", None): 1.5})["engine"] == "claude")


# ---------------------------------------------------------------- 서버에서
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


def eng(name):
    return next(x for x in call("/engines")[1]["engines"] if x["name"] == name)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("6. 서버: 카드 보기와 고치기")
    check("버전 1.10 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 10))
    e = call("/engines")[1]
    check("고르는 방식에 배우기가 켜져 있다", {k: e["route"][k] for k in ("mode", "save", "learn")} == {"mode": "best", "save": "balance", "learn": True})
    check("일의 종류 이름과 자료 날짜가 온다", e["cards"]["names"]["research"] == "찾아보고 조사하기" and e["cards"]["updated"])
    c = eng("local")["card"]
    check("로컬 모델은 서버에 물어 스스로 채운다 (읽는 양, 도구, 올라와 있는 모델)", c["context"] == 32 and c["src"]["context"] == "auto"
          and c["tools"] is True and c["src"]["tools"] == "auto" and c["level"] == 2 and c["src"]["level"] == "auto")
    c = eng("claude")["card"]
    check("엔진마다 카드가 보인다", c["level"] == 5 and c["web"] is True and c["cost"] == "subscription" and "code" in c["good"])
    code, d = call("/engines", {"cards": {"local": {"level": 4, "web": True, "note": "검색 도구를 붙였음", "good": ["write"]}}})
    c = next(x for x in d["engines"] if x["name"] == "local")["card"]
    check("카드를 고칠 수 있다", code == 200 and c["level"] == 4 and c["web"] is True and c["src"]["level"] == "user" and c["note"] == "검색 도구를 붙였음" and c["good"] == ["write"])
    saved = json.load(open(tmp + "/data/config.json"))["engines"]["local"]
    check("설정 파일에 남고 다른 값은 그대로다", saved["card"] == {"level": 4, "web": True, "note": "검색 도구를 붙였음"} and saved["good"] == ["write"] and saved["label"] == "Gemma")
    call("/engines", {"cards": {"local": {"web": None}}})
    c = eng("local")["card"]
    check("한 가지만 되돌릴 수 있다", c["web"] is False and c["src"]["web"] == "default" and c["level"] == 4)
    call("/engines", {"cards": {"local": None}})
    c = eng("local")["card"]
    check("모두 되돌리면 스스로 알아낸 값으로", c["level"] == 2 and c["src"]["level"] == "auto" and "note" not in c and c["good"] == []
          and "card" not in json.load(open(tmp + "/data/config.json"))["engines"]["local"])
    call("/engines", {"cards": {"claude": {"level": 4}}})
    check("기본으로 있는 엔진도 고칠 수 있다", eng("claude")["card"]["level"] == 4 and json.load(open(tmp + "/data/config.json"))["engines"]["claude"]["card"] == {"level": 4})
    call("/engines", {"cards": {"claude": None}})
    check("틀린 값은 거절", call("/engines", {"cards": {"local": {"level": 9}}})[0] == 400 and call("/engines", {"cards": {"nobody": {"level": 3}}})[0] == 400
          and call("/engines", {"cards": {"local": {"speed": 3}}})[0] == 400 and call("/engines", {"cards": {"local": {"good": ["magic"]}}})[0] == 400
          and call("/engines", {"cards": {}})[0] == 400)

    print("7. 서버: 나누는 AI 가 적은 난이도와 꼭 필요한 것")
    d = cap("이것 좀 해줘 level=hard")
    p = d["parts"][0]
    check("처음에는 가릴 것이 없어 적힌 순서", p["pick"]["engine"] == "gemini" and p["pick"]["by"] == "order")
    j = done(p["id"])
    check("어려운 일이라고 적히면 등급이 높은 AI 가 맡는다", j["status"] == "done" and j["engine"] == "claude" and j["pick"]["by"] == "level" and j["pick"]["why"].startswith("어려운 일이라"))
    call("/engines", {"roles": {"work": ["local", "claude", "gemini"]}})
    d = cap("이것 좀 해줘 need=simple level=easy")
    j = done(d["parts"][0]["id"])
    check("쉬운 일은 로컬 모델이 맡는다", j["status"] == "done" and j["engine"] == "local")
    d = cap("이것 좀 해줘 need=simple level=easy uses=web")
    j = done(d["parts"][0]["id"])
    check("쉬워도 인터넷이 필요하면 인터넷을 볼 수 있는 AI 가", j["status"] == "done" and j["engine"] != "local" and j["pick"]["by"] == "can")
    call("/engines", {"cards": {"local": {"web": True}}})
    d = cap("이것 또 해줘 need=simple level=easy uses=web")
    j = done(d["parts"][0]["id"])
    check("로컬 모델의 카드에 인터넷을 적으면 로컬이 맡는다", j["status"] == "done" and j["engine"] == "local")
    call("/engines", {"cards": {"local": None}, "roles": {"work": ["claude", "gemini", "local"]}})

    d = cap("요즘 동호회 음악 모임 동향 조사해줘")
    p = d["parts"][0]
    j = done(p["id"])
    check("조사하는 일은 Gemini 의 조사에 맞는 모델이 맡는다", j["status"] == "done" and j["engine"] == "gemini" and j["pick"].get("model") == "gemini-test-argon"
          and [r["model"] for r in j["runs"] if r["kind"] != "gate"] == ["gemini-test-argon"])   # gate: 1.15.1 보고 고쳐 쓰기
    d = cap("제미나이로 안내문 초안 써줘")
    j = done(d["parts"][0]["id"])
    check("글에서 AI 만 짚어 말해도 그 안에서 맞는 모델을 고른다 (권하는 모델이 없으면 기본)", j["engine"] == "gemini" and j["pick"]["by"] == "user" and [r["model"] or "" for r in j["runs"] if r["kind"] != "gate"] == [""])

    print("8. 서버: 결과로 배우기")
    ids = []
    for n in range(2):
        d = cap("안내문 %d호 초안 써줘" % (n + 1))
        j = done(d["parts"][0]["id"])
        check("글쓰기 %d: 처음에는 Claude 가 맡는다" % (n + 1), j["status"] == "done" and j["engine"] == "claude")
        ids.append(j["id"])
    check("기록이 보인다", eng("claude")["record"]["done"] >= 2 and eng("claude")["record"]["down"] == 0)
    check("별로를 남긴다", call("/jobs/%d/rate" % ids[0], {"rate": -1})[1] == {"ok": True, "rate": -1})
    check("끝난 일 목록에 보인다", next(x for x in call("/state")[1]["done"] if x.get("id") == ids[0])["rate"] == -1 and job(ids[0])["rate"] == -1)
    d = cap("안내문 3호 초안 써줘")
    check("별로 한 번으로는 그대로 Claude", d["parts"][0]["pick"]["engine"] == "claude")
    ids.append(done(d["parts"][0]["id"])["id"])
    call("/jobs/%d/rate" % ids[1], {"rate": -1})
    call("/jobs/%d/rate" % ids[1], {"rate": -1})
    check("같은 일에 두 번 눌러도 한 번만 센다", eng("claude")["record"]["down"] == 2)
    d = cap("안내문 4호 초안 써줘")
    p = d["parts"][0]["pick"]
    check("별로가 거듭되면 다른 AI 가 맡는다", p["engine"] == "gemini" and p["by"] == "learn" and "그동안 결과가 더 좋았던" in p["why"])
    j = done(d["parts"][0]["id"])
    check("그 일은 Gemini 가 끝낸다", j["status"] == "done" and j["engine"] == "gemini")
    d = cap("로그인 버그 고쳐줘")
    check("다른 종류의 일은 그대로 Claude", d["parts"][0]["pick"]["engine"] == "claude")
    done(d["parts"][0]["id"])
    check("배우기를 끄면", call("/engines", {"route": {"learn": False}})[1]["route"]["learn"] is False)
    d = cap("안내문 5호 초안 써줘")
    check("기록을 보지 않고 고른다", d["parts"][0]["pick"]["engine"] == "claude")
    done(d["parts"][0]["id"])
    call("/engines", {"route": {"learn": True}})
    call("/jobs/%d/rate" % ids[0], {"rate": 0})
    call("/jobs/%d/rate" % ids[1], {"rate": 1})
    r = eng("claude")["record"]
    check("지우거나 좋아요로 바꿀 수 있다", r["down"] == 0 and r["up"] == 1 and "rate" not in job(ids[0]))
    d = cap("안내문 6호 초안 써줘")
    check("다시 Claude 가 맡는다", d["parts"][0]["pick"]["engine"] == "claude")
    done(d["parts"][0]["id"])
    d = cap("실패 시험 초안 써줘")
    j = done(d["parts"][0]["id"])
    check("끝까지 못 간 일은 실패로 남는다", j["status"] == "failed" and eng(j["engine"])["record"]["failed"] == 1)
    check("끝나지 않은 일에는 남길 수 없다", call("/jobs/%d/rate" % j["id"], {"rate": 1})[0] == 409)
    check("틀린 값은 거절", call("/jobs/%d/rate" % ids[0], {"rate": 5})[0] == 400 and call("/jobs/%d/rate" % ids[0], {"rate": True})[0] == 400
          and call("/engines", {"route": {"learn": "yes"}})[0] == 400)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
