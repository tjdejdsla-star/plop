#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""relocate-1203 엉뚱한 자리에 보낸 부탁도 맞는 곳으로 옮겨 처리하기. 가짜 Claude(tests/fake_relocate.py). python3 tests/relocate_test.py
- 끝난 일이 있는 줄에서 그 결과와 대상이 다른 부탁: 그 일에 이어 붙이지 않고 맞는 프로젝트의 줄로, 보낸 줄엔 "'앱' 쪽으로 옮겨 처리해요".
- 섞인 답(물음 답 + [따로] 맡길 일), 통째로 [따로], 플롭 고치기가 아닌 결과에 온 [플롭 피드백]도 같다.
- 그 결과에 이어 하는 말은 예전처럼 그 일에 이어서(알림 없음).
- 줄 안에서 바로 맡긴 일도 나누는 AI 가 다른 프로젝트로 보면 옮기고 알린다."""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hubreloc-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0", FAKE_SLOW="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 2, "sian": {"auto": False},
               "quick": False, "dispatch": {"sweep_sec": 2, "oneoff": "keep"},
               "talk_warm": False}, f)   # tests-1210 가짜는 표준 입력을 끝까지 읽어서 켜 둔 Claude(talkfast)를 못 흉내 낸다. 기다리다 한 번 더 부르면 안내가 두 번 찍혔다
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nprintf "%%s\\n----\\n" "$*" >> "%s/args.log"\ntee -a "%s/args.log" | "%s" "%s/fake_relocate.py" "$@"\n' % (tmp, tmp, sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:2500])
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def q(sql, args=()):
    c = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args).fetchall()]
    except sqlite3.OperationalError:
        return []
    finally:
        c.close()


def job(jid):
    r = q("SELECT * FROM jobs WHERE id=?", (jid,))
    return r[0] if r else {}


def thread_of(jid):
    r = q("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (jid,))
    return r[0]["thread"] if r else None


def proj_of(tid):
    r = q("SELECT project FROM threads WHERE id=?", (tid,))
    return r[0]["project"] if r else None


def max_job():
    return (q("SELECT MAX(id) m FROM jobs") or [{"m": 0}])[0]["m"] or 0


def notes_in(tid):
    return [r for r in q("SELECT t.id, t.text, t.extra FROM talk t JOIN thread_items i ON i.kind='talk' AND i.ref=t.id "
                         "WHERE i.thread=? AND t.extra LIKE '%relocated%' ORDER BY t.id", (tid,))]


def talk_done(rid):
    return wait_for(lambda: (q("SELECT done FROM talk WHERE id=?", (rid,)) or [{"done": 0}])[0]["done"])


def new_jobs_after(n0):
    return [r["id"] for r in q("SELECT id FROM jobs WHERE id>? ORDER BY id", (n0,))]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 식물 프로젝트에 끝난 일 하나")
    c, d = call("/capture", {"text": "주제=식물 물주기 알림 만들기", "mode": "task"})
    A = d["parts"][0]["id"]
    check("끝남", wait_for(lambda: job(A).get("status") == "done", 60), job(A))
    tA = wait_for(lambda: thread_of(A))
    check("식물 줄", tA and proj_of(tA) == "식물", q("SELECT * FROM threads"))
    finishedA = job(A)["finished"]

    print("2. 그 줄에서 대상이 다른 부탁(대화 AI 가 [따로])")
    open(tmp + "/args.log", "w").close()
    n0 = max_job()
    c, d = call("/capture", {"text": "따로시험 앱 설정 화면이 이상해 고쳐줘", "thread": tA})
    check("대화로 받음, 그 결과를 맥락으로", c == 200 and d.get("about", {}).get("job") == A and d.get("talk"), d)
    talk_done(d["talk"]["reply_id"])
    log = open(tmp + "/args.log", encoding="utf-8").read()
    check("대화 AI 지시에 [따로] 안내가 한 번(%d)" % log.count("`[일로 넘김] [따로]` 를 쓴다"), log.count("`[일로 넘김] [따로]` 를 쓴다") == 1 and log.count("이 줄의 대상과 같은지") == 0, [l for l in log.split("\n") if "따로" in l][:6])
    nj = wait_for(lambda: new_jobs_after(n0))
    check("새 일이 생김(그 일에 이어 붙이지 않음)", nj and len(nj) == 1, nj)
    N = nj[0]
    check("앞 일은 다시 돌지 않음", job(A)["status"] == "done" and not job(A).get("followup") and job(A)["finished"] == finishedA, job(A))
    check("새 일 원문에 [따로] 가 남지 않음", "[따로]" not in (job(N).get("raw") or "") and "앱 설정 화면" in job(N)["raw"], job(N))
    tN = wait_for(lambda: thread_of(N) if job(N).get("topic") == "앱" else None)
    check("새 일은 앱 프로젝트의 다른 줄로", tN and tN != tA and proj_of(tN) == "앱", [job(N), tN])
    nt = wait_for(lambda: notes_in(tA))
    check("보낸 줄에 '앱' 쪽으로 옮겨 처리한다는 한 줄", nt and nt[0]["text"] == "이 부탁은 '앱' 쪽으로 옮겨 처리해요."
          and json.loads(nt[0]["extra"])["relocated"]["thread"] == tN, nt)
    check("쪽지·앞 결과 이어받기를 붙이지 않음", not q("SELECT 1 FROM kv WHERE k=?", ("carry:%d" % N,)) and
          "결과를 놓고 하던 대화" not in json.dumps(q("SELECT * FROM notes WHERE job_id=?", (N,)) if q("SELECT name FROM sqlite_master WHERE name='notes'") else [], ensure_ascii=False))
    time.sleep(3)
    check("알림은 한 번만", len(notes_in(tA)) == 1, notes_in(tA))

    print("3. 섞인 답: 물음은 답하고 다른 대상의 일은 옮김")
    n0 = max_job()
    c, d = call("/capture", {"text": "섞어따로 물주기 몇 시야? 그리고 앱 아이콘도 바꿔줘", "thread": tA})
    talk_done(d["talk"]["reply_id"])
    rep = q("SELECT text FROM talk WHERE id=?", (d["talk"]["reply_id"],))[0]["text"]
    check("답은 대화에, [따로] 는 안 보임", "아침 8시" in rep and "[따로]" not in rep and "[일로 넘김]" not in rep, rep)
    nj = wait_for(lambda: new_jobs_after(n0))
    check("새 일 하나, 앞 일은 그대로", nj and len(nj) == 1 and job(A)["status"] == "done" and job(A)["finished"] == finishedA, [nj, job(A)])
    M = nj[0]
    check("앱 쪽 줄로, 보낸 줄에 알림", wait_for(lambda: thread_of(M) and proj_of(thread_of(M)) == "앱" and len(notes_in(tA)) == 2), [job(M), notes_in(tA)])

    print("4. 통째로 [따로]: 보낸 말 그대로 새 일")
    n0 = max_job()
    c, d = call("/capture", {"text": "통째따로 주제=앱 앱 알림 소리 바꿔줘", "thread": tA})
    talk_done(d["talk"]["reply_id"])
    nj = wait_for(lambda: new_jobs_after(n0))
    check("새 일, 앞 일 그대로", nj and job(A)["finished"] == finishedA and "알림 소리" in job(nj[0])["raw"], [nj, job(A)])
    check("앱 쪽으로", wait_for(lambda: thread_of(nj[0]) and proj_of(thread_of(nj[0])) == "앱"))

    print("5. 플롭 고치기가 아닌 결과에 온 [플롭 피드백]: 그 일을 플롭 고치기로 만들지 않고 따로")
    n0 = max_job()
    c, d = call("/capture", {"text": "zfb 이것 좀 봐줘", "thread": tA})
    check("대화로 받음", d.get("talk"), d)
    talk_done(d["talk"]["reply_id"])
    nj = wait_for(lambda: new_jobs_after(n0))
    check("새 일이 생김", nj and len(nj) == 1, nj)
    check("식물 일은 플롭 고치기로 바뀌지 않음", not str(job(A).get("body") or "").startswith("[플롭 고치기]") and job(A)["finished"] == finishedA, job(A))
    check("새 일이 플롭 고치기", str(job(nj[0]).get("body") or "").startswith("[플롭 고치기]"), job(nj[0]))
    check("새 일은 식물 줄이 아님", wait_for(lambda: thread_of(nj[0]) and thread_of(nj[0]) != tA), thread_of(nj[0]))

    n0 = max_job()
    c, d = call("/capture", {"text": "zfbwhole 저거 좀 봐줘", "thread": tA})
    talk_done(d["talk"]["reply_id"])
    nj = wait_for(lambda: new_jobs_after(n0))
    check("통째 [플롭 피드백]도 따로 새 일(플롭 고치기), 식물 일은 그대로", nj and str(job(nj[0]).get("body") or "").startswith("[플롭 고치기]")
          and not str(job(A).get("body") or "").startswith("[플롭 고치기]") and job(A)["finished"] == finishedA, [nj, job(A)])

    print("5-2. 규칙이 바로 플롭 고치기로 본 말도 나누는 AI 가 플롭으로 보면 식물 줄에서 옮김")
    n0 = max_job()
    c, d = call("/capture", {"text": "주제=플롭 대화창 글씨가 작아", "thread": tA})
    nj = wait_for(lambda: new_jobs_after(n0))
    check("새 일(플롭 고치기)", nj and str(job(nj[0]).get("body") or "").startswith("[플롭 고치기]"), [d, nj and job(nj[0])])
    check("식물 줄이 아닌 플롭 줄로", wait_for(lambda: thread_of(nj[0]) and thread_of(nj[0]) != tA and proj_of(thread_of(nj[0])) == "플롭"), [job(nj[0]), thread_of(nj[0])])
    check("보낸 줄에 '플롭' 쪽 알림", wait_for(lambda: any("'플롭' 쪽으로" in r["text"] for r in notes_in(tA))), notes_in(tA))

    print("6. 그 결과에 이어 하는 말은 예전처럼 이어서(알림 없음)")
    wait_for(lambda: job(A)["status"] == "done", 30)
    n0 = max_job()
    before = len(notes_in(tA))
    c, d = call("/capture", {"text": "이어시험 물주기 시간을 9시로 바꿔줘", "thread": tA})
    talk_done(d["talk"]["reply_id"])
    check("새 일 없이 그 일이 다시 돎", wait_for(lambda: job(A)["finished"] != finishedA or job(A)["status"] in ("queued", "running")) and not new_jobs_after(n0), [job(A), new_jobs_after(n0)])
    time.sleep(2)
    check("옮김 알림 없음", len(notes_in(tA)) == before)

    print("7. 줄 안에서 바로 맡긴 일도 다른 프로젝트면 옮기고 알림")
    wait_for(lambda: job(A)["status"] == "done", 60)
    call("/worker", {"action": "pause"})
    c, d = call("/capture", {"text": "주제=식물 분갈이 계획 세우기", "mode": "task"})
    B = d["parts"][0]["id"]
    tB = wait_for(lambda: thread_of(B) if job(B).get("status") == "queued" else None)
    check("식물 줄에 기다림", tB and proj_of(tB) == "식물" and tB != tA, [tB, tA])
    c, d = call("/capture", {"text": "주제=앱 앱 첫 화면 글씨 키우기", "mode": "task", "thread": tB})
    K = d["parts"][0]["id"]
    check("처음엔 보낸 줄에 묶임", d.get("thread") == tB, d)
    tK = wait_for(lambda: (lambda t: t if t and t != tB else None)(thread_of(K)))
    check("나누는 AI 가 앱으로 보자 앱 쪽 줄로", tK and proj_of(tK) == "앱", [job(K), tK])
    nt = wait_for(lambda: notes_in(tB))
    check("보낸 줄에 알림 한 줄", nt and "'앱' 쪽으로 옮겨" in nt[0]["text"], nt)
    c, d = call("/threads/%d" % tB)
    rl = [i for i in d["items"] if i["kind"] == "talk" and i.get("relocated")]
    check("알림 한 줄에 옮겨 간 줄·프로젝트·일(relocated, to_thread, to_project)", rl and rl[0]["to_thread"] == tK and rl[0]["to_project"] == "앱"
          and rl[0]["relocated"]["job"] == K and rl[0]["relocated"]["thread"] == tK, rl)
    check("보낸 줄 화면에 알림이 보이고 옮긴 일 카드엔 간 곳(elsewhere)", c == 200 and any("옮겨 처리" in str(i.get("text")) for i in d["items"] if i["kind"] == "talk")
          and all((i.get("elsewhere") or {}).get("thread") == tK for i in d["items"] if i["kind"] == "job" and i.get("id") == K), d)
    c, d = call("/capture", {"text": "주제=식물 거름 주기 일정", "mode": "task", "thread": tB})
    S = d["parts"][0]["id"]
    wait_for(lambda: job(S).get("status") == "queued")
    time.sleep(1)
    check("같은 프로젝트 일은 그 줄에 그대로, 알림 없음", thread_of(S) == tB and len(notes_in(tB)) == 1, [thread_of(S), notes_in(tB)])
    call("/worker", {"action": "resume"})
finally:
    srv.terminate()
    srv.wait(5)
print("\n%d개 통과" % ok_n)
