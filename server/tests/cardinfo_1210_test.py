#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""cardinfo-1210: 일 카드 쓴 양·어림, 끝난 카드 거두기, 도는 일 있는 줄 닫기 지킴, 분배 빈틈 둘.
임시 폴더와 가짜 엔진만 쓴다:  python3 tests/cardinfo_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time, types

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="cardinfo1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0", HUB_SELF_RESTART="0")
os.environ.pop("HUB_CARDS", None)
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True},
           "route": {"missions": "off", "council": "off", "pace": "off"}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import cardinfo, estimate, route, store, worker  # noqa: E402
from engines import base as ebase  # noqa: E402

D = T + "/data"
st = store.Store(D + "/hub.db")


class E:
    """route.rank·estimate 용 가짜 엔진"""
    def __init__(self, name, type_, label, auth="subscription", conf=None, models=None):
        self.name, self.type, self.label, self.auth, self.conf, self._m = name, type_, label, auth, conf or {}, models or []

    def models(self):
        return self._m

    def available(self):
        return True


ENG = {"claude": E("claude", "claude_code", "Claude", models=["opus", "sonnet"]),
       "claude_api": E("claude_api", "claude_code", "Claude API", auth="key", models=["opus", "sonnet"]),
       "gemini": E("gemini", "agy", "Gemini", models=["gemini-4-hydrogen-low", "gemini-4-neon-medium"])}
cardinfo._eng = lambda n: ENG.get(n or "claude")
estimate._eng = lambda n: ENG.get(n) if n else None
estimate.calib = lambda s, kind: {"k": 0.5 if kind == "five" else 0.1, "n": 9, "src": "measured"}

# ───────────────────────── 1. 쓴 양 한 줄
print("1. 쓴 양 한 줄")
u = cardinfo.summarize(st, 720, {"claude": 4.0})
check("구독 Claude: '12분 · 5시간 한도 약 2%', 셈 값($)은 글에 없음", u["text"] == "12분 · 5시간 한도 약 2%" and u["five"] == 2.0 and "$" not in u["text"], u)
u = cardinfo.summarize(st, 180, {"claude_api": 0.4})
check("종량제 열쇠: 실제 돈 '종량제 $0.40'", u["text"] == "3분 · 종량제 $0.40" and u["money"] == 0.4 and u.get("five") is None, u)
u = cardinfo.summarize(st, 300, {"gemini": 0.0})
check("한도를 알려 주지 않는 AI: 시간만", u["text"] == "5분" and u["who"] == ["Gemini"], u)
u = cardinfo.summarize(st, 30, {"claude": 0.5, "claude_api": 0.2})
check("섞이면 '한도 · 종량제 $'", u["text"] == "1분 안쪽 · 5시간 한도 1% 안쪽 · 종량제 $0.20", u)
check("시간 글: 1시간 5분", cardinfo.dur_text(3900) == "1시간 5분")

# ───────────────────────── 2. 끝난 카드: 결과마다 그 차례 몫, 지난 카드 거두기
print("2. 끝난 카드")
now = time.time()
j1 = st.add_job(None, "표 만들어 줘", "표 만들기", "작업실", [{"t": "일 하기", "s": "d"}], status="done")
st.x("INSERT INTO runs(job_id,kind,started,finished,cost,duration_ms,engine) VALUES(?,?,?,?,?,?,?)", (j1, "work", now - 4000, now - 3400, 2.0, 600000, "claude"))
st.x("INSERT INTO done(job_id,title,cat,at,summary) VALUES(?,?,?,?,?)", (j1, "표 만들기", "작업실", now - 3390, "첫 결과"))
st.x("INSERT INTO runs(job_id,kind,started,finished,cost,duration_ms,engine) VALUES(?,?,?,?,?,?,?)", (j1, "work", now - 600, now - 420, 0.3, 180000, "claude_api"))
st.x("INSERT INTO done(job_id,title,cat,at,summary) VALUES(?,?,?,?,?)", (j1, "표 만들기", "작업실", now - 410, "고친 결과"))
nx = [{"id": "build", "do": "follow", "label": "이대로 만들기", "primary": True, "place": "dock"},
      {"id": "open", "do": "open", "label": "열어 보기", "place": "dock"}, {"id": "redo", "do": "redo", "place": "row"}]
done = [{"id": j1, "title": "표 만들기", "next": [dict(b) for b in nx]}, {"id": j1, "title": "표 만들기", "next": [dict(b) for b in nx]}]
cardinfo.decorate_done(st, done)
check("새 결과: 그 차례 실행만(3분, 종량제 $0.30)", done[0]["used"]["text"] == "3분 · 종량제 $0.30", done[0].get("used"))
check("지난 결과: 첫 차례만(10분, 한도 약 1%)", done[1]["used"]["text"] == "10분 · 5시간 한도 약 1%", done[1].get("used"))
check("새 결과 카드는 거두지 않음", "closed" not in done[0] and len(done[0]["next"]) == 3)
check("지난 결과 카드: closed newer + 보기 단추만", done[1].get("closed", {}).get("why") == "newer" and [b["id"] for b in done[1]["next"]] == ["open"]
      and "primary" not in done[1]["next"][0], done[1])
