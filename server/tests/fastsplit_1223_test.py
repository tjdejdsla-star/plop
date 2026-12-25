#!/usr/bin/env python3
"""나누기에서 줄까지 (2026-12-23): 큰 일의 계획을 다른 AI 와 함께 보는 동안 같은 글의 다른 일은 먼저 시작하고,
함께 보기는 여러 개를 동시에 한다. 그사이 그만두거나, 글을 고치거나, 뒤 부탁이 붙어도 잃는 것이 없다.  진짜 AI 는 부르지 않는다."""
import json, os, sys, tempfile, threading, time
from _tools import Check, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plopsplit-"))
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0")
json.dump({"owner": {"name": "시험", "about": ""}, "engines": {"claude": {"type": "claude_code"}, "gemini": {"type": "agy"}},
           "route": {"missions": "big", "council": "big", "save": "save"}, "brief": {"on": False}}, open(tmp + "/data/config.json", "w"))
sys.path.insert(0, os.path.dirname(HERE))
import dispatch, drafts, route, store, verify, worker  # noqa: E402
import model_harness  # noqa: E402

check = Check(stop=False)
st = store.Store(tmp + "/data/plop.db")
dispatch.ensure(st)
W = worker.Worker
w = W(st, "http://127.0.0.1:1")


class Run:
    def __init__(self, fn):
        self.fn = fn

    def kill(self):
        pass

    def events(self):
        yield {"t": "result", "ok": True, "text": self.fn(), "usage": {}, "fail": None}


class Eng:
    """시험용 AI. 계획 함께 보기를 받으면 gate 가 열릴 때까지 기다렸다가 고친 계획을 준다."""
    auth, conf = "subscription", {}

    def __init__(self, name, label, type_):
        self.name, self.label, self.type = name, label, type_
        self.items, self.reqs = [], []
        self.now = self.most = 0
        self.gate, self.fail, self.lock = threading.Event(), False, threading.Lock()

    def available(self):
        return True

    def models(self):
        return ["sonnet", "opus"] if self.name == "claude" else ["gemini-4-neon-medium", "gemini-4-neon-high"]

    def start(self, req):
        self.reqs.append(req)
        return Run((lambda: self.look(req.prompt)) if "<<<PLAN" in req.prompt else (lambda: json.dumps({"items": self.items}, ensure_ascii=False)))

    def look(self, prompt):
        with self.lock:
            self.now += 1
            self.most = max(self.most, self.now)
        self.gate.wait(20)
        with self.lock:
            self.now -= 1
        if self.fail:
            return "읽을 수 없는 답"
        it = json.loads(prompt.split("<<<PLAN")[-1].split("PLAN>>>")[0])
        it.update(title=it["title"] + " 다듬음", body=it["body"] + " (함께 봄)", checks=["함께 정한 기준"])
        return json.dumps({"item": it, "changes": "빠진 점을 채웠어요."}, ensure_ascii=False)


claude, gemini = Eng("claude", "Claude", "claude_code"), Eng("gemini", "Gemini", "agy")
w._candidates = lambda role, size=None, want=None, cat=None: ([(claude, "sonnet" if role == "plan" else ""), (gemini, "")], [], [(claude, ""), (gemini, "")])
threading.Thread(target=w._plan_loop, daemon=True).start()
MS = [{"title": "자료 모으기", "body": "모은다", "need": "research"}, {"title": "표 만들기", "body": "만든다", "need": "files"}]


def item(title, **kw):
    return dict({"raw": title, "title": title, "cat": "작업실", "topic": "", "line_title": title, "body": title + " 를 한다", "plan": ["보기", "하기"],
                 "size": "light", "need": "files", "level": "normal", "uses": [], "checks": ["처음 기준"], "missions": []}, **kw)


def send(*items, text=None):
    """글 하나를 보낸다. → 그 글에서 나온 일 번호들(적은 차례)"""
    claude.items = [dict(i) for i in items]
    text = text or ", ".join(i["title"] for i in items)
    eid = st.add_entry(text, "web")
    for i in items:
        st.add_job(eid, i["raw"], i["title"], "작업실", [], status="planning")
    w.plan_q.put(eid)
    wait_for(lambda: w.plan_q.empty() and len([r for r in st.q("SELECT body FROM jobs WHERE entry_id=? AND parent IS NULL", (eid,)) if "를 한다" in str(r["body"])]) == len(items), 10)
    return eid, [r["id"] for r in st.q("SELECT id FROM jobs WHERE entry_id=? AND parent IS NULL ORDER BY pos", (eid,))]


