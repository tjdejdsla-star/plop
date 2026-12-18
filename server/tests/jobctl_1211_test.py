#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""jobctl-1211: 나눠 받기·되감기·잠시 멈추기·모두 멈추기·로그인 카드. 진짜 AI·바깥 없음. python3 tests/jobctl_1211_test.py"""
import json, os, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="jobctl-1211-"))
os.makedirs(T + "/data")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, jobctl, choice  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:600])
        raise SystemExit(1)
    ok_n += 1


st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)


class FakeWorker:
    def __init__(self):
        self.lock = threading.Lock()
        self.active = {}
        self.canceled = []

    def cancel(self, jid):
        jobctl.release(jid)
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
try:
    jobctl.rewind(st, W, tid, talk=99999)
    check("없는 말은 거절", False)
except ValueError:
    check("없는 말은 거절", True)
r2 = jobctl.rewind(st, W, tid, job=j1)
check("뒤에 '되돌아옴' 한 줄만 있어도 옮김", r2["moved"] == 1, r2)

print("3. 잠시 멈추기 (354)")
p = subprocess.Popen(["sleep", "60"], start_new_session=True)
j3 = st.add_job(None, "오래 걸리는 일", "오래", "work", [], status="running")


class Run:
    pass


run = Run()
run.p = p
W.active[j3] = {"run": run}


def stat(pid):
    return subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()


r = jobctl.pause(st, W, j3)
time.sleep(0.3)
check("멈춤 → 프로세스 T", r["paused"] and stat(p.pid).startswith("T"), stat(p.pid))
s = {}
jobctl.ST["store"] = st
out = {}
check("state 에 paused_jobs", j3 in jobctl.PAUSED)
r = jobctl.resume(st, j3)
time.sleep(0.3)
check("이어 하기 → 프로세스 S", not r["paused"] and stat(p.pid).startswith("S"), stat(p.pid))
jobctl.pause(st, W, j3)
W.cancel(j3)
time.sleep(0.2)
check("멈춘 일 취소하면 먼저 깨움", j3 not in jobctl.PAUSED and stat(p.pid).startswith("S"), stat(p.pid))
p.kill()
j4 = st.add_job(None, "기다리는 일", "기다림", "work", [], status="queued")
try:
    jobctl.pause(st, W, j4)
    check("도는 일만 멈춤", False)
except ValueError:
    check("도는 일만 멈춤", True)


p2 = subprocess.Popen(["sleep", "60"], start_new_session=True)   # 12-18 보통 일은 파일로 띄운 실행(runlive): pid 는 run.live.pid 에만
j6 = st.add_job(None, "파일로 띄운 일", "파일", "work", [], status="running")
run2 = Run()
run2.p, run2.live = None, Run()
run2.live.pid = p2.pid
W.active[j6] = {"run": run2}
r = jobctl.pause(st, W, j6)
time.sleep(0.3)
check("파일로 띄운 실행도 멈춤 → T", r["paused"] and stat(p2.pid).startswith("T"), stat(p2.pid))
jobctl.resume(st, j6)
time.sleep(0.3)
check("파일로 띄운 실행 이어 하기 → S", stat(p2.pid).startswith("S"), stat(p2.pid))
p2.kill()


class RunSelf:
    pid = os.getpid()


j5 = st.add_job(None, "자기", "자기", "work", [], status="running")
W.active[j5] = {"run": RunSelf()}
try:
    jobctl.pause(st, W, j5)
    check("plop 자신 무리엔 안 보냄", False)
except ValueError:
    check("plop 자신 무리엔 안 보냄", True)

print("4. 모두 멈추기 (361)")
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
print("통과 %d, 실패 0" % ok_n)