st.x("UPDATE jobs SET status='queued', followup='더 고쳐 줘' WHERE id=?", (j1,))
done = [{"id": j1, "next": [dict(b) for b in nx]}]
cardinfo.decorate_done(st, done)
check("이어서 하는 중이면 마지막 카드도 closed again", done[0].get("closed") == {"why": "again", "text": "이어서 하는 중이에요"}, done)
st.x("UPDATE jobs SET status='done', followup=NULL WHERE id=?", (j1,))
check("끝난 결과의 쓴 양은 기억해 두고 다시 셈하지 않음", any(v and v.get("text") == "3분 · 종량제 $0.30" for v in cardinfo._cache.values()))

# 하는 중인 일
j2 = st.add_job(None, "글 다듬기", "글 다듬기", "작업실", [{"t": "일 하기", "s": "c"}], status="running")
st.x("UPDATE jobs SET started=?, engine='claude' WHERE id=?", (now - 125, j2))
cardinfo._meter_since = lambda jid, since: 1.0 if jid == j2 else None
jobs = [{"id": j2, "status": "running"}]
cardinfo.decorate_jobs(st, jobs)
check("하는 중: '지금까지 2분 · 5시간 한도 1% 안쪽'", jobs[0]["used"]["text"] == "지금까지 2분 · 5시간 한도 1% 안쪽" and jobs[0]["used"]["so_far"], jobs)

# ───────────────────────── 3. 어림: 종량제는 돈, 맡을 AI 가 정해지면 다시
print("3. 어림")
for i in range(4):
    jx = st.add_job(None, "코드 %d" % i, "코드 %d" % i, "작업실", [], status="done")
    st.x("UPDATE jobs SET engine='claude', need='code', size='light', finished=? WHERE id=?", (now - 100, jx))
    st.x("INSERT INTO runs(job_id,kind,started,finished,cost,duration_ms,engine) VALUES(?,?,?,?,?,?,?)", (jx, "work", now - 400, now - 100, 1.0 + i * 0.2, 300000, "claude"))
estimate.forget()
lim, note = estimate._limit(st, (0.5, 1.0, 1.5), "claude_api")
check("종량제 열쇠 어림은 한도가 아니라 '종량제 $0.50~1.50'", lim == {"money": {"min": 0.5, "max": 1.5}, "text": "종량제 $0.50~1.50"} and note is None, (lim, note))
j3 = st.add_job(None, "코드 고치기", "코드 고치기", "작업실", [], status="queued")
st.x("UPDATE jobs SET need='code', size='light', pick=? WHERE id=?", (json.dumps({"engine": "claude_api"}), j3))
est = estimate.for_job(st, st.job(j3))
check("기록이 적은 열쇠 AI 도 같은 Claude Code 기록으로 돈 어림", est.get("limit", {}).get("money") and "종량제 $" in est["text"], est)
check("종량제 어림엔 남은 5시간 한도 견주기를 하지 않음(오류 없음)", "over" not in est)
fw = types.SimpleNamespace(store=st)
st.update_job(j3, quiet=True, est=json.dumps({"asked": 77, "text": "옛 어림"}, ensure_ascii=False))
st.x("UPDATE jobs SET pick=?, followup='이것도' WHERE id=?", (json.dumps({"engine": "claude"}), j3))
got = estimate.refresh(fw, j3)
check("다시 어림: 맡을 AI(구독 Claude) 기준 한도 %, 물은 기록은 지킴", got and "5시간 한도" in got["text"] and got["asked"] == 77 and got["basis"].startswith("이어서 시킨 차례예요"), got)

# ───────────────────────── 4. 줄 닫기 지킴
print("4. 줄 닫기 지킴")
import dispatch, trash  # noqa: E402
try:
    dispatch.ensure(st)
except Exception:
    pass
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(id INTEGER PRIMARY KEY AUTOINCREMENT, thread INTEGER, kind TEXT, ref INTEGER, at REAL)")
trash.ensure(st)
cardinfo.ensure(st)


def thread(title, *jids):
    tid = st.x("INSERT INTO threads(project,title,state,created,updated) VALUES(?,?,?,?,?)", ("plop", title, "open", now, now))
    tid = tid if isinstance(tid, int) else st.q("SELECT MAX(id) m FROM threads")[0]["m"]
    for jid in jids:
        st.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,?,?,?)", (tid, "job", jid, now))
    return tid


