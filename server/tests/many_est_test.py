#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시험: 여러 AI 에게 같이 묻기(askmany.py)와 시작 전 어림(estimate.py).  python3 tests/many_est_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubmany-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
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


CFG = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {
        "claude": {"type": "claude_code", "bin": shim("claude", "fake_claude.py")},
        "gemini": {"type": "agy", "bin": shim("agy", "fake_agy.py")},
        "codex": {"off": True},   # tests-1210 이 Mac 에 깔린 진짜 Codex 를 같이 묻기에 넣지 않게
    },
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet", "gemini"], "work": ["claude", "gemini"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
    "ram_gate": False,
}
json.dump(CFG, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), PYTHONDONTWRITEBYTECODE="1", FAKE_PLAN_DELAY="0.2")
env.pop("HUB_PARALLEL", None)
env["HUB_CARDS"] = HERE + "/cards-test.json"

os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_CARDS=HERE + "/cards-test.json")
sys.path.insert(0, HUB)
import config    # noqa: E402
import engines   # noqa: E402
import askmany   # noqa: E402
import estimate  # noqa: E402
import store as store_mod  # noqa: E402

ENGS = [e for e in (engines.get(n) for n in engines.confs()) if e]

# ---------------------------------------------------------------- 1. 글에서 알아듣기
print("1. 같이 물어 달라는 말 알아듣기")
A = lambda t: askmany.asked(t, ENGS)
a = A("수채화 종이는 뭐가 좋아? 둘 다한테 물어봐")
check("둘 다한테 물어봐", a and a["who"] is None and not a["all"] and a["q"] == "수채화 종이는 뭐가 좋아?")
a = A("둘 다한테 물어봐. 프랑스 혁명의 원인을 알려 줘")
check("물어 달라는 문장은 물음에서 뺀다", a and a["q"] == "프랑스 혁명의 원인을 알려 줘")
a = A("클로드랑 제미나이한테 물어봐줘. 유화 물감 건조 시간은?")
check("AI 둘을 짚어 말하면 그 둘에게", a and a["who"] == ["claude", "gemini"] and a["q"] == "유화 물감 건조 시간은?")
a = A("제미나이와 클로드 둘 다한테 인상주의가 뭔지 물어봐")
check("짚은 차례대로, 한 문장이면 글을 그대로 둔다", a and a["who"] == ["gemini", "claude"] and "인상주의" in a["q"])
a = A("이 문장 어때? AI 들한테 다 물어봐")
check("AI 들한테 다 물어봐 → 모두에게", a and a["all"] and a["q"] == "이 문장 어때?")
check("여러 AI 에게 물어봐 → 모두에게", (A("여러 AI 에게 물어봐줘. 오늘 뭐 그릴까?") or {}).get("all") is True)
check("클로드랑 제미나이 답 비교해 줘", (A("서울의 인구는? 클로드랑 제미나이 답을 비교해 줘") or {}).get("who") == ["claude", "gemini"])
a = A("둘 다한테 물어봐")
check("물음 없이 그 말만 오면 물음은 빈 것 (앞의 물음을 쓴다)", a and a["q"] == "")
check("둘 다 물어봐 (받는 말 없이)", A("이 색 조합 괜찮아? 둘 다 물어봐") is not None)
for t in ["이 두 문장 둘 다 맞아?", "서울이랑 부산 날씨 둘 다 알려줘", "아이 둘 다한테 줄 선물 추천해 줘", "회원들 모두에게 물어볼 질문 만들어 줘",
          "아래 세 질문에 각각 답해 줘", "클로드로 초안 쓰고 제미나이한테 검토 맡겨", "제미나이한테 물어봐", "여러 AI 가 나눠서 해 줘",
          "설문에서 의견을 모아 정리해 줘", "둘 다 좋아 보이는데 뭐가 나아?"]:
    check("아닌 말: " + t, A(t) is None)
check("이름 잇기", askmany._list(["Claude", "Gemini"]) == "Claude와 Gemini" and askmany._list(["Claude", "Gemini", "Gemma"]) == "Claude, Gemini와 Gemma")

# ---------------------------------------------------------------- 2. 어림 (서버 없이)
print("2. 걸릴 시간과 한도 어림")
check("시간을 쉬운 말로", estimate.dur(20) == "1분 안쪽" and estimate.dur(200) == "3분" and estimate.dur(1300) == "20분" and estimate.dur(5000) == "1시간 20분")
check("범위를 쉬운 말로", estimate.span(120, 480) == "2~8분" and estimate.span(20, 30) == "1분 안쪽" and estimate.span(20, 200) == "3분 안쪽"
      and estimate.span(190, 200) == "약 3분" and estimate.span(1500, 5000) == "25분~1시간 20분")
