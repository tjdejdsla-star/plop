#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""early-1223 시험: 직접 돌려 보는 검토를 기다리지 않고 나온 결과를 먼저 보인다. AI 를 부르지 않는다(가짜 엔진).
python3 tests/early_1223_test.py"""
import json, os, sys, tempfile, time

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path[:0] = [PLOP, HERE]
from _tools import Check  # noqa: E402
check = Check(stop=False)

T = os.path.realpath(tempfile.mkdtemp(prefix="early1223-"))
os.environ["PLOP_DATA"] = T + "/data"
os.environ["PLOP_CONFIG"] = T + "/data/config.json"
os.environ["PLOP_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"rewrite": False}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, store, verify, worker  # noqa: E402

D = T + "/data"


class FRun:
    detached = False

    def __init__(self, evs):
        self.evs = evs

    def events(self):
        yield from self.evs

    def kill(self):
        pass


class FEng:
    nudge = False

    def __init__(self, name, label, script, typ="", probe=None):
        self.name, self.label, self.script, self.calls, self.type, self.probe = name, label, list(script), [], typ, probe
        self.conf = {}

    def available(self):
        return True

    def models(self):
        return ["opus", "sonnet"]

    def where(self):
        return None

    def start(self, req):
        self.calls.append({"prompt": req.prompt, "resume": req.resume, "verify": getattr(req, "verify", False)})
        if self.probe:
            self.probe(req, len(self.calls))
        text = self.script.pop(0)
        evs = [] if getattr(req, "verify", False) else [{"t": "session", "id": "%s-s%d" % (self.name, len(self.calls))}]
        return FRun(evs + [{"t": "result", "ok": True, "text": text, "fail": None, "stderr": "", "usage": {"duration_ms": 10, "cost": 0, "turns": 1}}])


st = store.Store(D + "/plop.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._limit_plan = lambda jid, j, c, p: (c, p)
w._cool = lambda eng, blob="": time.time() + 3600
w._model_limit = lambda *a, **k: None


def add(text, title, status="queued", **kw):
    return st.add_job(None, text, title, "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status=status, need="code", lvl="normal", **kw)


def run_job(jid, eng, verifier):
    w._choose_job = lambda j, free=False: ([(eng, "neon")], [(eng, "neon")], None)
    w._verifier = lambda j: (verifier, "sonnet") if verifier else (None, None)
    with w.lock:
        w.active[jid] = {"live": True}
    try:
        w._run(jid)
    finally:
        with w.lock:
            w.active.pop(jid, None)
    return st.job(jid)


open(T + "/Work/drafts/안내.html", "w").write("<p>단추</p>")
WORK1 = "[단계 1]\n고쳤어요.\n요약: 보내기 단추를 작성칸 안으로 옮겼어요\n바뀐 것: 단추가 밖 → 안\n근거: 시험 통과\n파일: drafts/안내.html"
WORK2 = "[단계 1]\n다시 고쳤어요.\n요약: 단추가 잘리던 것을 고쳤어요\n바뀐 것: 잘림 → 안 잘림\n근거: 찍어 봄\n파일: 없음"
V_BAD = "[단계 1]\n확인: 안 됨 | 단추가 보인다 | 찍어 보니 잘림\n판정: 고칠 것 있음\n고칠 것:\n1. 단추 폭이 넓어요.\n요약: 단추가 잘려요\n파일: 없음"
V_OK = "[단계 1]\n확인: 통과 | 단추가 보인다 | 찍어 보니 안 잘림\n판정: 통과\n요약: 모두 통과해요\n파일: 없음"
seen = []


def look(jid, tag):
    j = st.job(jid)
    pub = st.job_public(dict(j))
    seen.append({"tag": tag, "status": j["status"], "summary": j["summary"], "path": j["path"], "early": pub.get("early"), "now": pub.get("now"),
                 "head": (pub.get("report") or {}).get("head"), "report_early": (pub.get("report") or {}).get("early"),
                 "item": dispatch.job_item(st, j), "done": len(st.q("SELECT 1 FROM done WHERE job_id=?", (jid,)))})


print("1. 검토하는 동안 결과가 먼저 보인다")
told = []
st.notify_fns.append(lambda *a, **k: told.append(a[0] if a else k))
jid = add("보내기 단추 작성칸 안으로 옮겨줘", "보내기 단추 옮기기")
verify.save_plan(D, jid, {"need": "code", "checks": ["단추가 보인다"]})
A = FEng("fa", "Gemini", [WORK1, WORK2], probe=lambda req, n: look(jid, "work%d" % n))
V = FEng("claude", "Claude", [V_BAD, V_OK], typ="claude_code", probe=lambda req, n: (look(jid, "verify%d" % n), told.append("--verify%d" % n)))
V.isolated_verify = True
j = run_job(jid, A, V)
by = {x["tag"]: x for x in seen}
check("처음 일하는 동안에는 먼저 보인 결과가 없다", by["work1"]["early"] is None and not by["work1"]["summary"], by["work1"])
v1 = by["verify1"]
check("검토가 도는 동안 일은 하는 중이고 결과·파일·보고가 이미 보인다", v1["status"] == "running" and v1["summary"].startswith("보내기 단추를 작성칸 안으로 옮겼어요")
      and v1["path"].endswith("안내.html") and v1["head"], v1)
check("상태는 '마지막으로 확인하는 중', 지금 하는 것 한 줄도 같다", v1["early"] == "check" and v1["now"] == dispatch.EARLY_NOW["check"] and v1["item"]["now"] == v1["now"] and v1["item"]["early"] == "check", v1)
check("보고 안에는 상태 표시가 새지 않는다", v1["report_early"] is None, v1)
check("끝난 것으로 세지 않고 알리지도 않는다", v1["done"] == 0 and "done" not in told[:told.index("--verify1")], told)
w2 = by["work2"]
check("찾은 것을 고치는 동안에는 '고치는 중'", w2["early"] == "fix" and w2["now"] == dispatch.EARLY_NOW["fix"], w2)
v2 = by["verify2"]
check("고친 뒤 다시 확인하는 동안에는 고친 결과가 먼저 보인다", v2["early"] == "check" and v2["summary"].startswith("단추가 잘리던 것을 고쳤어요") and v2["path"].endswith("안내.html"), v2)
pub = st.job_public(dict(j))
check("끝나면 마지막 보고가 덮고 표시는 사라진다", j["status"] == "done" and "early" not in pub and '"early"' not in (j["report"] or "") and j["summary"].endswith("검토 반영함"), [j["report"], j["summary"]])
check("끝남은 한 번만 적힌다", len(st.q("SELECT 1 FROM done WHERE job_id=?", (jid,))) == 1)

print("2. 스레드 화면")
dispatch.ensure(st)
flow.ensure(st)
t = dispatch.new_thread(st, "단추")
jr = add("보내기 단추 옮겨줘", "보내기 단추 옮기기", status="running")
st.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,?,?,?)", (t, "job", jr, time.time()))
w._show_early(jr, st.job(jr), WORK1)
card = dispatch.thread_public(st, dispatch.thread(st, t))
check("스레드 카드는 하는 중이고, 먼저 나온 결과가 함께 온다", card["phase"] == "run" and card["sub"] == dispatch.EARLY_NOW["check"] and card["early"]["state"] == "check"
      and card["early"]["result"].startswith("보내기 단추를") and card["early"]["job"] == jr, card)
w._early_mark(jr, "fix")
card = dispatch.thread_public(st, dispatch.thread(st, t))
check("고치는 중이면 카드도 바뀐다", card["early"]["state"] == "fix" and card["sub"] == dispatch.EARLY_NOW["fix"], card)
w._early_mark(jr, None)
card = dispatch.thread_public(st, dispatch.thread(st, t))
check("표시를 지우면 예전 모양 그대로", "early" not in card and card["phase"] == "run", card)

print("3. 확인하다가 plop 이 다시 켜졌을 때")
jk = add("버그 고쳐줘", "버그 고치기", status="running")
st.update_job(jk, session_id="fa-s1", engine="fa", started=time.time() - 100)
w._show_early(jk, st.job(jk), WORK1)
jf = add("버그 고쳐줘", "버그 고치기 둘", status="running")
st.update_job(jf, session_id="fa-s1", engine="fa", started=time.time() - 100)
w._show_early(jf, st.job(jf), WORK1)
w._early_mark(jf, "fix")
st._recover()
rk = json.loads(st.job(jk)["report"])
check("확인하던 일은 결과를 두고 줄에 선다", st.job(jk)["status"] == "queued" and rk["early"] == "again" and st.job(jk)["result_text"], rk)
check("고치던 일은 예전처럼 이어서 시킨다", json.loads(st.job(jf)["report"])["early"] == "fix" and st.job(jf)["followup"] == store.RECOVER_AGAIN)
A = FEng("fa", "Gemini", [])
V = FEng("claude", "Claude", [V_OK], typ="claude_code")
V.isolated_verify = True
j = run_job(jk, A, V)
check("일을 다시 시키지 않고 확인만 이어 한다", j["status"] == "done" and not A.calls and len(V.calls) == 1 and j["summary"].startswith("보내기 단추를"), [A.calls, j["summary"], j["error"]])
check("이어 하기 말이 남지 않는다", j["followup"] is None and '"early"' not in j["report"])
A = FEng("fa", "Gemini", [WORK2])
V = FEng("claude", "Claude", [V_OK], typ="claude_code")
V.isolated_verify = True
j = run_job(jf, A, V)
check("고치던 일은 AI 가 이어서 한다", j["status"] == "done" and len(A.calls) == 1 and j["summary"].startswith("단추가 잘리던"), [A.calls, j["summary"]])
jo = add("버그 고쳐줘", "버그 고치기 셋", status="running")
st.update_job(jo, session_id="fa-s1", engine="fa", started=time.time() - 100)
w._show_early(jo, st.job(jo), WORK1)
st._recover()
B = FEng("fb", "Codex", [WORK2])
j = run_job(jo, B, None)
check("다른 AI 가 맡게 됐으면 예전처럼 처음부터 넘긴다", j["status"] == "done" and len(B.calls) == 1 and j["summary"].startswith("단추가 잘리던"), [B.calls, j["summary"]])

print("4. 미션으로 나눈 큰 일")
pid = add("앱 고쳐줘", "앱 고치기", status="running")
st.update_job(pid, quiet=True, kind="project")
mid = add("앱 고쳐줘", "앱 고치기", kind="mission", parent=pid)
st.update_job(mid, quiet=True, status="done", result_text=WORK1, summary="옮겼어요", engine="fa", path="drafts/안내.html")
rid = add("앱 고쳐줘", "다른 AI 의 검토", kind="review", parent=pid, after=[mid])
w._project_step(pid)
p = st.job(pid)
check("다른 AI 의 검토를 기다리는 동안 큰 일의 결과가 먼저 보인다", p["status"] == "running" and dispatch.early_of(p) == "check" and p["summary"].startswith("보내기 단추를") and p["path"] == "drafts/안내.html", dict(p))
st.update_job(rid, quiet=True, status="done", engine="fb", result_text="판정: 고칠 것 있음\n고칠 것:\n1. 단추 폭이 넓어요.\n요약: 고칠 것이 있어요")
w._project_step(pid)
p = st.job(pid)
check("고칠 것이 나오면 '고치는 중'", dispatch.early_of(p) == "fix" and st.job(mid)["status"] == "queued", [p["report"], st.job(mid)["status"]])
st.update_job(mid, quiet=True, status="done", result_text=WORK2, followup=None)
w._project_step(pid)
p = st.job(pid)
check("다 고치면 마지막 결과로 끝난다", p["status"] == "done" and '"early"' not in (p["report"] or "") and p["summary"].startswith("단추가 잘리던"), dict(p))

print("5. 끄기와 안 보이는 때")
config.save({"result_first": False})
jx = add("버그 고쳐줘", "버그 고치기", status="running")
w._show_early(jx, st.job(jx), WORK1)
check("설정 result_first=false 면 예전처럼 확인까지 끝난 뒤에", not st.job(jx)["summary"] and not st.job(jx)["report"])
config.save({"result_first": True})
w._show_early(jx, st.job(jx), "You've hit your usage limit. Try again later.")
check("한도·오류 글은 결과로 먼저 보이지 않는다", not st.job(jx)["summary"] and not st.job(jx)["report"])
en = json.load(open(os.path.join(PLOP, "locales", "en.json"), encoding="utf-8"))["strings"]
check("새 화면 말에 영어가 있다", all(v in en for v in dispatch.EARLY_NOW.values()))
print("\n%d 통과, %d 실패" % (check.n, len(check.bad)))
sys.exit(1 if check.bad else 0)
