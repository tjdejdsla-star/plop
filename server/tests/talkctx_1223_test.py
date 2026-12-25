#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""이어 하는 대화에는 아직 보내지 않은 것만(talkctx.py): 지시문 한 번, 현황은 달라진 줄만, 새 대화에는 앞서 나눈 말을 함께.
AI 는 부르지 않는다(대역).  python3 tests/talkctx_1223_test.py"""
import sys, time
from types import SimpleNamespace

from route_eval import build, worker_mod as wm
import talkctx

st, worker = build()
wm.linkmemo = None
wm.aboutme.context = lambda *a, **k: "[알아 둔 것]\n- 사용자는 짧은 답을 좋아한다"
worker._history_text = lambda q: ""
STATUS = {"text": "- 지금 시각: 1시\n- 하는 중: 화면 고치기 [작업]\n- 하는 중: 표 만들기 [작업]\n[이 Mac 에 열려 있는 AI 세션]\n- 가 · 3분 전"}
worker._status_text = lambda: STATUS["text"]
fails, reqs = [], []


def check(name, cond, more=""):
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond else "  %s" % (more,)), flush=True)
    if not cond:
        fails.append(name)


class Fake:
    """지시문을 글 앞에 붙이는 AI(sticks) 와 따로 받는 AI."""
    label = "AI"; auth = "local"; type = "openai"; nudge = False; keeps_warm = False; conf = {}

    def __init__(self, name, sticks):
        self.name, self.system_sticks = name, sticks
        self.n, self.lost, self.ctx = 0, set(), 5000

    def start(self, req):
        reqs.append(req)
        if req.resume in self.lost:
            return SimpleNamespace(events=lambda: iter([{"t": "result", "ok": False, "text": "", "usage": {}, "fail": "other"}]), kill=lambda: None)
        self.n += 1
        sid = req.resume or "%s-%d" % (self.name, self.n)
        return SimpleNamespace(kill=lambda: None, events=lambda: iter([
            {"t": "session", "id": sid}, {"t": "delta", "text": "답이에요"},
            {"t": "result", "ok": True, "text": "답이에요", "usage": {"input_tokens": self.ctx, "ctx": self.ctx}}]))


def say(eng, q, place="", hint=None):
    me = st.add_talk("me", q)
    reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
    worker.talk_place = lambda r: place
    worker._talk_one(reply, q, "hub", False, eng, "", [], hint=hint)
    return reqs[-1]


wm.drawing.aid = lambda *a: ""   # 이 Mac 에 Gemini 가 있느냐에 따라 달라지는 글은 뺀다
for sticks in (True, False):
    print("지시문을 글 앞에 붙이는 AI" if sticks else "지시문을 따로 받는 AI")
    e = Fake("stick" if sticks else "apart", sticks)
    base = wm.talk_prompt(e, "")
    st.set("talk_session", None)
    r1 = say(e, "화면 고치기 어디까지 했어?")
    check("첫 말: 지시문과 현황 전체와 기억", r1.system == base and r1.resume is None and "표 만들기" in r1.prompt and "짧은 답" in r1.prompt)
    r2 = say(e, "그건 언제 끝나?")
    check("이어 묻는 말: 같은 대화", r2.resume == "%s-1" % e.name, r2.resume)
    check("지시문은 " + ("다시 보내지 않는다" if sticks else "늘 같은 글(캐시)"), r2.system == ("" if sticks else base))
    check("바뀐 것이 없으면 현황·기억을 다시 보내지 않는다", "표 만들기" not in r2.prompt and "짧은 답" not in r2.prompt and "[받은 말]\n그건 언제 끝나?" in r2.prompt, r2.prompt)
    old = STATUS["text"]
    STATUS["text"] = old.replace("- 하는 중: 화면 고치기 [작업]", "- 끝냄 1시 5분: 화면 고치기 → 단추를 맞췄어요").replace("3분 전", "9분 전")
    r3 = say(e, "이제는?")
    check("달라진 줄만 보낸다", "단추를 맞췄어요" in r3.prompt and "표 만들기" not in r3.prompt and "9분 전" not in r3.prompt, r3.prompt)
    STATUS["text"] = "- 지금 시각: 2시\n[이 Mac 에 열려 있는 AI 세션]\n- 가 · 20분 전"
    r4 = say(e, "다른 건?")
    check("사라진 일도 알린다", "이제 목록에 없는 것" in r4.prompt and "표 만들기" in r4.prompt, r4.prompt)
    STATUS["text"] = old
    e.ctx = 5000 + talkctx.GROW
    say(e, "길게 이야기하자")
    r5 = say(e, "그거 마저 해 줘")
    check("문맥이 다 차면 새 대화로, 앞서 나눈 말을 함께", r5.resume is None and r5.system == base and talkctx.RECENT_HEAD in r5.prompt
          and "사용자: 길게 이야기하자" in r5.prompt and "plop: 답이에요" in r5.prompt, r5.prompt)
    check("이번 말은 앞서 나눈 말에 넣지 않는다", r5.prompt.count("그거 마저 해 줘") == 1)
    e.ctx = 5000

print("말한 자리마다 따로")
e = Fake("place", True)
st.set("talk_session", None)
say(e, "첫 화면 말")
r = say(e, "스레드 말", place="thread:7")
check("스레드에서 한 말은 첫 화면 대화에 이어지지 않는다", r.resume is None and talkctx.RECENT_HEAD not in r.prompt, (r.resume, r.prompt))
r = say(e, "스레드 말 둘", place="thread:7")
check("같은 스레드는 제 대화를 잇는다", r.resume == "place-2", r.resume)
r = say(e, "첫 화면 말 둘")
check("첫 화면은 첫 화면 대화를 잇는다", r.resume == "place-1", r.resume)
talkctx.tidy(st, 1800)
check("살아 있는 기록은 그대로", (st.get("talk_session:thread:7") or {}).get("sid") == "place-2")
talkctx.tidy(st, -1)
check("지난 기록은 치운다", st.get("talk_session:thread:7") is None and (st.get("talk_session") or {}).get("sid") == "place-1")

print("이어 갈 대화가 사라졌을 때")
e.lost.add("place-1")
n = len(reqs)
r = say(e, "이어서 답해 줘")
check("새 대화로 한 번 더 묻는다", len(reqs) == n + 2 and reqs[-2].resume == "place-1" and r.resume is None and "첫 화면 말 둘" in r.prompt)
check("답이 왔다", st.talk_list(1)[0]["text"] == "답이에요" and not st.talk_list(1)[0].get("failed"))
talkctx.forget(st, "place")
check("계정이 바뀌면 이어 가지 않는다", say(e, "안녕").resume is None)

print("기억을 지웠을 때")
e = Fake("memory", True)
st.set("talk_session", None)
alive = {1, 2}
wm.aboutme.alive = lambda s: alive
wm.aboutme.context = lambda *a, **k: "[기억해 둔 것]\n" + "\n".join("- (%d) 사정 %d" % (n, n) for n in sorted(alive))
say(e, "안녕")
check("그대로면 이어 간다", say(e, "그럼 이건?").resume == "memory-1")
alive.discard(2)
r = say(e, "내가 뭐라고 했지?")
check("잊어 달라고 한 기억은 대화도 들고 있지 않는다", r.resume is None and "사정 1" in r.prompt and "사정 2" not in r.prompt, r.prompt)
alive.add(3)
check("늘어난 기억은 그 대화에 마저 건넨다", (lambda r: r.resume and "사정 3" in r.prompt and "사정 1" not in r.prompt)(say(e, "하나 더")))
wm.aboutme.context = lambda *a, **k: ""

print("보내지 않은 것만 고르기")
rec = {}
a = "[이 대화가 놓고 이야기하는 결과]\n읽고 답한다.\n- 일: 표\n- 요약: 표를 만들었어요\n\n남긴 말"
b = a.replace("일: 표", "일: 그림").replace("표를 만들었어요", "그림을 그렸어요")
check("처음에는 모두", talkctx.unsent(rec, a) == a, talkctx.unsent({}, a))
check("그대로면 없음", talkctx.unsent(rec, a) == "")
got = talkctx.unsent(rec, b)
check("다른 결과로 옮기면 달라진 줄과 제목", "일: 그림" in got and got.startswith("[이 대화가") and "읽고 답한다" not in got, got)
got = talkctx.unsent(rec, a)
check("앞 결과로 돌아오면 무엇에 대한 것인지 다시", "일: 표" in got and "앞에서 받은 그대로" in got and "요약" not in got, got)
got = talkctx.unsent(rec, a + "\n\n상관없는 이야기면 넘어간다.")
check("빈 줄 뒤에 늘어난 줄도 제목과 함께", got.startswith("[이 대화가") and "상관없는" in got, got)
talkctx.said(rec, "표를 더 크게", "그럴게요")
check("방금 오간 말은 앞선 흐름으로 다시 보내지 않는다", talkctx.unsent(rec, "[줄]\n- 이 줄의 앞선 흐름:\n  사용자: 표를 더 크게\n  플롭: 그럴게요\n  플롭: 새 말").endswith("앞선 흐름:\n  플롭: 새 말"))

print("앞서 나눈 말")
now = time.time()
yesterday = time.mktime(time.localtime(now - 86400)[:3] + (12, 0, 0, 0, 0, -1))   # 몇 시에 돌려도 어제 낮
st.x("DELETE FROM talk")
for at, role, text in ((now - 9 * 86400, "me", "아주 옛말"), (yesterday, "me", "어제 말"), (yesterday + 10, "hub", "어제 답"),
                       (now - 100, "me", "방금 말"), (now - 90, "hub", "1번 " + "가" * 900 + " 2번 끝")):
    st.x("INSERT INTO talk(role, text, at, done) VALUES(?,?,?,1)", (role, text, at))
rid = st.add_talk("hub", "", done=False)
got = talkctx.recent(st, rid)
check("바로 앞 답은 길어도 그대로, 오래된 말은 때와 함께, 아주 옛말은 뺀다",
      "2번 끝" in got and got.count("가") > 850 and "어제 말" in got and "(어제 " in got and "아주 옛말" not in got, got)
check("오래된 것부터", got.index("어제 말") < got.index("방금 말") < got.index("1번"))
inside = {r["id"] for r in st.q("SELECT id FROM talk WHERE text IN ('어제 말','방금 말')")}
got = talkctx.recent(st, rid, inside=inside)
check("스레드 안에서 한 말은 방금 것만, 어디서 한 말인지와 함께", "어제 말" not in got and "사용자(다른 스레드 안에서): 방금 말" in got, got)
st.set("talk_new_at", now - 95)
check("새 대화를 누른 뒤에는 그 뒤의 말만", "방금 말" not in talkctx.recent(st, rid) and "1번" in talkctx.recent(st, rid))
print("모두 통과" if not fails else "실패 %d: %s" % (len(fails), fails))
sys.exit(1 if fails else 0)
