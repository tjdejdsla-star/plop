"""대화가 AI 를 직접 쓸 때보다 못해지지 않게 하는 것들: 여러 대상의 사진, 찾은 이름만 내보내기, 찾아 달라면 꼭 찾기,
붙인 것을 다음 말에 알려 주기, 거쳐 가는 링크 풀기, 가벼운 모델 거들기, 로그인이 풀렸다는 소식. 진짜 AI 와 인터넷은 부르지 않는다."""
import json, os, sys, time
from types import SimpleNamespace
from unittest.mock import patch

os.environ["PLOP_TALK_FRONT"] = "1"
from route_eval import build, worker_mod as wm
from _tools import Check
import detect, reallink, route, webphotos

check = Check(stop=False)
st, worker = build()
worker._history_text, worker._status_text = (lambda q: ""), (lambda: "- 하는 중: 비밀장소 답사표")
worker._ready_plan, worker._link_plan = (lambda: None), (lambda *a, **k: None)
wm.linkmemo = None
wm.aboutme.context = lambda *a: "- (1) 단골 가게는 몰래식당"
reqs, asked = [], []


class Model:
    name, label, auth, type, nudge, conf = "demo", "demo", "subscription", "agy", False, {}
    keeps_warm = system_sticks = False
    script = []

    def start(self, req):
        reqs.append(req)
        events = self.script.pop(0)
        return SimpleNamespace(kill=lambda: None, events=lambda: iter(events))


def turn(text, *tools):
    evs = [{"t": "session", "id": "판"}]
    for i, (name, query, got) in enumerate(tools):
        evs += [{"t": "tool", "id": str(i), "name": name, "input": {"query": query}}, {"t": "tool_result", "id": str(i), "is_error": False, "text": got}]
    return evs + [{"t": "delta", "text": text}, {"t": "result", "ok": True, "text": text, "usage": {}}]


model = Model()


def say(q, *script):
    model.script = list(script)
    me = st.add_talk("me", q)
    reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
    worker._talk_one(reply, q, "hub", False, model, "", [])
    r = st.q("SELECT text, extra FROM talk WHERE id=?", (reply,))[0]
    return r["text"], json.loads(r["extra"] or "{}").get("media_files") or []


def pictures(subject, limit, folder):
    asked.append((subject, limit))
    n = 0 if "없는집" in subject else limit
    return [{"kind": "image", "path": "/tmp/%s-%d.jpg" % (subject, i), "name": "%s-%d.jpg" % (subject, i)} for i in range(n)], ["https://example.org/%d" % i for i in range(n)]


print("1. 여러 대상의 사진")
with patch.object(webphotos, "pictures", pictures):
    say("동네 빵집 추천해 줘", turn("**소금집**이 가장 좋아요. **밀밭집**과 **없는집**도 있어요.", ("search_web", "동네 빵집 추천", "")))
    text, pics = say("전부 사진 보여줘", turn("세 곳의 사진이에요.\n[보여주기] 웹 사진: 소금집 빵집 | 2\n[보여주기] 웹 사진: 밀밭집 빵집 | 2\n[보여주기] 웹 사진: 없는집 빵집 | 2"))
    check("대상마다 하나씩 찾는다", sorted(a[0] for a in asked) == ["밀밭집 빵집", "소금집 빵집", "없는집 빵집"], asked)
    check("그림마다 대상 이름이 붙는다", [p["caption"] for p in pics] == ["소금집 빵집"] * 2 + ["밀밭집 빵집"] * 2, pics)
    check("찾지 못한 것은 따로 알린다", "찾지 못한 것" in text and "없는집" in text and "소금집" in text, text)
    say("첫째 집 더 크게", turn("소금집이에요."))
    check("다음 말에는 무엇이 붙었는지 알려 준다", "plop 이 붙인 것" in reqs[-1].prompt and "밀밭집 빵집" in reqs[-1].prompt, reqs[-1].prompt[-600:])
    text, pics = say("없는집만", turn("없는집 사진이에요.\n[보여주기] 웹 사진: 없는집 | 2"))
    check("하나도 없으면 있다고 말하지 않는다", not pics and not text.startswith("없는집 사진이에요"), text)

print("2. 인터넷으로 나가는 낱말")
heard = worker._heard
check("찾은 이름은 나간다", heard("사진", "소금집") == "소금집")
check("현황과 기억에만 있는 이름은 나가지 않는다", heard("사진", "비밀장소") == "" and heard("사진", "몰래식당") == "")
say("거기 어때", turn("**비밀장소**와 **몰래식당**, **바다집**이 좋아요.", ("search_web", "좋은 데", "")))
check("답에 섞여 나와도 그렇다", heard("사진", "비밀장소") == "" and heard("사진", "몰래식당") == "" and heard("사진", "바다집") == "바다집")
say("파일에서 봐 줘", turn("**장부속집**이 있어요.", ("view_file", "장부", "장부속집"), ("search_web", "집", "")))
check("이 Mac 의 것도 읽은 답에서는 가져오지 않는다", heard("사진", "장부속집") == "")
say("뭐 있나", turn("있어요.", ("WebSearch", "산골집 후기", "산골집은 들녘집 옆")))
check("찾은 말과 찾아 온 글", heard("사진", "산골집 들녘집") == "산골집 들녘집")
check("이름에 든 부호는 빼고, 내보내지 않을 낱말만 뺀다", heard("'산골집: 들녘집!' 가족 사진", "산골집: 들녘집! 가족") == "산골집 들녘집")
worker.web_seen = type(worker.web_seen)([(at - wm.TALK_KEEP - 1, t) for at, t in worker.web_seen], maxlen=60)
check("오래된 것은 잊는다", heard("사진", "산골집") == "")