check("한도를 쉬운 말로", estimate.pct_text(0.2, 0.7) == "1% 안쪽" and estimate.pct_text(2.2, 4.4) == "2~4%" and estimate.pct_text(0.4, 2.1) == "약 2%")

S = store_mod.Store(tmp + "/unit/hub.db")
estimate.ensure(S)
now = time.time()


def past(engine, need, size, sec, cost, kind=None, ago=3600):
    eid = S.add_entry("x", "hub")
    jid = S.add_job(eid, "x", "지난 일", "작업실", [], status="done", size=size, need=need, kind=kind)
    S.update_job(jid, quiet=True, engine=engine, finished=now - ago)
    S.x("INSERT INTO runs(job_id,kind,started,finished,cost,duration_ms,ok,engine) VALUES(?,?,?,?,?,?,1,?)",
        (jid, "work", now - ago - sec, now - ago, cost, int(sec * 1000), engine))
    return jid


def queued(need=None, size=None, engine="claude", **kw):
    jid = S.add_job(S.add_entry("x", "hub"), "x", "새 일", "작업실", [], status="queued", size=size, need=need, **kw)
    S.update_job(jid, quiet=True, pick={"engine": engine, "label": engine})
    return S.job(jid)


j = queued("write", "light")
e = estimate.for_job(S, j)
check("기록이 없으면 보통 값으로, 그렇다고 적는다", e["time"]["min"] == 30 and e["time"]["max"] == 150 and "보통 값" in e["basis"] and e["sure"] == "low")
check("기록이 없으면 한도는 지어내지 않는다", e["limit"] is None and "쌓이면" in e["limit_note"])
for sec, cost in ((100, 0.2), (200, 0.3), (300, 0.4), (400, 0.5)):
    past("claude", "write", "light", sec, cost)
for sec in (1000, 1200, 1400):
    past("claude", "code", "heavy", sec, 2.0)
for sec in (50, 60, 70):
    past("gemini", "research", "light", sec, 0)
estimate.forget()
e = estimate.for_job(S, j)
check("같은 AI 의 비슷한 일로 어림한다 (25%~80%)", e["time"]["min"] == 175 and e["time"]["max"] == 340 and "비슷한 일 4개" in e["basis"])
e2 = estimate.for_job(S, queued("think", "light"))
check("비슷한 종류가 없으면 같은 AI 의 같은 크기로", "같은 크기의 일 4개" in e2["basis"])
e3 = estimate.for_job(S, queued("research", "light", engine="gemini"))
check("한도를 알려 주지 않는 AI 는 시간만", e3["limit"] is None and "시간만" in e3["limit_note"] and e3["time"]["max"] <= 70)
e4 = estimate.for_job(S, queued("code", "heavy"))
check("큰 일은 큰 일의 기록으로", e4["big"] and e4["time"]["min"] >= 1000 and "20분" in e4["text"])
jw = past("claude", "write", "light", 4000, 0.3)   # 확인 카드의 답을 한 시간 기다린 일
S.x("INSERT INTO asks(job_id,kind,title,what,frm,status,blocking,created,decided) VALUES(?,?,?,?,?,?,1,?,?)", (jw, "tool", "t", "w", "f", "allowed", now - 7000, now - 3300))
estimate.forget()
rows = [r for r in estimate.history(S) if r["size"] == "light" and r["engine"] == "claude"]
check("확인 카드를 기다린 시간은 뺀다", sorted(int(r["sec"]) for r in rows)[-1] == 400 and any(int(r["sec"]) == 300 for r in rows))

print("   한도 재기")
check("안내가 없으면 모른다", estimate.calib(S, "five") is None)
reset = now + 7200


def note(at, pct, kind="five"):
    S.x("INSERT INTO limit_log(at,kind,pct,reset) VALUES(?,?,?,?)", (at, kind, pct, reset))


def spend(at, cost, sec=60):
    S.x("INSERT INTO runs(job_id,kind,started,finished,cost,duration_ms,ok,engine) VALUES(NULL,'work',?,?,?,?,1,'claude')", (at - sec, at, cost, sec * 1000))