def status(*ids):
    return [st.job(i)["status"] for i in ids]


print("1. 가벼운 일은 기다리지 않는다")
t0 = time.time()
eid, (big, small, big2) = send(item("큰 보고서", size="heavy", missions=MS), item("오타 고치기"), item("큰 점검", size="heavy"))
check("가벼운 일은 바로 줄에 선다", wait_for(lambda: status(small) == ["queued"], 5) and time.time() - t0 < 5, status(big, small, big2))
check("큰 일 둘은 계획을 함께 보는 중", status(big, big2) == ["planning", "planning"] and w.councils == {big, big2}, (status(big, big2), w.councils))
check("그동안에도 나누는 AI 가 본 제목·지시·기준이 적혀 있다", st.job(big)["body"] == "큰 보고서 를 한다" and verify.load(tmp + "/data", big)["checks"] == ["처음 기준"], st.job(big)["body"])
check("화면에 무엇을 하는지 남는다", wait_for(lambda: any("계획을 함께" in n["t"] for n in st.job(big)["notes"]), 5) and not any("계획을 함께" in n["t"] for n in st.job(small)["notes"]))
check("계획 함께 보기는 동시에", wait_for(lambda: gemini.now == 2, 5), gemini.now)
gemini.gate.set()
check("다 보면 스스로 줄에 선다", wait_for(lambda: status(big, big2) == ["running", "running"] and not w.councils, 10), (status(big, big2), w.councils))
j, j2 = st.job(big), st.job(big2)
kids = st.children(big)
check("고친 계획이 들어간다", j["title"] == "큰 보고서 다듬음" and j["body"] == "큰 보고서 를 한다 (함께 봄)" and verify.load(tmp + "/data", big)["checks"] == ["함께 정한 기준"], (j["title"], j["body"]))
check("미션 둘과 검토로 나뉘어 함께 줄에 선다", j["kind"] == "project" and [k["kind"] for k in kids] == ["mission", "mission", "review"] and {k["status"] for k in kids} == {"queued"}, [(k["kind"], k["status"]) for k in kids])
check("나누지 않은 큰 일은 일 하나와 검토", j2["kind"] == "project" and [k["kind"] for k in st.children(big2)] == ["mission", "review"])
check("함께 봤다는 기록", any("계획을 함께 봤어요: 빠진 점을 채웠어요." in n["t"] for n in j["notes"]), [n["t"] for n in j["notes"]])
check("시안은 나눈 일에 붙지 않는다", drafts.want_of(st, big) == 0)
req = next(r for r in gemini.reqs if "<<<PLAN" in r.prompt)
check("읽고 고치기만 하니 노력은 보통", req.effort == "medium" and w._large(("plan",), exclude="claude", level="normal")[0][0][1] in ("", "gemini-4-neon-medium"), (req.effort, req.model))

print("2. 함께 보는 사이에 생긴 일")
gemini.gate.clear()
eid, (big,) = send(item("그만둘 큰 일", size="heavy"))
wait_for(lambda: gemini.now == 1, 5)
check("기다리는 동안 그만둘 수 있다", w.cancel(big) and status(big) == ["canceled"])
gemini.gate.set()
check("그만둔 일은 되살아나지 않는다", wait_for(lambda: not w.councils, 10) and status(big) == ["canceled"] and not st.children(big) and st.job(big)["title"] == "그만둘 큰 일", status(big))
gemini.gate.clear()
eid, (big,) = send(item("바뀔 큰 일", size="heavy"))
wait_for(lambda: gemini.now == 1, 5)
_, (new,) = send(item("덧붙임", amends=big))
check("뒤 부탁은 기다리지 않고 앞 일에 붙는다", wait_for(lambda: status(new) == ["canceled"], 5) and "덧붙임 를 한다" in st.job(big)["body"], (status(new), st.job(big)["body"]))
gemini.gate.set()
wait_for(lambda: not w.councils, 10)
b = st.job(big)["body"]
check("함께 본 뒤에도 뒤 부탁이 남는다", b.startswith("바뀔 큰 일 를 한다 (함께 봄)" + W.AMEND_HEAD) and "덧붙임 를 한다" in b and "덧붙임 를 한다" in st.children(big)[0]["body"], b)
gemini.gate.clear()
eid, (big,) = send(item("고칠 큰 일", size="heavy"))
wait_for(lambda: gemini.now == 1, 5)
st.update_job(big, body="사람이 다시 쓴 글", title="사람이 지은 제목")
gemini.gate.set()
wait_for(lambda: not w.councils, 10)
check("사람이 고친 글이 이긴다", st.job(big)["body"] == "사람이 다시 쓴 글" and st.job(big)["title"] == "사람이 지은 제목" and status(big) == ["queued"], st.job(big)["body"])