print("3. 찾아 달라면 찾는다")
n = len(reqs)
text, _ = say("인터넷에서 요즘 환율 찾아봐", turn("직접 검색해 보세요."), turn("1,400원이에요.", ("search_web", "환율", "")))
check("찾지 않고 답했으면 한 번 더 시킨다", text == "1,400원이에요." and len(reqs) == n + 2 and "찾지 않고 답했다" in reqs[-1].prompt, (text, len(reqs) - n))
n = len(reqs)
text, _ = say("인터넷에서 요즘 환율 찾아봐", turn("모르겠어요."), turn("그래도 모르겠어요."))
check("두 번까지만", text == "그래도 모르겠어요." and len(reqs) == n + 2)
n = len(reqs)
say("인터넷에서 요즘 환율 찾아봐", turn("1,400원이에요.", ("search_web", "환율", "")))
say("환율이 뭐야", turn("돈의 값이에요."))
check("찾았거나 찾으라는 말이 아니면 한 번", len(reqs) == n + 2)

print("4. 거쳐 가는 링크")
via = "https://vertexaisearch.cloud.google.com/grounding-api-redirect/AbC-_9=="
got = reallink.fix("[가게](%s) 그리고 [다른 곳](%sx) [그대로](https://example.org/a)" % (via, via), ask=lambda u: "" if u.endswith("x") else "https://example.org/real")
check("진짜 주소로 바꾸고, 모르면 그대로", got == "[가게](https://example.org/real) 그리고 [다른 곳](%sx) [그대로](https://example.org/a)" % via, got)

print("5. 가벼운 모델 거들기")
eng = lambda auth="subscription", **conf: SimpleNamespace(auth=auth, conf=conf, name="x", type="agy")
level = lambda e, m="": route.help_level(e, m)
check("가벼운 모델과 내 컴퓨터 AI 는 가장 많이", [level(eng(), "gemini-4-hydrogen-low"), level(eng("local"), "아무거나"), level(eng(model="haiku")), level(eng(), "gemini-4-neon-low")] == [2] * 4)
check("가운데 모델은 조금, 센 모델은 묶지 않는다", [level(eng(), m) for m in ("gemini-4-neon-high", "gemini-4-carbon-high", "gpt-6.2-sol", "opus", "sonnet", "fable", "gpt-6.3-astra")] == [1, 1, 1, 0, 0, 0, 0])
check("센 모델의 지시문은 그대로", "[답하기 전에]" in wm.talk_prompt(eng(), "haiku") and "[답하기 전에]" in wm.talk_prompt(eng(), "gpt-6.2-sol") and "[답하기 전에]" not in wm.talk_prompt(eng(), "opus"))

check("더 찾으라는 말은 가벼운 모델에게만", "[더 찾아보기]" in wm.talk_prompt(eng(), "haiku") and "[더 찾아보기]" not in wm.talk_prompt(eng(), "gemini-4-neon-high"))

note = lambda m: wm.model_note(eng(), m)
parts = wm.prompt_parts("models.md")
check("일에는 거들 만큼 한 덩이와 계열 한 덩이", [(parts["more"] in note(m), parts["some"] in note(m)) for m in ("haiku", "gemini-4-neon-high", "gpt-6.2-sol", "opus", "gpt-6.3-astra", "fable")] == [(1, 0), (0, 1), (0, 1), (0, 0), (0, 0), (0, 0)])
check("제 계열의 말만 받는다", all([k for k in parts if k not in ("more", "some") and parts[k] in note(m)] == [k] for k, m in (("neon", "gemini-4-neon-high"), ("carbon", "gemini-4-carbon-medium"), ("sol", "gpt-6.2-sol"), ("astra", "gpt-6.3-astra"), ("opus", "claude-opus-5-6"), ("fable", "fable"))) and note("sonnet") == note("") == "")
check("완주를 맡는 모델은 저마다 받는 말이 있거나 거들어 준다", all(note(m) for m in route.data()["finish"] if m != "argon"))
check("센 모델을 말로 묶지 않는다", all(len(note(m)) < 260 and note(m).count("\n- ") <= 4 for m in ("opus", "fable", "gpt-6.3-astra")))

print("6. 로그인 소식")
now = time.time()
tool = lambda state, id_="claude": {"id": id_, "name": id_, "state": state}
news = lambda state, told, end=0: detect.login_news([tool(state)], told, {"claude": end}, now)
check("쓰던 AI 가 풀리면 한 번 알린다", len(news("login", {"claude": "ready"})[0]) == 1 and news("login", {"claude": "out"})[0] == [])
check("처음부터 쓰지 않던 AI 는 알리지 않는다", news("login", {}) == ([], {}))
found, kept = news("ready", {"claude": "ready"}, now + 86400)
check("끝나기 사흘 앞서 한 번", len(found) == 1 and news("ready", kept, now + 86400)[0] == [] and news("ready", {"claude": "ready"}, now + 9 * 86400)[0] == [])
check("잠깐 확인하지 못한 것은 바뀐 것이 아니다", news("none", {"claude": "ready"}) == ([], {"claude": "ready"}))

print("7. 공유 창에 적은 물음")
import memo
for why, asks in (("우리 가게에도 이거 가능한가", True), ("이거 뭐가 좋은지 알려줘", True), ("왜 유명한지 궁금", True), ("우리도 쓸 수 있을까?", True), ("나중에 읽기", False), ("디자인 참고", False), ("선물 후보", False), ("", False)):
    check("%s: %s" % ("답한다" if asks else "담기만 한다", why or "(빈 말)"), memo.asks(why) is asks)

print("모두 통과" if not check.bad else "실패 %d개: %s" % (len(check.bad), ", ".join(check.bad)))
sys.exit(bool(check.bad))