t0 = now - 6000
note(t0, 10); spend(t0 + 200, 1.0); note(t0 + 300, 12)          # 1.0 쓰는 동안 2%p (+1 여유 → 3)
spend(t0 + 500, 2.0); note(t0 + 600, 22)                         # 다른 세션이 함께 쓴 사이: 2.0 에 10%p
spend(t0 + 800, 1.0); note(t0 + 900, 23)                         # 1.0 에 1%p (+1 → 2)
estimate.forget()
c = estimate.calib(S, "five")
check("두 안내 사이에 오른 비율과 플롭이 쓴 양으로 잰다 (다른 세션이 낀 사이는 버려진다)", c and c["src"] == "measured" and c["n"] >= 3 and abs(c["k"] - 2.0) < 0.01)
S.set("limit_five", {"pct": 23, "seen": now, "reset": reset})
e = estimate.for_job(S, j)
check("한도 어림이 붙는다", e["limit"] and e["limit"]["five"]["max"] > 0 and "5시간 한도의" in e["limit"]["text"] and "5시간 한도" in e["text"])
check("남은 한도 안이면 경고 없음", not e.get("over"))
S.set("limit_five", {"pct": 99.5, "seen": now, "reset": reset})
e = estimate.for_job(S, j)
check("남은 한도를 넘길 것 같으면 알린다", e.get("over") and "스스로 이어서" in e["warn"])
cfg = json.load(open(tmp + "/data/config.json"))
cfg["estimate"] = {"five_per_usd": 5}
json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
config.reload(); estimate.forget()
check("직접 정한 값이 앞선다", estimate.calib(S, "five") == {"k": 5.0, "n": 0, "src": "user"})

print("   미션으로 나눈 일")
pid = S.add_job(S.add_entry("x", "hub"), "x", "큰 일", "작업실", [], status="planning", kind="project")
m1 = S.add_job(1, "x", "조사", "작업실", [], need="research", size="light", kind="mission", parent=pid)
m2 = S.add_job(1, "x", "글", "작업실", [], need="write", size="light", kind="mission", parent=pid)
m3 = S.add_job(1, "x", "모으기", "작업실", [], need="write", size="light", kind="mission", parent=pid, after=[m1, m2])
S.add_job(1, "x", "검토", "작업실", [], kind="review", parent=pid, after=[m3])
S.update_job(m1, quiet=True, pick={"engine": "gemini", "label": "Gemini"})
for m in (m2, m3):
    S.update_job(m, quiet=True, pick={"engine": "claude", "label": "Claude"})
e = estimate.for_job(S, S.job(pid))
check("나란히 하는 미션은 긴 쪽만, 이어지는 미션은 더한다", e["big"] and "미션 3개" in e["basis"] and e["time"]["min"] == 200 + 200 + 60)   # 조사(55)와 글(200)은 나란히, 모으기(200), 검토(60)
check("검토에서 고칠 것이 나올 몫을 위쪽에 얹는다", e["time"]["max"] == 320 + 320 + 240 + 300)


class FakeWorker:
    def __init__(self, store):
        self.store, self.gone = store, []

    def cancel(self, jid):
        self.gone.append(jid)
        self.store.update_job(jid, status="canceled", quiet=True)
        return True


print("   시작 전에 묻기")
W = FakeWorker(S)
S.set("limit_five", {"pct": 99.5, "seen": now, "reset": reset})
jq = queued("write", "light")
check("어림을 일에 적어 둔다", estimate.attach(W, jq["id"]) and estimate.public(S.job(jq["id"]))["text"])
check("기본은 묻지 않는다", estimate.settings()["ask"] == "never" and estimate.hold(W, S.job(jq["id"])) is False)
cfg["estimate"] = {"five_per_usd": 5, "ask": "over"}
json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
config.reload()
check("over: 남은 한도를 넘길 것 같으면 카드를 올리고 기다린다", estimate.hold(W, S.job(jq["id"])) is True)
ask = S.q("SELECT * FROM asks WHERE kind='estimate' AND job_id=?", (jq["id"],))
check("카드에 시간과 한도, 허용하면·거절하면이 적힌다", len(ask) == 1 and "걸릴 시간" in ask[0]["what"] and "지금 시작" in ask[0]["more"])
check("답이 없으면 계속 기다리고 카드는 하나만", estimate.hold(W, S.job(jq["id"])) is True and len(S.q("SELECT id FROM asks WHERE kind='estimate' AND job_id=?", (jq["id"],))) == 1)
S.decide(ask[0]["id"], True)
check("허용하면 시작한다", estimate.hold(W, S.job(jq["id"])) is False)
jq2 = queued("write", "light")
estimate.attach(W, jq2["id"]); estimate.hold(W, S.job(jq2["id"]))
S.decide(S.q("SELECT id FROM asks WHERE kind='estimate' AND job_id=?", (jq2["id"],))[0]["id"], False)
check("거절하면 그 일을 그만둔다", estimate.hold(W, S.job(jq2["id"])) is True and W.gone == [jq2["id"]])
S.set("limit_five", {"pct": 10, "seen": now, "reset": reset})
jq3 = queued("write", "light")
estimate.attach(W, jq3["id"])
check("over: 남은 한도 안이면 묻지 않는다", estimate.hold(W, S.job(jq3["id"])) is False)
cfg["estimate"] = {"ask": "big"}
json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
config.reload(); estimate.forget()
jq4, jq5 = queued("code", "heavy"), queued("write", "light")
estimate.attach(W, jq4["id"]); estimate.attach(W, jq5["id"])
check("big: 큰 일만 묻는다", estimate.hold(W, S.job(jq4["id"])) is True and estimate.hold(W, S.job(jq5["id"])) is False)
sm = estimate.summary(S)
check("어림의 바탕을 보여 준다", sm["jobs"] >= 10 and "five" in sm["limit"] and sm["settings"]["ask"] == "big")
cfg.pop("estimate")
json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)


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