jr = st.add_job(None, "도는 일", "도는 일", "작업실", [], status="running")
jw = st.add_job(None, "답 기다리는 일", "답 기다리는 일", "작업실", [], status="done")
jd = st.add_job(None, "끝난 일", "끝난 일", "작업실", [], status="done")
t_run, t_wait, t_done = thread("도는 줄", jr), thread("묻는 줄", jw), thread("끝난 줄", jd)
st.x("INSERT INTO asks(kind,title,what,status,blocking,job_id,created) VALUES(?,?,?,?,?,?,?)", ("perm", "허락", "파일 쓰기", "pending", 1, jw, now))
check("도는 줄: 도는 일 1", cardinfo.thread_busy(st, [t_run]) == ([jr], []))
check("묻는 줄: 답 기다림 1", cardinfo.thread_busy(st, [t_wait]) == ([], [jw]))
check("끝난 줄: 없음", cardinfo.thread_busy(st, [t_done]) == ([], []))


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class FW:
    def cancel(self, jid):
        st.x("UPDATE jobs SET status='canceled' WHERE id=?", (jid,))
        return True


routes = []
trash.install(st, FW(), routes, Bad)
srv = types.SimpleNamespace(STORE=st, ROUTES=routes, Bad=Bad, sys=sys, full_state=lambda: {"done": [], "jobs": []})
check("붙이기", cardinfo.install(srv))
R = {(r[0], r[1]): r[2] for r in srv.ROUTES}


class H:
    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b


def call(path, method, h, *g, qs=None):
    try:
        return 200, R[(path, method)](h, qs or {}, *g)
    except Bad as e:
        return e.code, e.msg


c, out = call(r"/threads/(\d+)/delete-info", "GET", H(), str(t_run))
check("닫기 전 정보: busy 1, can_close false, 까닭 한 줄", c == 200 and out["busy"] == 1 and out["can_close"] is False and "하는 일이 1개" in out["why"], out)
c, out = call(r"/threads/(\d+)/delete", "POST", H(), str(t_run))
check("도는 줄은 그냥 닫으면 409 + 까닭", c == 409 and "닫지 않았어요" in out and st.job(jr)["status"] == "running", (c, out))
c, out = call(r"/threads/(\d+)/delete", "POST", H(), str(t_wait))
check("답 기다리는 줄도 409", c == 409 and "기다리는 일이" in out, (c, out))
c, out = call(r"/threads/(\d+)/delete", "POST", H({"force": True}), str(t_run))
check("force 면 닫고 멈추고 까닭을 남김", c == 200 and out.get("ok") and out.get("why") == "하던 일 1개를 멈추고 닫았어요." and st.job(jr)["status"] == "canceled", out)
check("멈춘 일에 까닭 기록", any("줄을 닫아서 멈췄어요" in n["t"] for n in st.job(jr)["notes"]), st.job(jr)["notes"])
c, out = call(r"/trash", "GET", H())
check("지운 목록에 까닭", any(t["id"] == t_run and t.get("why") == "하던 일 1개를 멈추고 닫았어요." for t in out["threads"]), out)
c, out = call(r"/threads/(\d+)/delete", "POST", H(), str(t_done))
check("끝난 줄은 그대로 바로 닫힘(까닭 없음)", c == 200 and out.get("ok") and "why" not in out, out)
c, out = call(r"/threads/(\d+)/delete", "POST", H({"force": True, "why": "잘못 맡김"}), str(t_wait))
check("직접 적은 까닭을 그대로", c == 200 and out.get("why") == "잘못 맡김", out)
c, out = call(r"/threads/(\d+)/restore", "POST", H(), str(t_wait))
check("되살리면 까닭을 지움", st.q("SELECT deleted_why FROM threads WHERE id=?", (t_wait,))[0]["deleted_why"] is None, out)
import flow  # noqa: E402
ja = st.add_job(None, "앱 고칠 거리", "앱 고칠 거리", "작업실", [], status="done")
t_app = thread("앱 넣기 기다리는 줄", ja)
st.set(flow.APPFIX, {str(ja): {"file": "x.md", "at": now, "state": "wait"}})
c, out = call(r"/threads/(\d+)/delete", "POST", H(), str(t_app))
check("앱에 넣기를 기다리는 줄도 409(flow 하는 중)", c == 409 and "앱에 넣기" in out, (c, out))
st.set(flow.APPFIX, {})
jp = st.add_job(None, "프로젝트 일", "프로젝트 일", "작업실", [], status="queued")
thread("다른 줄", jp)
c, out = call(r"/projects/delete-info", "GET", H(), qs={"name": ["plop"]})
check("프로젝트 닫기 전 정보에도 busy", c == 200 and out.get("busy", 0) >= 1 and out["can_close"] is False, out)
c, out = call(r"/projects/delete", "POST", H({"name": "plop"}))
check("도는 일이 있는 프로젝트도 409", c == 409, (c, out))

