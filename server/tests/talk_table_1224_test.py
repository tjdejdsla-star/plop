#!/usr/bin/env python3
"""대화 차례표(cards.json 의 talk): 어떤 AI 들을 이었든, 그 가운데 누가 한도로 쉬든 알맞은 AI 가 먼저 답하고 빈틈이 없어야 한다.
연결된 조합 15가지와 쉬는 경우를 모두 펼쳐 tests/cases/talk.json 과 견준다(다른 판의 plop 도 같은 자료로 시험한다).  진짜 AI 는 부르지 않는다."""
import itertools, json, os, sys, tempfile, time
from _tools import Check

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="talktable-"))
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_CARDS=os.path.join(os.path.dirname(HERE), "cards.json"))
json.dump({"owner": {"name": "시험", "about": ""}, "brief": {"on": False}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, os.path.dirname(HERE))
import config, detect, dropin, engines, route, store, talkctx, talkretry, worker  # noqa: E402

check = Check(stop=False)
st = store.Store(tmp + "/data/plop.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._ready_plan = lambda: None
w._link_plan = lambda *a, **k: None
asked = []


class Run:
    def __init__(self, name, fail, during):
        self.name, self.fail, self.during = name, fail, during

    def kill(self):
        pass

    def events(self):
        self.during()
        if not self.fail:
            yield {"t": "session", "id": "판-" + self.name}
            yield {"t": "delta", "text": "답"}
        yield {"t": "result", "ok": not self.fail, "text": "" if self.fail else "답", "usage": {"ctx": 5000}, "fail": self.fail}


class Eng:
    conf, nudge, keeps_warm, system_sticks = {}, False, False, True
    during = staticmethod(lambda: None)   # 답하는 동안 일어나는 일

    def __init__(self, name, type_, models, auth="subscription"):
        self.name, self.label, self.type, self.ids, self.auth, self.on, self.fail = name, name, type_, models, auth, True, None

    def available(self):
        return self.on

    def models(self):
        return self.ids

    def routing_models(self):
        return self.ids

    def start(self, req):
        asked.append((self.name, req))
        return Run(self.name, self.fail, self.during)


ALL = {e.name: e for e in (
    Eng("claude", "claude_code", ["fable", "opus", "sonnet", "haiku"]),
    Eng("gemini", "agy", ["gemini-4-neon-high", "gemini-4-carbon-high", "gemini-4-hydrogen-low", "gemini-4-hydrogen-high"]),
    Eng("codex", "codex", ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6-luna"]),
    Eng("local", "openai", ["gemma-4-26b"], "local"))}
engines.get = ALL.get
SAY = {"plain": "커피 원두 어떻게 보관해", "look": "오늘 서울 날씨 어때", "see": "이 사진 뭐로 보여?\n\n[첨부]\n- 사진: /tmp/a.png", "hear": "이 영상 무슨 내용이야 https://youtu.be/abcdefghijk",
       "long": "이 보고서 읽고 요약해 줘"}


SEEKER = {"look": ["gemini"]}   # 찾는 말만 다른 AI 에게 맡긴 사용자


def connect(names, rest=(), **conf):
    """이 AI 들만 이은 새 plop 으로 만든다(역할은 처음 설정이 짜는 그대로). rest 는 한도로 쉬는 AI."""
    for e in ALL.values():
        e.on, e.fail = e.name in names, None
    config.save(dict({"roles": detect.roles_for(set(names)), "route": {}, "talk_order": None}, **conf))
    w.cool = {n: time.time() + 9999 for n in rest}
    w.usage_at = None
    st.set("talk_session", None)
    del asked[:]


def need(q):
    return dropin.need(q, route.request(q, role="talk"))


def order(q, **kw):
    return [e.name for e, _ in w._choose_talk(need(q), **kw)[0]]


def say(q, want=None):
    """한마디 묻는다. → (답한 AI, 그 AI 가 받은 것)"""
    del asked[:]
    me = st.add_talk("me", q)
    reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
    w._talk(reply, q, "hub", True, want=want)
    r = st.q("SELECT failed, engine FROM talk WHERE id=?", (reply,))[0]
    return (None if r["failed"] else r["engine"]), asked[-1][1] if asked else None


print("1. 연결된 조합 15가지와 쉬는 경우 모두")
cases = json.load(open(HERE + "/cases/talk.json", encoding="utf-8"))
seen, wrong, silent = 0, [], []
for case in cases["cases"]:
    have, rest = case["have"].split(), case.get("rest", "").split()
    connect(have, rest)
    for kind, q in SAY.items():
        seen += 1
        got = order(q)
        if got != case[kind].split():
            wrong.append((case["have"], case.get("rest"), kind, got))
        if set(rest) != set(have) and say(q)[0] is None and not (kind in ("look", "see", "hear") and set(have) - set(rest) == {"local"}):
            silent.append((case["have"], case.get("rest"), kind))
combos = {(c["have"], c.get("rest", "")) for c in cases["cases"]}
want = {(" ".join(h), " ".join(r)) for n in range(1, 5) for h in itertools.combinations(ALL, n) for k in range(n + 1) for r in itertools.combinations(h, k)}
check("적어 둔 경우가 모든 조합과 쉬는 경우를 빠짐없이 담는다", combos == want, sorted(want ^ combos)[:5])
check("%d가지 모두 표대로" % seen, not wrong, wrong[:6])
check("쓸 수 있는 AI 가 하나라도 있으면 꼭 답한다", not silent, silent[:6])

print("2. 모델")
connect(ALL)
check("대화는 AI 마다 빠른 모델로", [(e.name, m) for e, m in w._choose_talk(need(SAY["plain"]))[0]]
      == [("claude", "sonnet"), ("gemini", "gemini-4-hydrogen-low"), ("codex", "gpt-6.2-sol"), ("local", "gemma-4-26b")], w._choose_talk(need(SAY["plain"]))[0])
connect(ALL, roles={"talk": ["claude", "gemini:gemini-4-neon-high"], "plan": ["claude"], "work": ["claude"]})
check("역할에 모델을 적었으면 그 모델로", [(e.name, m) for e, m in w._choose_talk(need(SAY["plain"]))[0]] == [("claude", "sonnet"), ("gemini", "gemini-4-neon-high")],
      w._choose_talk(need(SAY["plain"]))[0])
check("뺀 AI 는 쉬는 AI 가 있어도 대신 답하지 않는다", "codex" not in order(SAY["plain"]))

print("3. 사용자가 정한 것이 먼저")
connect(ALL, talk_order={"plain": ["gemini"], "write": ["codex", "agy"]})
check("talk_order 에 적은 AI 가 앞서고 나머지는 표대로", order(SAY["plain"]) == ["gemini", "claude", "codex", "local"], order(SAY["plain"]))
check("갈래마다 따로 정한다", order("생일 축하 편지 써 줘") == ["codex", "gemini", "claude", "local"] and order(SAY["look"])[0] == "gemini", order("생일 축하 편지 써 줘"))
connect(ALL, talk_order=["gemini"])
check("잘못 적은 talk_order 는 없는 것과 같다", order(SAY["plain"])[0] == "claude")
connect(ALL, route={"mode": "order"}, roles={"talk": ["codex", "gemini", "claude"], "plan": ["claude"], "work": ["claude"]})
check("'정한 순서'로 두면 적은 차례 그대로", order(SAY["plain"]) == ["codex", "gemini", "claude"], order(SAY["plain"]))
connect(ALL)
check("화면에서 고른 AI 가 먼저", say(SAY["plain"], want="codex")[0] == "codex")
check("고른 AI 와 하던 대화는 그 AI 가 잇는다", say("그럼 냉동은?")[0] == "codex")
check("영상은 볼 수 있는 AI 가 받고", say(SAY["hear"])[0] == "gemini")
check("다시 고른 AI 에게 돌아온다", say("그건 왜 그래?")[0] == "codex")
rec = st.get("talk_session")
st.set("talk_session", dict(rec, at=time.time() - 3600))
check("오래 쉬었으면 표대로", say(SAY["plain"])[0] == "claude")

print("4. 한도가 거의 찼을 때")
connect(ALL)
w._pace = lambda: {"claude": {"state": "reserve", "pct": 98, "name": "이번 주"}, "gemini": {"state": "ok", "pct": 40}}
got, _, pick = w._choose_talk(need(SAY["plain"]))
check("거의 다 쓴 AI 는 다른 구독 AI 뒤에", [e.name for e, _ in got] == ["gemini", "codex", "claude", "local"] and pick["by"] == "save", ([e.name for e, _ in got], pick))
w._pace = lambda: {"claude": {"state": "reserve", "pct": 95, "name": "이번 주"}}
check("그 앞까지는 그대로", order(SAY["plain"])[0] == "claude")
connect(["claude", "local"])
w._pace = lambda: {"claude": {"state": "reserve", "pct": 99, "name": "이번 주"}}
check("넘길 구독 AI 가 없으면 끝까지 쓴다", order(SAY["plain"])[0] == "claude")
w._pace = lambda: {}

print("5. 답하다 한도에 닿을 때")
connect(ALL)
ALL["claude"].fail = "limit"
check("바로 다음 AI 가 답한다", say(SAY["plain"])[0] == "gemini", asked)
connect(ALL, talk_order=SEEKER)
ALL["gemini"].fail = "limit"
check("찾아보던 AI 가 닿으면 다음으로 찾을 수 있는 AI 가", say(SAY["look"])[0] == "claude")
connect(ALL)
ALL["gemini"].fail = "down"
check("영상을 볼 AI 가 답하지 못하면 받아 적은 글로 다른 AI 가", say(SAY["hear"])[0] == "claude")
connect(["claude", "local"])
ALL["claude"].fail = "limit"
who, _ = say(SAY["look"])
check("찾을 수 있는 AI 가 모두 닿았으면 풀릴 때 다시 답한다고 알린다", who is None and "저절로 다시" in st.talk_list(1)[0]["text"], (who, st.talk_list(1)[0]["text"]))
w.cool = {"gemini": time.time() + 9999}
ALL["claude"].fail = None
check("한 AI 라도 풀리면 영상 물음도 다시 답할 수 있다", talkretry._ready(w, SAY["hear"]))

print("6. 찾거나 볼 수 있는 AI 를 잇지 않았을 때")
connect(["local"])
who, req = say(SAY["look"])
check("찾을 수 없다는 것을 알고 답한다", who == "local" and "인터넷에서 찾아보는 것은 할 수 없다" in req.prompt, (who, req and req.prompt))
who, req = say(SAY["plain"])
check("그냥 하는 말에는 붙이지 않는다", who == "local" and "할 수 없다" not in req.prompt, req and req.prompt)
connect(["claude"])
check("찾을 수 있는 AI 에게도 붙이지 않는다", "할 수 없다" not in say(SAY["look"])[1].prompt)

def later():
    """조금 쉬었다가 다시 말한다: 대화는 이어지지만 받을 AI 는 차례표대로 다시 정한다."""
    rec = st.get("talk_session")
    for r in [rec] + rec["rest"]:
        r["at"] -= worker.TALK_STAY + 1
    st.set("talk_session", rec)


print("7. 다른 AI 가 한 번 답하고 돌아와도 대화를 잇는다")
connect(ALL, talk_order=SEEKER)
say("원두 이야기 하자")
later()
who, req = say(SAY["look"])
check("찾는 말은 다른 AI 가, 앞서 나눈 말과 함께", who == "gemini" and req.resume is None and talkctx.RECENT_HEAD in req.prompt and "원두 이야기" in req.prompt, (who, req.prompt))
later()
who, req = say("그럼 우산 챙겨?")
check("돌아온 말은 하던 대화에, 그 사이 나눈 말을 얹어", who == "claude" and req.resume == "판-claude" and talkctx.MISSED_HEAD in req.prompt and "서울 날씨" in req.prompt
      and "원두 이야기" not in req.prompt, (who, req.resume, req.prompt))
who, req = say("고마워")
check("바로 이어 묻는 말에는 다시 붙이지 않는다", who == "claude" and req.resume and talkctx.MISSED_HEAD not in req.prompt and "서울 날씨" not in req.prompt, req.prompt)
later()
who, req = say("내일은 어때, 날씨 다시 봐 줘")
check("찾아 주던 AI 도 제 대화를 잇는다", who == "gemini" and req.resume == "판-gemini" and "우산" in req.prompt and "서울 날씨" not in req.prompt, (who, req.resume, req.prompt))
who, req = say("오늘 뉴스 좀 찾아봐")
check("쉬지 않고 이어 물으면 덧붙일 것이 없다", who == "gemini" and talkctx.MISSED_HEAD not in req.prompt, (who, req.prompt))
ALL["gemini"].during = lambda: (setattr(ALL["gemini"], "during", lambda: None), later(), say("기다리는 동안 하나만, 원두는 냉동해도 돼?"))
say("오늘 환율 찾아봐")
rec = st.get("talk_session")
check("한 AI 가 찾는 동안 다른 AI 가 답해도 두 대화가 다 남는다", rec["engine"] == "gemini" and [(r["engine"], r["turns"]) for r in rec["rest"]] == [("claude", 4)], rec)
talkctx.forget(st, "gemini")
rec = st.get("talk_session")
check("계정이 바뀐 AI 의 대화만 놓는다", rec["engine"] == "claude" and not rec["rest"], rec)

print("8. 하던 이야기는 방금 답한 AI 가 이어서 받는다")
connect(ALL, talk_order=SEEKER)
st.set("talk_session", {})
who, req = say(SAY["look"])
check("찾는 말은 차례표대로", who == "gemini", who)
who, req = say("그중에 제일 가까운 데는?")
check("이어진 말은 찾아 둔 AI 가", who == "gemini" and req.resume == "판-gemini", (who, req.resume))
later()
check("한참 뒤의 말은 다시 차례표대로", say("심심해")[0] == "claude")
check("그 뒤로 찾는 말도 하던 AI 가", say(SAY["look"])[0] == "claude")
connect(["local", "claude"])
st.set("talk_session", {"engine": "local", "sid": "판-local", "at": time.time()})
check("내 컴퓨터 AI 가 대신 받았던 말은 붙들지 않는다", say("고마워")[0] == "claude")

print("\n%s" % ("모두 통과" if not check.bad else "실패 %d개: %s" % (len(check.bad), ", ".join(check.bad))))
sys.exit(1 if check.bad else 0)
