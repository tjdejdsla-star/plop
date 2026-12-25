#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""jobctl-1211: 나눠 받기·되감기·잠시 멈추기·모두 멈추기·로그인 카드. 진짜 AI·바깥 없음. python3 tests/jobctl_1211_test.py"""
import json, os, sys, tempfile, threading, time
from _tools import check, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="jobctl-1211-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_LINK="0", PLOP_SITE_FETCH="0")
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import store, dispatch, jobctl, choice  # noqa: E402


st = store.Store(T + "/data/plop.db")
dispatch.ensure(st)


class FakeWorker:
    def __init__(self):
        self.lock = threading.Lock()
        self.active = {}
        self.canceled = []

    def cancel(self, jid):
        self.canceled.append(jid)
        st.update_job(jid, status="canceled")
        return True


W = FakeWorker()

print("1. 나눠 받기 (329)")
items = [{"kind": "talk", "at": float(i)} for i in range(10)]
xs, pg = jobctl.page(items)
check("칸 없으면 그대로", xs == items and pg is None)
xs, pg = jobctl.page(items, limit=3)
check("최근 3개", [x["at"] for x in xs] == [7.0, 8.0, 9.0] and pg["more"] and pg["oldest_at"] == 7.0, (xs, pg))
xs, pg = jobctl.page(items, limit=3, before=7.0)
check("그 앞 3개", [x["at"] for x in xs] == [4.0, 5.0, 6.0] and pg["more"], (xs, pg))
xs, pg = jobctl.page(items, limit=5, before=2.0)
check("끝이면 more false", [x["at"] for x in xs] == [0.0, 1.0] and not pg["more"], (xs, pg))

print("2. 되감기 (332)")
tid = dispatch.new_thread(st, "글꼴 고치기", "플롭")
now = time.time() - 100
m1 = st.add_talk("me", "글꼴 크게 해 줘")
dispatch.attach(st, "talk", m1, tid, at=now)
r1 = st.add_talk("hub", "크게 할게요")
dispatch.attach(st, "talk", r1, tid, at=now + 0.01)
j1 = st.add_job(None, "글꼴 크게", "글꼴 크게", "work", [], status="done")
dispatch.attach(st, "job", j1, tid, at=now + 1)
m2 = st.add_talk("me", "아니 굵게 해 줘")
dispatch.attach(st, "talk", m2, tid, at=now + 10)
j2 = st.add_job(None, "글꼴 굵게", "글꼴 굵게", "work", [], status="running")
dispatch.attach(st, "job", j2, tid, at=now + 11)
m3 = st.add_talk("me", "색도 바꿔")
dispatch.attach(st, "talk", m3, tid, at=now + 20)
res = jobctl.rewind(st, W, tid, talk=m2)
left = [(r["kind"], r["ref"]) for r in st.q("SELECT kind, ref FROM thread_items WHERE thread=? ORDER BY at", (tid,))]
check("그 말부터 셋을 옮김·그 말 글을 돌려줌", res["moved"] == 3 and res["old_thread"] and res["text"] == "아니 굵게 해 줘", res)
check("남은 것: 첫 말·대답·첫 일·되돌아옴 한 줄", left[:3] == [("talk", m1), ("talk", r1), ("job", j1)] and len(left) == 4, left)
check("도는 일은 멈춤", W.canceled == [j2] and res["stopped"] == [j2], res)
old = st.q("SELECT archived_at, title FROM threads WHERE id=?", (res["old_thread"],))[0]
check("옮긴 줄은 보관함", old["archived_at"] and old["title"].startswith("되돌리기 전"), dict(old))   # words4-1211
moved = [(r["kind"], r["ref"]) for r in st.q("SELECT kind, ref FROM thread_items WHERE thread=? ORDER BY at", (res["old_thread"],))]
check("옮긴 차례", moved == [("talk", m2), ("job", j2), ("talk", m3)], moved)
import onecard  # noqa: E402
check("거둔 말은 결과 카드 사이에 다시 나오지 않음", onecard._taken_back(st, "색도 바꿔", time.time()) and not onecard._taken_back(st, "글꼴 크게 해 줘", time.time())
      and not onecard._taken_back(st, "색도 바꿔", time.time() + 100))
try:
    jobctl.rewind(st, W, tid, talk=99999)
    check("없는 말은 거절", False)
except ValueError:
    check("없는 말은 거절", True)