# ───────────────────────── 5. 분배: 비슷한 가벼운 일은 Gemini 먼저
print("5. 분배 빈틈 1: 비슷한 가벼운 일")
C, G = ENG["claude"], ENG["gemini"]


def rank(need, level="normal", size="light", **more):
    r = route.request("x", role="work", need=need, size=size, level=level)
    r.update(more)
    order, pick = route.rank([(C, ""), (G, "")], r)
    return order[0][0].name, pick


who, p = rank("simple", "easy")
check("가벼운 일(simple) → Gemini 먼저", who == "gemini", p)
who, p = rank(None, "easy")
check("특별히 가릴 것 없는 쉬운 일 → Gemini, 까닭 한 줄", who == "gemini" and p["by"] == "alike" and "먼저 맡겼어요" in p["why"], p)
check("보통 코드 → Claude 그대로", rank("code")[0] == "claude")
check("작다고 본 보통 글쓰기 → Gemini 먼저", rank("write", "normal", "light")[0] == "gemini", rank("write", "normal", "light"))
check("크기를 모르는 보통 일 → 적힌 순서(Claude)", rank(None, "normal", None)[0] == "claude", rank(None, "normal", None))
check("보통 판단(think) → Claude 그대로(비슷해도 센 쪽)", rank("think")[0] == "claude", rank("think"))
check("어려운 일 → Gemini 먼저 아님", rank(None, "hard")[0] == "claude")
check("큰 일 → Gemini 먼저 아님", rank(None, "easy", "heavy")[0] == "claude")
check("손맛·위험이 있는 일 → Gemini 먼저 아님", rank(None, "easy", feel=True)[0] == "claude" and rank(None, "easy", risk=True)[0] == "claude")
G.conf = {"first_if_alike": False}
check("설정으로 끌 수 있음", rank(None, "easy")[0] == "claude")
G.conf = {}

# ───────────────────────── 6. 분배: 넘겨받은 표시를 이어 하기에도
print("6. 분배 빈틈 2: 넘겨받은 AI 표시")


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
    type = "claude_code"

    def __init__(self, name, label, auth="subscription"):
        self.name, self.label, self.auth, self.calls, self.conf = name, label, auth, [], {}

    def available(self):
        return True

    def models(self):
        return ["opus", "sonnet"]

    def where(self):
        return None

    def start(self, req):
        self.calls.append({"prompt": req.prompt, "resume": req.resume})
        res = {"ok": True, "text": "[단계 1]\n끝냈어요.\n요약: 고쳤어요\n바뀐 것: 없음\n파일: 없음", "fail": None, "stderr": "",
               "t": "result", "usage": {"duration_ms": 10, "cost": 0, "turns": 1}}
        return FRun([{"t": "session", "id": "%s-s%d" % (self.name, len(self.calls))}, res])


wk = worker.Worker(st, "http://127.0.0.1:1")
wk._limit_plan = lambda jid, j, c, p: (c, p)
A = FEng("claude_api", "Claude API", auth="key")
jf = st.add_job(None, "고쳐 줘", "고치기", "작업실", [{"t": "일 하기", "s": "d"}], status="queued")
st.x("UPDATE jobs SET engine='claude_api', session_id='claude_api-s0', followup='여기도 고쳐 줘', pick=? WHERE id=?",
     (json.dumps({"engine": "claude_api", "label": "Claude API", "by": "cool"}), jf))
wk._choose_job = lambda j, free=False: ([(A, "opus")], [(A, "opus")], route.fixed(A, "resume"))
with wk.lock:
    wk.active[jf] = {"live": True}
wk._run(jf)
with wk.lock:
    wk.active.pop(jf, None)
jj = st.job(jf)
check("한도로 넘겨받은 AI 가 이어 했어도 pick.fell 이 남음", jj["status"] == "done" and (jj.get("pick") or {}).get("fell") is True and jj["pick"]["by"] == "resume", jj.get("pick"))
check("그래서 다음 이어 하기에서도 넘겨받은 AI 로 봄", wk._fell_back(jj))
check("시작할 때 맡을 AI 기준으로 어림을 다시 적음", bool(jj.get("est")), jj.get("est"))
worker.engines.get = lambda n: ENG.get(n)
check("사람이 고르지 않았는데 종량제 AI 가 맡고 있으면 넘겨받은 것으로 봄",
      wk._fell_back({"engine": "claude_api", "pick": {"by": "resume"}}) and not wk._fell_back({"engine": "claude_api", "want": "claude_api", "pick": {"by": "resume"}}))
check("구독 Claude 가 제 차례로 이어 하는 일은 그대로 잇는다", not wk._fell_back({"engine": "claude", "pick": {"by": "resume"}}))

print("\n모두 통과 %d" % ok_n)
