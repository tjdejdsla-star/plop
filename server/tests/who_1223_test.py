#!/usr/bin/env python3
"""사람이 이름으로 정한 AI (2026-12-23): "분석은 Gemini로 하고 만들기는 Claude로"처럼 걸음마다 정하면 걸음마다, 일마다 정하면 일마다 그 AI 가 맡는다.
나누는 AI 가 읽고 적은 것(who)은 받은 글에 그 이름이 정말 나올 때만 믿고, 화면에서 고른 AI 가 늘 이긴다.  진짜 AI 는 부르지 않는다."""
import json, os, sys, tempfile, threading
from _tools import Check, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plopwho-"))
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0")
json.dump({"owner": {"name": "시험", "about": ""}, "engines": {"claude": {"type": "claude_code"}, "gemini": {"type": "agy"}, "codex": {"type": "codex"}},
           "route": {"missions": "big", "council": "big", "save": "save"}, "brief": {"on": False}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, os.path.dirname(HERE))
import dispatch, engines, route, store, worker  # noqa: E402

check = Check(stop=False)
st = store.Store(tmp + "/data/plop.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:1")


class Run:
    def __init__(self, text):
        self.text = text

    def kill(self):
        pass

    def events(self):
        yield {"t": "result", "ok": True, "text": self.text, "usage": {}, "fail": None}


class Eng:
    """시험용 AI. 나누기에는 적어 둔 일들을, 계획 함께 보기에는 look 이 고친 계획을 준다."""
    auth, conf = "subscription", {}

    def __init__(self, name, label, type_, models):
        self.name, self.label, self.type, self.ids = name, label, type_, models
        self.items, self.look = [], lambda it: it

    def available(self):
        return True

    def models(self):
        return self.ids

    def start(self, req):
        if "<<<PLAN" in req.prompt:
            it = json.loads(req.prompt.split("<<<PLAN")[-1].split("PLAN>>>")[0])
            return Run(json.dumps({"item": self.look(it), "changes": "다듬었어요."}, ensure_ascii=False))
        return Run(json.dumps({"items": self.items}, ensure_ascii=False))


claude = Eng("claude", "Claude", "claude_code", ["opus", "sonnet", "haiku", "fable"])
gemini = Eng("gemini", "Gemini", "agy", ["gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-carbon-medium"])
codex = Eng("codex", "Codex", "codex", ["gpt-6.3-astra", "gpt-6.2-sol"])
ALL = {e.name: e for e in (claude, gemini, codex)}
engines.get = ALL.get
w._candidates = lambda role, size=None, want=None, cat=None: (sorted([(claude, "sonnet" if role == "plan" else ""), (gemini, ""), (codex, "")], key=lambda c: c[0].name != str(want or "").split(":")[0]), [], [(e, "") for e in ALL.values()])
threading.Thread(target=w._plan_loop, daemon=True).start()


def item(title, **kw):
    return dict({"raw": title, "title": title, "cat": "작업실", "topic": "", "line_title": title, "body": title + " 를 한다", "plan": ["보기", "하기"],
                 "size": "light", "need": "files", "level": "normal", "uses": [], "checks": [], "missions": [], "who": ""}, **kw)


def step(title, who="", **kw):
    return dict({"title": title, "body": title + " 를 한다", "need": "media", "level": "normal", "uses": [], "who": who}, **kw)


def send(text, *items, want=None):
    """글 하나를 보낸다(want 는 화면에서 고른 AI). → 그 글에서 나온 일들(적은 차례)"""
    claude.items = [dict(i) for i in items]
    eid = st.add_entry(text, "web")
    for i in items:
        st.add_job(eid, i["raw"], i["title"], "작업실", [], status="planning", want=want or w.named(text))
    w.plan_q.put(eid)
    if not wait_for(lambda: w.plan_q.empty() and not w.councils and not st.q("SELECT id FROM jobs WHERE entry_id=? AND status='planning'", (eid,)), 15):
        print("  줄에 서지 않았어요:", text)
    return [st.job(r["id"]) for r in st.q("SELECT id FROM jobs WHERE entry_id=? AND parent IS NULL ORDER BY pos", (eid,))]


def kids(j):
    return [(k["kind"], k["want"], (k["pick"] or {}).get("engine")) for k in st.children(j["id"])]


print("1. 글에서 짚은 AI")
engs = list(ALL.values())
for text, want in (("제미나이로 조사해줘", "gemini"), ("클로드한테 맡겨줘", "claude"), ("오푸스로 해 줘", "claude:opus"), ("클로드 오푸스로 해 줘", "claude:opus"), ("챗지피티로 해 줘", "codex"),
                   ("클로드로 하고 제미나이로도 해 줘", None), ("제미나이가 뭐야", None), ("클로드 요금 알아봐줘", None), ("제미나이로 찾고 클로드로 만들어 줘", None)):
    check("낱말: " + text, route.named(text, engs) == want, route.named(text, engs))
for name, text, want in (("Claude", "Gemini로 보고 Claude에로 만들어 줘", "claude"), ("Gemini", "그냥 만들어 줘", None), ("", "클로드로 해 줘", None), ("Claude Opus", "오푸스로 만들어 줘", "claude:opus"),
                         ("Claude Fable", "클로드로 만들어 줘", "claude"), ("claude:opus", "오푸스로 만들어 줘", "claude:opus"), ("없는 AI", "없는 AI 로 해 줘", None), (None, "클로드로 해 줘", None), (["Claude"], "클로드로 해 줘", "claude")):
    check("나누는 AI 가 적은 이름은 글에 있을 때만: %s ← %s" % (name, text), route.who(name, text, engs) == want, route.who(name, text, engs))

print("2. 걸음마다 다른 AI")
TWO = "이 영상 Gemini로 분석하고 Claude에로 비슷하게 홍보 영상 만들어 줘"
(j,) = send(TWO, item("홍보 영상", missions=[step("영상 분석", "Gemini"), step("영상 만들기", "Claude", uses=["hear"])]))
check("작은 일이어도 걸음대로 나뉘고, 걸음마다 정한 AI 가 맡는다", j["kind"] == "project" and not j["want"] and kids(j)[:2] == [("mission", "gemini", "gemini"), ("mission", "claude", "claude")], kids(j))
make = st.children(j["id"])[1]
order, _, pick = w._choose_job(make)
check("소리를 듣지 못하는 AI 여도 사람이 정했으면 맡는다", order[0][0].name == "claude" and pick["by"] == "user", pick)
order, _, _ = w._choose_job(dict(make, want=None))
check("사람이 정하지 않았으면 들을 수 있는 AI 가 맡는다", [e.name for e, _ in order] == ["gemini"], [e.name for e, _ in order])
order, _, _ = w._choose("talk", dict(route.request("", role="talk", uses=["hear"])), want="claude")
check("대화에서는 들을 수 있는 AI 에게 간다", order[0][0].name == "gemini", [e.name for e, _ in order])
(j,) = send(TWO, item("홍보 영상", missions=[step("영상 분석", "Gemini"), step("영상 만들기", "Claude")]), want="codex")
check("화면에서 고른 AI 가 이긴다", j["want"] == "codex" and not st.children(j["id"]), (j["want"], kids(j)))
(j,) = send("홍보 영상 만들어 줘", item("홍보 영상", missions=[step("영상 분석", "Gemini"), step("영상 만들기", "Claude")]))
check("사람이 정하지 않은 이름을 나누는 AI 가 적어도 믿지 않는다", j["kind"] != "project" and not j["want"], (j["kind"], j["want"]))

print("3. 일마다 다른 AI")
a, b = send("보고서는 클로드로 써 주고 요금표도 만들어 줘", item("보고서", who="Claude"), item("요금표"))
check("한 일만 정했으면 다른 일에는 씌우지 않는다", (a["want"], b["want"]) == ("claude", None), (a["want"], b["want"]))
a, b = send("보고서는 클로드로 써 주고 요금표는 코덱스로 만들어 줘", item("보고서", who="Claude"), item("요금표", who="Codex"))
check("일마다 정했으면 일마다", (a["want"], b["want"]) == ("claude", "codex"), (a["want"], b["want"]))
(j,) = send("제미나이로 조사해 줘", item("조사"))
check("나누는 AI 가 빠뜨리면 낱말로 짚은 것을 따른다", j["want"] == "gemini", j["want"])
(j,) = send("제미나이 요금 알아봐 줘", item("요금 조사", need="research"))
check("이야깃거리로만 나온 AI 는 고르지 않는다", not j["want"], j["want"])
(j,) = send("큰 앱을 오푸스로 만들어 줘", item("큰 앱", size="heavy", need="code", who="Claude Opus", missions=[step("설계"), step("만들기")]))
check("모델까지 정했으면 그 모델이 통째로 맡는다", j["want"] == "claude:opus" and j["pick"]["model"] == "opus" and not st.children(j["id"]), (j["want"], j["pick"], kids(j)))

print("4. 계획을 함께 볼 때")
big = item("큰 홍보 영상", size="heavy", missions=[step("영상 분석", "Gemini"), step("영상 만들기", "Claude")])
for e in (gemini, codex):
    e.look = lambda it: dict(it, title="고친 제목", missions=[{"title": "통째로 만들기", "body": "한다"}, {"title": "다듬기", "body": "한다"}])
(j,) = send(TWO, big)
check("함께 본 AI 가 이름을 빠뜨리면 걸음은 처음 나눈 대로", j["title"] == "고친 제목" and [k[:2] for k in kids(j)] == [("mission", "gemini"), ("mission", "claude"), ("review", None)], kids(j))
for e in (gemini, codex):
    e.look = lambda it: dict(it, missions=[dict(it["missions"][0], title="먼저 보기"), dict(it["missions"][1]), dict(it["missions"][1], title="마무리")])
(j,) = send(TWO, big)
check("이름을 지키며 고친 걸음은 받아들인다", [(k["title"], k["want"]) for k in st.children(j["id"])][:3] == [("먼저 보기", "gemini"), ("영상 만들기", "claude"), ("마무리", "claude")], kids(j))

print("5. 앞 일의 AI 바꾸기")
(old,) = send("표 정리해 줘", item("표 정리"))
(new,) = send("표 정리는 클로드로 해 줘", item("표 정리", who="Claude", amends=old["id"], same=True))
check("기다리는 앞 일의 AI 가 바뀌고 뒤 일은 거둔다", wait_for(lambda: st.job(new["id"])["status"] == "canceled", 10) and st.job(old["id"])["want"] == "claude" and st.job(old["id"])["status"] == "queued", (st.job(new["id"])["status"], st.job(old["id"])["want"]))
(new,) = send("표에 합계도 넣고 코덱스로 해 줘", item("합계 넣기", who="Codex", amends=old["id"]))
check("바뀐 점을 붙이면서 AI 도 바꾼다", wait_for(lambda: st.job(new["id"])["status"] == "canceled", 10) and st.job(old["id"])["want"] == "codex" and "합계 넣기 를 한다" in st.job(old["id"])["body"], (st.job(old["id"])["want"], st.job(old["id"])["body"]))
(new,) = send("표에 평균도 넣어 줘", item("평균 넣기", amends=old["id"]))
check("AI 를 말하지 않으면 정해 둔 AI 그대로", wait_for(lambda: st.job(new["id"])["status"] == "canceled", 10) and st.job(old["id"])["want"] == "codex", st.job(old["id"])["want"])

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
