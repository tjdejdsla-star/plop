#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-330 시험: 뒤에 들어온 부탁도 급한 정도·앞뒤 관계에 따라 줄 순서를 알아서 바꾸고(나누는 AI 의 order), 바꾼 까닭을 일 기록에 남긴다.
그리고 나누는 사이에 앞 일 조각에 합쳐진 뒤 요청이 그 조각과 함께 사라지지 않는다.  python3 tests/order_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="huborder-")
os.makedirs(tmp + "/unit")
os.environ.update(HUB_DATA=tmp + "/unit", HUB_WORK_DIR=tmp, HUB_SELF_RESTART="0")
sys.path.insert(0, HUB)
import store, worker, dispatch as D  # noqa: E402
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:1500])
        raise SystemExit(1)
    ok_n += 1


# ---------------------------------------------------------------- 1) 줄 옮기기만 따로 (서버 없이)
st = store.Store(tmp + "/unit/t.db")
D.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:1")


def add(title, **kw):
    return st.add_job(None, title, title, "작업실", [], status="queued", body=title, **kw)


def line():
    return [r["id"] for r in st.q("SELECT id FROM jobs WHERE status IN ('planning','queued') ORDER BY pos")]


def notes(jid):
    return " / ".join(n["t"] for n in st.job(jid)["notes"])


a, b, c, d = add("가"), add("나"), add("다"), add("라")
check("급한 일은 줄 앞으로", w._reorder(d, "first", "오늘 4시 회의 전에 필요해서") and line() == [d, a, b, c], line())
check("바꾼 까닭이 일 기록에 남는다", "줄 순서를 바꿨어요" in notes(d) and "오늘 4시 회의 전에 필요해서" in notes(d), notes(d))
check("먼저 끝나야 하는 일은 그 일 바로 앞으로", w._reorder(c, b, "나 가 이 결과를 써서") and line() == [d, a, c, b], line())
check("어느 일 앞인지 기록에 적힌다", "「나」보다 먼저" in notes(c), notes(c))
check("급하지 않은 일은 줄 뒤로", w._reorder(d, "last", "") and line() == [a, c, b, d], line())
n_notes = len(st.job(a)["notes"])
check("이미 그 자리면 옮기지 않고 기록도 없다", not w._reorder(a, "first", "x") and len(st.job(a)["notes"]) == n_notes)
check("줄에 없는 일 앞으로는 옮기지 않는다", not w._reorder(d, 99999, "x") and line() == [a, c, b, d])
st.update_job(b, quiet=True, status="running")
check("하는 중인 일은 옮기지 않는다", not w._reorder(b, "first", "x") and line() == [a, c, d])

# 같은 스레드(줄)의 일끼리는 순서를 뒤집지 않는다: 뒤 일이 앞 결과를 이어받기 때문
t = D.new_thread(st, "통신문", "회사 일")
D.attach(st, "job", c, t)
D.attach(st, "job", d, t)
check("같은 스레드의 앞 일은 앞지르지 않는다", not w._reorder(d, "first", "x") and line() == [a, c, d], line())
f, e = add("바"), add("마")
D.attach(st, "job", e, t)
check("같은 스레드 앞 일 바로 뒤까지만 당긴다", w._reorder(e, "first", "x") and line() == [a, c, d, e, f], line())
check("다른 스레드 일은 그대로 앞으로 온다", w._reorder(f, "first", "x") and line() == [f, a, c, d, e], line())
check("같은 스레드의 뒤 일 뒤로는 미루지 않는다", not w._reorder(c, "last", "x") and line() == [f, a, c, d, e], line())
check("같은 스레드라도 짚은 그 일보다 먼저 하라면 그 앞에 선다", w._reorder(e, c, "다 가 이 결과를 써서") and line() == [f, a, e, c, d], line())

# 미션으로 나뉜 일은 딸린 미션이 함께 움직인다
p = st.add_job(None, "큰 일", "큰 일", "작업실", [], body="큰 일")
st.update_job(p, quiet=True, kind="project")
m1 = st.add_job(None, "미션1", "미션1", "작업실", [], body="m", kind="mission", parent=p)
m2 = st.add_job(None, "미션2", "미션2", "작업실", [], body="m", kind="mission", parent=p)
check("미션으로 나뉜 일은 미션들이 함께 앞으로", w._reorder(p, "first", "급해서") and line()[:3] == [p, m1, m2], line())
g = add("사")
check("미션으로 나뉜 일 앞에 세우면 그 첫 미션 앞", w._reorder(g, p, "먼저 필요해서") and line()[:4] == [g, p, m1, m2], line())