print("3. 함께 보기가 안 될 때와 켤 때")
gemini.fail = True
eid, (big,) = send(item("혼자 할 큰 일", size="heavy", missions=MS))
check("답을 못 읽으면 처음 계획대로 간다", wait_for(lambda: status(big) == ["running"], 10) and st.job(big)["body"] == "혼자 할 큰 일 를 한다" and [k["kind"] for k in st.children(big)] == ["mission", "mission", "review"], (status(big), st.job(big)["body"]))
gemini.fail = False
orig = w._plan_council
w._plan_council = lambda *a, **k: 1 / 0
eid, (big,) = send(item("넘어지는 큰 일", size="heavy"))
check("함께 보다 넘어져도 일은 줄에 선다", wait_for(lambda: status(big) == ["queued"] and not w.councils, 10), status(big))
w._plan_council = orig
gemini.gate.clear()
eid, (big, small) = send(item("끊길 큰 일", size="heavy"), item("작은 일"))
wait_for(lambda: gemini.now == 1 and status(small) == ["queued"], 5)
n = len(st.q("SELECT id FROM jobs"))
w2 = W(st, "http://127.0.0.1:1")   # 이 사이에 plop 이 꺼졌다 켜진 것: 적어 둔 계획 그대로 줄에 서고, 같은 글을 다시 나누지 않는다
for r in st.q("SELECT id FROM jobs WHERE status='planning'"):
    w2._queue_job(r["id"])
check("다시 켜도 적어 둔 계획으로 이어 간다", status(big) == ["queued"] and st.job(big)["body"] == "끊길 큰 일 를 한다" and len(st.q("SELECT id FROM jobs")) == n)
gemini.gate.set()
check("뒤늦은 답은 줄에 선 일을 바꾸지 않는다", wait_for(lambda: not w.councils, 10) and st.job(big)["body"] == "끊길 큰 일 를 한다" and status(big) == ["queued"])

print("4. 같은 스레드는 차례대로")
gemini.gate.clear()
tid = dispatch.new_thread(st, "한 줄", "시험")
eid, (big, small) = send(item("먼저 할 큰 일", size="heavy"), item("뒤에 할 작은 일"))
wait_for(lambda: status(small) == ["queued"], 5)
for i in (big, small):
    dispatch.attach(st, "job", i, tid)
st.x("UPDATE jobs SET status='canceled' WHERE status='queued' AND id!=?", (small,))
went = []
w._slot = lambda jid: went.append(jid)
w.parallel = lambda: 5
w._dispatch()
check("앞 일의 계획을 보는 동안 같은 스레드의 뒤 일은 기다린다", went == [] and w.wait_reasons.get(small) == "같은 스레드 앞 일이 끝나면 시작", (went, w.wait_reasons))
other = st.add_job(eid, "다른 일", "다른 일", "작업실", [], status="queued")
w._dispatch()
check("다른 일은 나간다", wait_for(lambda: went == [other], 3), went)
gemini.gate.set()

print("5. 사람이 함께 논의하자고 했으면 노력을 높게")
gemini.reqs.clear()
eid, (one,) = send(item("작은 결정"), text="작은 결정, 같이 논의해서 해 줘")
check("작은 일도 함께 보고 높은 노력으로", wait_for(lambda: any(r.effort == "high" for r in gemini.reqs if "<<<PLAN" in r.prompt), 10) and wait_for(lambda: st.job(one)["kind"] == "project", 10), [r.effort for r in gemini.reqs])

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
