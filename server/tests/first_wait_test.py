# -*- coding: utf-8 -*-
"""1.16.7 첫 글자 문지기: 대화 AI 가 talk_first_wait 초 동안 아무 말이 없으면 다음 AI 에게 넘긴다."""
import json, os, sys, tempfile, threading, time
from _tools import check
PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tmp = tempfile.mkdtemp(prefix="firstwait-")
os.makedirs(tmp + "/data")
json.dump({"talk_first_wait": 1}, open(tmp + "/data/config.json", "w"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp, PLOP_RAM_GATE="0", PLOP_SELF_RESTART="0")
sys.path.insert(0, PLOP)
import config  # noqa: E402
import store as _store, worker as _worker  # noqa: E402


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
        self.auth = "subscription"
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

print("인터넷이 끊겼으면 더 기다리지 않고 그렇다고 말한다")
_worker.OFFLINE_SEC = .5
gone = E("gemini", False)
gone.offline = lambda: True
w._choose = lambda *a, **k: ([(gone, None)], [], {"engine": "gemini", "label": "gemini", "why": "x", "by": "card"})
w._split_by_rules = lambda *a, **k: False
reply3 = st.add_talk("hub", "", done=False)
t0 = time.time()
w._talk(reply3, "안녕", "test", False)
said = next(t["text"] for t in st.talk_list(5) if t["id"] == reply3)
check("혼자인 AI 도 바로 끝내고 까닭을 말한다: %s" % said, time.time() - t0 < 5 and said.startswith("인터넷에 연결되지 않아 gemini 에"))
from engines import base  # noqa: E402
for k in [k for k in os.environ if k.upper().endswith(("_PROXY", "_BASE_URL"))]:
    del os.environ[k]
base.urllib.request.getproxies = lambda: {}
real = base.Engine("x", {})
check("서버를 적지 않은 AI(내 컴퓨터)는 보지 않는다", real.offline() is False)
real.host = "없는-서버.invalid"
check("닿지 못하면 끊긴 것", real.offline() is True)
real.conf = {"env": {"ANTHROPIC_BASE_URL": "http://127.0.0.1:9"}}
check("다른 주소를 거치면 판단하지 않는다", real.offline() is False)
print("모두 통과 (%d)" % check.n)