def talk(tid):
    return next((t for t in call("/state")[1]["talk"] if t["id"] == tid), None)


def answered(ids, sec=25):
    return wait_for(lambda: (lambda ts: ts if all(t and t["done"] for t in ts) else None)([talk(i) for i in ids]), sec)


def cap(text, **kw):
    c, d = call("/capture", dict({"text": text}, **kw))
    assert c == 200, d
    return d


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("3. 여러 AI 에게 같이 묻기")
    d = cap("수채화 종이는 뭐가 좋아? 둘 다한테 물어봐")
    t = d["talk"]
    check("일 목록에는 올리지 않고, 답 자리가 둘 생긴다", d["parts"] == [] and len(t["reply_ids"]) == 2 and t["reply_id"] == t["reply_ids"][0])
    check("누구에게 물었는지 알려 준다", t["many"]["engines"] == ["claude", "gemini"] and t["many"]["labels"] == ["Claude", "Gemini"])
    check("걸릴 시간 어림이 함께 온다", t["estimate"]["time"]["text"])
    ts = answered(t["reply_ids"])
    check("두 AI 가 저마다 답한다", ts and ts[0]["engine"] == "claude" and ts[1]["engine"] == "gemini"
          and ts[0]["text"].startswith("바로 답합니다") and ts[1]["text"].startswith(("제미나이가 답합니다", "제미나이가 답해요")))   # tests-1210 말씨 맞춤(해요체)이 답 끝을 바꾼다
    check("물어 달라는 말을 뺀 물음만 건넨다", "[받은 말]\n수채화 종이는" in ts[0]["text"])
    check("답마다 같은 묶음 표시가 붙는다", [x["many"]["n"] for x in ts] == [1, 2] and all(x["many"]["of"] == 2 and x["many"]["id"] == t["id"] for x in ts))
    check("왜 이렇게 답하는지 한 줄", "Claude와 Gemini가 따로 답해요" in ts[0]["why"] and "한도를 더 써요" in ts[0]["why"] and "Gemini가 따로" in ts[1]["why"])
    me = talk(t["id"])
    check("내가 보낸 말은 그대로 보인다", me["role"] == "me" and "둘 다한테 물어봐" in me["text"])

    print("   더 나은 답 고르기")
    c, p = call("/talk/%d/pick" % t["reply_ids"][1], {})
    check("고를 수 있다", c == 200 and p["engine"] == "gemini" and p["label"] == "Gemini")
    ts = [talk(i) for i in t["reply_ids"]]
    check("고른 답에 표시가 남는다", ts[1]["many"].get("picked") is True and not ts[0]["many"].get("picked"))
    eng = {e["name"]: e for e in call("/engines")[1]["engines"]}
    check("고른 AI 의 기록에 좋아요로 남는다", (eng["gemini"].get("record") or {}).get("up") == 1 and not (eng["claude"].get("record") or {}).get("up"))
    call("/talk/%d/pick" % t["reply_ids"][0], {})
    eng = {e["name"]: e for e in call("/engines")[1]["engines"]}
    check("다시 고르면 좋아요가 옮겨 간다", (eng["claude"].get("record") or {}).get("up") == 1 and not (eng["gemini"].get("record") or {}).get("up"))
    call("/talk/%d/pick" % t["reply_ids"][1], {})
    check("나란히 온 답이 아니면 고를 수 없다", call("/talk/%d/pick" % t["id"], {})[0] == 404)
    d2 = cap("그럼 가격은 어때?", mode="ask")
    r2 = answered([d2["talk"]["reply_id"]])
    check("그 뒤 대화는 고른 AI 와 이어진다", r2 and r2[0]["engine"] == "gemini" and "(이어서)" in r2[0]["text"] and "many" not in r2[0])

    print("   물음 없이, 그리고 화면에서 고르기")
    d = cap("둘 다한테 물어봐")
    ts = answered(d["talk"]["reply_ids"])
    check("그 말만 보내면 바로 앞의 물음을 같이 묻는다", ts and len(ts) == 2 and d["talk"]["many"]["q"] == "그럼 가격은 어때?")
    d = cap("유화 물감은 얼마나 말려야 해?", many=True)
    ts = answered(d["talk"]["reply_ids"])
    check("화면에서 many 를 넣어 보내도 된다", ts and len(ts) == 2 and {x["engine"] for x in ts} == {"claude", "gemini"})
    d = cap("유화 물감은 얼마나 말려야 해?", many=["gemini", "claude"])
    check("AI 를 골라 보내면 그 차례대로", d["talk"]["many"]["engines"] == ["gemini", "claude"] and answered(d["talk"]["reply_ids"]))
    d = cap("둘 다한테 물어봐. 수채화 물감 최저가 검색해 줘")
    ts = answered(d["talk"]["reply_ids"])
    check("인터넷 찾기 물음도 둘이 따로 답한다", ts and len(ts) == 2 and all(not x.get("failed") for x in ts))
    d = cap("이 두 문장 둘 다 맞아?")
    check("그런 말이 아니면 예전처럼 한 AI 가 답한다", "reply_ids" not in d["talk"] and answered([d["talk"]["reply_id"]]))
    print("4. 시작 전 어림")
    d = cap("학급 소식지 초안 만들어줘")
    p = d["parts"][0]
    check("받자마자 첫 어림이 온다", p["estimate"]["time"]["text"] and p["estimate"]["sure"] == "low")
    j = wait_for(lambda: (lambda x: x if x["status"] in ("done", "failed") else None)(job(p["id"])), 40)
    check("일은 그대로 끝난다", j and j["status"] in ("done", "failed"))
    check("끝난 일에도 어림이 남아 견줄 수 있다", j["estimate"]["time"]["max"] > 0 and j["runs"])
    c, s = call("/estimate")
    check("GET /estimate", c == 200 and s["settings"]["ask"] == "never" and "five" in s["limit"] and s["checked"]["jobs"] >= 1)
    check("한도 안내가 적히기 시작한다", s["limit"]["five"]["notes"] >= 1 or s["limit"]["week"]["notes"] >= 1 or j["status"] == "failed")
    d = cap("큰일 미션나눔 학급 보고서 만들기")
    pid = d["parts"][0]["id"]
    j = wait_for(lambda: (lambda x: x if x["status"] != "planning" else None)(job(pid)), 30)
    check("미션으로 나눈 일은 미션을 모아 어림한다", j.get("kind") == "project" and j["estimate"]["big"] and "미션 3개" in j["estimate"]["basis"])
    st = next(x for x in call("/state")[1]["jobs"] if x["id"] == pid)
    check("화면의 일 목록에도 어림이 실린다", st["estimate"]["text"] == j["estimate"]["text"])
    call("/jobs/%d/cancel" % pid, {})
    print("5. 한도에 닿은 AI 가 있을 때")
    d = cap("둘 다한테 물어봐. 한도 이야기 해 줘")
    ts = answered(d["talk"]["reply_ids"])
    check("한 AI 가 한도에 닿아도 다른 AI 의 답은 온다", ts and ts[0].get("failed") and "한도" in ts[0]["text"] and not ts[1].get("failed"))
    d = cap("수채화 붓은 뭐가 좋아? 둘 다한테 물어봐")
    ts = answered(d["talk"]["reply_ids"])
    check("쉬는 AI 는 빼고, 남은 AI 혼자 답하며 까닭을 적는다", ts and len(ts) == 1 and ts[0]["engine"] == "gemini" and "many" not in ts[0]
          and "Claude는 한도에 닿아 쉬는 중" in ts[0]["why"] and "혼자 답해요" in ts[0]["why"])
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
print("모두 통과 (%d개)" % ok_n)