# ---------------------------------------------------------------- 2) 받은 글에서부터 (가짜 AI 가 order 를 적어 준다)
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(tmp + "/Work")
with open(tmp + "/claude", "w") as fh:
    fh.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as err:
        return err.code, json.loads(err.read() or b"{}")


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def tasks(text):
    code, got = call("/capture", {"text": text, "mode": "task"})
    assert code == 200 and got["parts"], got
    return [x["id"] for x in got["parts"]]


def queued(text):
    jid = tasks(text)[0]
    assert wait_for(lambda: job(jid)["status"] in ("queued", "canceled")), job(jid)
    return jid


def waiting():   # 서버가 쓰는 기록에서 기다리는 줄을 앞에서부터 읽는다 (읽기만)
    db = sqlite3.connect("file:%s/data/hub.db?mode=ro" % tmp, uri=True)
    try:
        return [r[0] for r in db.execute("SELECT id FROM jobs WHERE status='queued' AND parent IS NULL ORDER BY pos")]
    finally:
        db.close()


def jnotes(jid):
    return " / ".join(str(n.get("t")) for n in (job(jid).get("notes") or []))


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    call("/worker", {"action": "pause"})
    a, b, c = queued("가정통신문 초안 쓰기"), queued("수업 자료 목록 만들기"), queued("활동지 표 만들기")
    check("들어온 순서대로 줄을 선다", waiting() == [a, b, c], waiting())
    d = queued("순서=first 내일 아침 통신문 고치기")
    check("나중에 들어온 급한 일이 줄 맨 앞에 선다", waiting() == [d, a, b, c], waiting())
    check("바꾼 까닭이 그 일 기록에 남는다", "줄 순서를 바꿨어요" in jnotes(d) and "시험에서 정한 까닭" in jnotes(d), job(d))
    e = queued("순서=%d 표에 넣을 자료 모으기" % c)
    check("앞 일이 써야 하는 일은 그 일 바로 앞에 선다", waiting() == [d, a, b, e, c], waiting())
    f = queued("학급 안내문 쓰기")
    check("보통 일은 맨 뒤에 서고 기록도 없다", waiting()[-1] == f and "줄 순서" not in jnotes(f), job(f))
    g = queued("순서=99999 없는 번호 앞에 서기")
    check("없는 번호는 무시하고 맨 뒤에 선다", waiting()[-1] == g and "줄 순서" not in jnotes(g), job(g))
    h = queued("같은일=%d 순서=first 그 일부터 해줘" % c)
    check("'그 일부터' 는 새 일을 만들지 않고 앞 일에 합친다", job(h)["status"] == "canceled" and "#%d" % c in (job(h)["error"] or ""), job(h))
    check("합쳐진 앞 일이 줄 맨 앞으로 온다", wait_for(lambda: waiting()[0] == c) and "줄 순서를 바꿨어요" in jnotes(c), [waiting(), job(c)])
    i = queued("같은일=%d 순서=last 그건 천천히 해도 돼" % d)
    check("천천히 해도 되는 앞 일은 줄 맨 뒤로 간다", job(i)["status"] == "canceled" and wait_for(lambda: waiting()[-1] == d), waiting())

    # 나누는 사이에 합쳐진 뒤 요청: 규칙으로는 둘로 나뉜 글을 AI 가 하나로 합치면서 뒤 조각을 치워도, 거기 붙은 뒤 요청은 남는 일로 옮겨진다
    p1, p2 = tasks("보관함 화면 고쳐줘. 안내문 새로 써줘 나누기늦게=4")
    k = tasks("앞일=%d 제안 기능도 넣어줘" % p2)[0]
    jk = wait_for(lambda: (lambda j: j if j["status"] == "canceled" else None)(job(k)), 10)
    check("나누는 중인 앞 일 조각에 뒤 요청이 합쳐진다", jk and "#%d" % p2 in (jk["error"] or ""), job(k))
    check("그 조각은 AI 가 하나로 합치며 치운다", wait_for(lambda: job(p2)["status"] == "canceled" and job(p1)["status"] == "queued", 20), [job(p1), job(p2)])
    check("치워진 조각에 붙었던 뒤 요청이 남는 일로 옮겨진다", "제안 기능도 넣어줘" in job(p1)["body"] and "[뒤에 들어온 요청으로 바뀐 점" in job(p1)["body"], job(p1))
    print("모두 통과 (%d)" % ok_n)
finally:
    srv.terminate()
    srv.wait(timeout=10)