r2 = jobctl.rewind(st, W, tid, job=j1)
check("뒤에 '되돌아옴' 한 줄만 있어도 옮김", r2["moved"] == 1, r2)

print("3. 멈추기와 이어서 하기 (354)")
os.environ.update(PLOP_WORK_DIR=T + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0")
os.makedirs(T + "/Work/drafts")
import engines, worker  # noqa: E402


class Run:
    """불리면 멈출 때까지 도는 가짜 AI. 두 번째부터는 바로 끝낸다."""
    detached = False

    def __init__(self, req):
        self.req, self.dead = req, threading.Event()
        calls.append(self)

    def kill(self):
        self.dead.set()

    def events(self):
        yield {"t": "session", "id": "s1"}
        if len(calls) == 1:
            self.dead.wait(10)
        yield {"t": "result", "ok": not self.dead.is_set(), "text": "했어요.\n요약: 했어요\n파일: 없음", "fail": "other" if self.dead.is_set() else None, "stderr": "", "usage": {"duration_ms": 1}}


calls = []
claude = engines.get("claude")
claude.available, claude.start = (lambda: True), Run


def boot(db):
    """새 plop. 같은 db 면 껐다 켠 것과 같다."""
    s = store.Store(T + "/data/%s.db" % db)
    w = worker.Worker(s, "http://127.0.0.1:1")
    w._verifier, w._load = (lambda j: (None, None)), (lambda *a, **k: None)
    dispatch.ensure(s)
    return s, w


def start(w, jid):
    w._dispatch()
    wait_for(lambda: calls and jid in w.active or w.store.job(jid)["status"] == "done", 5)


s2, w2 = boot("two")
j3 = s2.add_job(None, "보고서 고쳐 줘", "보고서", "work", [{"t": "하기", "s": "w"}], status="queued")
start(w2, j3)
wait_for(lambda: calls, 5)
r = jobctl.pause(s2, w2, j3)
wait_for(lambda: j3 not in w2.active, 5)
got = s2.job(j3)
check("멈추면 AI 를 끄고, 하던 대화와 함께 줄에 세워 둔다", r["paused"] and calls[0].dead.is_set() and got["status"] == "queued" and got["session_id"] == "s1" and jobctl.yours(got), [got["status"], got["hold"], got["session_id"]])
w2._dispatch()
time.sleep(0.1)
check("저절로 다시 시작하지 않는다", j3 not in w2.active and len(calls) == 1)
s2, w2 = boot("two")
w2._dispatch()
time.sleep(0.1)
check("plop 을 다시 켜도 멈춘 채다", j3 not in w2.active and jobctl.yours(s2.job(j3)) and len(calls) == 1)
check("왜 서 있는지 보인다", "이어서 하기" in w2.wait_reasons_map().get(j3, ""), w2.wait_reasons_map())
busy = s2.add_job(None, "다른 일", "다른 일", "work", [], status="running")
check("남은 일이 모두 멈춘 것일 때만 멈춤", jobctl.resting(s2, [j3]) and not jobctl.resting(s2, [j3, busy]) and not jobctl.resting(s2, []))
s2.update_job(busy, status="canceled")
t3 = dispatch.new_thread(s2, "멈춘 스레드")
t3 = t3["id"] if isinstance(t3, dict) else t3
dispatch.attach(s2, "job", j3, t3)
row = dispatch.thread_public(s2, dispatch.thread(s2, t3))
check("멈춘 스레드: phase 는 paused, state 글은 옛 앱이 아는 하는 중", (row["phase"], row["state"]) == ("paused", "하는 중"), (row["phase"], row["state"]))
r = jobctl.resume(s2, w2, j3)
start(w2, j3)
wait_for(lambda: s2.job(j3)["status"] == "done", 10)
check("이어서 하기를 누르면 같은 대화로 이어 끝낸다", not r["paused"] and s2.job(j3)["status"] == "done" and calls[1].req.resume == "s1" and "멈췄던 일" in calls[1].req.prompt, [s2.job(j3)["status"], s2.job(j3)["error"], calls[1].req.prompt[:200]])

calls.append(None)
j4 = s2.add_job(None, "기다리는 일", "기다림", "work", [{"t": "하기", "s": "w"}], status="queued")
jobctl.pause(s2, w2, j4)
w2._dispatch()
check("기다리는 일도 멈춰 둘 수 있다", j4 not in w2.active and jobctl.yours(s2.job(j4)))
r = jobctl.change(s2, w2, j4, "표로 만들어 줘")
start(w2, j4)
wait_for(lambda: s2.job(j4)["status"] == "done", 10)
told = [c.req.prompt for c in calls if c and c.req.job_id == j4]
check("멈춘 일에 말을 보내면 그 말대로 바로 이어 한다", "이어서" in r["say"] and s2.job(j4)["status"] == "done" and any("표로 만들어 줘" in x for x in told), [r, s2.job(j4)["status"], [x[:300] for x in told]])
try:
    jobctl.pause(s2, w2, j4)
    check("끝난 일은 멈출 수 없다", False)
except ValueError:
    check("끝난 일은 멈출 수 없다", True)
j5 = s2.add_job(None, "그만둘 일", "그만", "work", [{"t": "하기", "s": "w"}], status="queued")
jobctl.pause(s2, w2, j5)
w2.cancel(j5)
check("멈춘 일도 그만둘 수 있다", s2.job(j5)["status"] == "canceled" and not s2.job(j5)["hold"])
big = s2.add_job(None, "큰 일", "큰 일", "work", [], status="running", kind="project")
kids = [s2.add_job(None, "미션 %d" % i, "미션 %d" % i, "work", [{"t": "하기", "s": "w"}], status="queued", parent=big) for i in (1, 2)]
jobctl.pause(s2, w2, big)
check("큰 일을 멈추면 미션이 모두 멈춘다", all(jobctl.yours(s2.job(k)) for k in kids) and jobctl.resting(s2, [big]))
jobctl.resume(s2, w2, big)
check("이어서 하면 모두 다시 줄에 선다", not any(s2.job(k)["hold"] for k in kids))

print("4. 모두 멈추기 (361)")
st.add_job(None, "하는 일", "하는 일", "work", [], status="running")
st.add_job(None, "기다리는 일", "기다림", "work", [], status="queued")
info = jobctl.stopall_info(st)
check("하는 중·기다리는 수", info["running"] >= 1 and info["queued"] >= 1 and "그만두고" in info["say"], info)
W.canceled = []
r = jobctl.stop_all(st, W)
check("모두 그만두고 일꾼 멈춤", r["stopped"] == len(info["ids"]) and st.get("paused") is True, r)
check("다시 보면 없음", jobctl.stopall_info(st)["running"] == 0)

print("5. 로그인 카드 (336)")
j6 = st.add_job(None, "회사 사이트 글 올리기", "회사 글", "work", [], status="done")
n = jobctl.login_cards(st, j6, "다 했어요.\n로그인: https://example.com/login | 회사 홈페이지")
a = st.q("SELECT * FROM asks WHERE job_id=? ORDER BY id DESC", (j6,))
m = json.loads(a[0]["more"]) if a else {}
check("카드 한 장, 열 주소", n == 1 and m.get("login", {}).get("url") == "https://example.com/login" and "회사 홈페이지" in m.get("say", ""), m)
check("로그인 줄 없으면 카드 없음", jobctl.login_cards(st, j6, "로그인 페이지를 봤어요") == 0)
check("이상한 주소는 안 엶", not jobctl._open_on_mac("javascript:alert(1)") and not jobctl._open_on_mac("file:///etc/passwd"))
print("6. 프로젝트별 자주 쓰는 부탁 (513)")
import compose  # noqa: E402
compose.add_snippet(st, "배포 전에 시험 다 돌려 줘", "시험", "플롭")
compose.add_snippet(st, "오늘 한 일 정리해 줘", "정리")
compose.add_snippet(st, "식물 사진 정리해 줘", "사진", "가계북")
labels = [x["label"] for x in compose.slash(st, "", "플롭")["items"] if x["kind"] == "snippet"]
check("이 프로젝트 것 먼저·남의 것 안 보임", labels == ["시험", "정리"], labels)
labels = [x["label"] for x in compose.slash(st, "")["items"] if x["kind"] == "snippet"]
check("프로젝트 없으면 공통만", labels == ["정리"], labels)
compose.add_snippet(st, "배포 전에 시험 다 돌려 줘", "시험2", "가계북")
check("같은 글이라도 프로젝트가 다르면 따로", len([x for x in compose.snippets(st) if x["text"].startswith("배포")]) == 2)
print("통과 %d, 실패 0" % check.n)
