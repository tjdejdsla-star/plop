# -*- coding: utf-8 -*-
"""1.16.7 첫 글자 문지기: 대화 AI 가 talk_first_wait 초 동안 아무 말이 없으면 다음 AI 에게 넘긴다."""
import json, os, sys, tempfile, threading, time
HUB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tmp = tempfile.mkdtemp(prefix="firstwait-")
os.makedirs(tmp + "/data")
json.dump({"talk_first_wait": 1}, open(tmp + "/data/config.json", "w"))
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp, HUB_RAM_GATE="0", HUB_SELF_RESTART="0")
sys.path.insert(0, HUB)
import config  # noqa: E402
import store as _store, worker as _worker  # noqa: E402

ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name)
    if not cond:
        sys.exit(1)
    ok_n += 1


class SlowRun:
    def __init__(self, talk):
        self.killed = threading.Event()
        self.talk = talk

    def events(self):
        yield {"t": "session", "id": "s1"}
        if self.talk:
            yield {"t": "delta", "text": "바로 답해요."}
            yield {"t": "result", "ok": True, "text": "바로 답해요.", "usage": {}, "fail": None}
            return
        self.killed.wait(10)   # 말없이 기다리다 꺼진다

    def kill(self):
        self.killed.set()


class E:
    def __init__(self, name, talk):
        self.name, self.label, self.talk = name, name, talk
        self.type, self.nudge = ("claude_code", False) if name == "claude" else ("agy", True)
        self.runs = []

    def start(self, req):
        r = SlowRun(self.talk)
        self.runs.append(r)
        return r


st = _store.Store(tmp + "/data/t.db")
w = _worker.Worker(st, "http://127.0.0.1:1")
slow, fast = E("gemini", False), E("claude", True)
w._choose = lambda *a, **k: ([(slow, None), (fast, None)], [], {"engine": "gemini", "label": "gemini", "why": "x", "by": "card"})
me = st.add_talk("me", "안녕")
reply = st.add_talk("hub", "", done=False)
t0 = time.time()
w._talk(reply, "안녕", "test", False)
took = time.time() - t0
check("말없는 AI 는 1초 뒤 꺼졌다", slow.runs and slow.runs[0].killed.is_set() and took < 5)
check("다음 AI 가 답했다", fast.runs and "바로 답해요" in (next((t["text"] for t in st.talk_list(5) if t["id"] == reply), "") or ""))
slow2 = E("gemini", True)
w._choose = lambda *a, **k: ([(slow2, None), (fast, None)], [], {"engine": "gemini", "label": "gemini", "why": "x", "by": "card"})
reply2 = st.add_talk("hub", "", done=False)
n = len(fast.runs)
w._talk(reply2, "안녕", "test", False)
check("바로 답하면 넘기지 않는다", len(fast.runs) == n)
print("모두 통과 (%d)" % ok_n)
