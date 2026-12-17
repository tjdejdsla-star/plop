#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-313 시험: Claude 한도가 차도 다른 AI 는 동시에 돌고, 같은 스레드·같은 코드 고치기만 순서를 지킨다.
python3 tests/parallel_thread_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)

ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False)[:1200] if not isinstance(show, str) else show[:1200])
        raise SystemExit(1)
    ok_n += 1


# ---------------------------------------------------------------- 1. 단위 시험 (한도 분리 · 재시작 쿨다운 · 충돌 구역)
print("1. 단위 검증: Claude 한도 분리와 충돌 판정")
tmp_u = os.path.realpath(tempfile.mkdtemp(prefix="hub313u-"))
os.makedirs(tmp_u + "/data")
os.environ["HUB_DATA"] = tmp_u + "/data"
os.environ["HUB_CONFIG"] = tmp_u + "/data/config.json"
json.dump({
    "parallel": 10,
    "engines": {
        "claude": {"type": "claude_code"},
        "gemini": {"type": "agy"},
        "local": {"type": "openai"},
    },
}, open(tmp_u + "/data/config.json", "w"), ensure_ascii=False)

import config, dispatch, engines, store, worker  # noqa: E402
config.reload()
st = store.Store(tmp_u + "/data/hub.db")
dispatch.ensure(st)
now = time.time()
st.set("limit_week", {"pct": 100, "status": "rejected", "reset": now + 3600, "seen": now})

w = worker.Worker(st, "http://127.0.0.1:1")
check("Claude 주간 100% 여도 전체 parallel() 은 10 을 유지한다", w.parallel() == 10, w.parallel())
check("Claude 엔진 자체 상한만 1 로 줄어든다", w._cap(engines.get("claude")) == 1, w._cap(engines.get("claude")))
check("Gemini 엔진 상한은 10 을 유지한다", w._cap(engines.get("gemini")) == 10, w._cap(engines.get("gemini")))
check("서버 재시작 시 이미 소진된 Claude 는 바로 cool 에 등록된다", w.cool.get("claude", 0) > now, w.cool)

# 충돌 구역 판정
j_fix_code = {"id": 1, "body": "[플롭 고치기] 버튼 고쳐 줘", "need": "code", "topic": "플롭"}
j_fix_think = {"id": 2, "body": "[플롭 고치기] 구조 고민해 줘", "need": "think", "topic": "플롭"}
j_shop_code = {"id": 3, "body": "SHOP 색 고치기", "need": "code", "topic": "SHOP"}
j_shop_write = {"id": 4, "body": "SHOP 안내문 쓰기", "need": "write", "topic": "SHOP"}
j_school = {"id": 5, "body": "오늘 할 일 확인", "need": "files", "topic": "회사 업무"}
j_mission = {"id": 6, "body": "[플롭 고치기] 하위 미션", "need": "code", "topic": "플롭", "parent": 99, "kind": "mission"}

check("플롭 코드 수정 일은 플롭 구역으로 묶인다 (plopfix-334: 어림이 안 되면 전체)", w._code_scope(j_fix_code) == ("plop",))
check("플롭 프로젝트여도 생각·검토(think)는 코드 잠금이 없다", w._code_scope(j_fix_think) is None)
check("다른 프로젝트 코드 수정은 해당 프로젝트 구역으로 나뉜다", w._code_scope(j_shop_code) == ("code:shop",))
check("글쓰기·파일 확인은 코드 잠금이 없다", w._code_scope(j_shop_write) is None and w._code_scope(j_school) is None)
check("하위 미션은 코드 잠금 대신 after 로 관리한다", w._code_scope(j_mission) is None)


# ---------------------------------------------------------------- 2. 통합 시험 (실제 서버 + 가짜 Claude/Gemini)
print("2. 통합 검증: Claude 한도 100% 상태에서 Gemini 동시 실행 + 충돌 직렬화")
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub313s-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")


def shim(name, script):
    p = "%s/%s" % (tmp, name)
    with open(p, "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod(p, 0o755)
    return p


claude_bin = shim("claude", "fake_claude.py")
agy_bin = "%s/agy" % tmp
with open(agy_bin, "w") as f:
    f.write('#!%s\nimport os, subprocess, sys, time\n'
            'pr = next((x for x in sys.argv[1:] if x.startswith("--print=")), "")\n'
            'if "천천히" in pr and ("[맡은 일]" in pr or "[이어서 시키는 말]" in pr):\n'
            '    time.sleep(float(os.environ.get("FAKE_SLOW", "4")))\n'
            'sys.exit(subprocess.call([sys.executable, %r] + sys.argv[1:]))\n' % (sys.executable, HERE + "/fake_agy.py"))
os.chmod(agy_bin, 0o755)

cfg = {
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {
        "claude": {"type": "claude_code", "bin": claude_bin},
        "gemini": {"type": "agy", "bin": agy_bin, "work_via": "print", "warm": False},
    },
    "roles": {"plan": ["gemini"], "talk": ["gemini"], "work": ["claude", "gemini"]},
    "route": {"missions": "off", "council": "off"},
    "parallel": 10,
    "ram_gate": False,
    "self_restart": False,
    "app_src": tmp + "/hub-ios",   # tests1-1210 앱 원본 자리를 시험 안에(.install-hold 없음: 플롭 고치기 둘이 앱 자리에서 겹친다). 진짜 hub-ios 의 .install-hold 유무로 갈리던 것
}
json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)

# 서버 시작 전에 Claude 주간 한도 100%(rejected) 를 DB 에 심어 둔다
pre_db = store.Store(tmp + "/data/hub.db")
pre_db.set("limit_week", {"pct": 100, "status": "rejected", "reset": time.time() + 7200, "seen": time.time()})
pre_db.db.close()

env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT),
           HUB_CLAUDE=claude_bin, HUB_AGY=agy_bin, HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/cards-test.json",
           HUB_RAM_GATE="0", HUB_SELF_RESTART="0", HUB_PROBE="0",
           FAKE_SLOW="4", FAKE_PLAN_DELAY="0.1", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_CONFIG", None)


def call(path, body=None, raw=False):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            b = r.read()
            return r.status, (b.decode("utf-8") if raw else json.loads(b))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.15)
    return None


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def state():
    return call("/state")[1]


import sqlite3  # noqa: E402


def db_exec(sql, args=()):
    con = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    try:
        cur = con.execute(sql, args)
        con.commit()
        return cur.lastrowid
    finally:
        con.close()


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/srv.err", "w"))
srv.stdout.readline()
try:
    # 2a. 서로 다른 스레드 3개: Claude 주간 100% 여도 Gemini 로 3개가 동시에 돈다!
    call("/worker", {"action": "pause"})
    a = call("/capture", {"text": "천천히 모임 자료 가 정리하기", "mode": "task"})[1]["parts"][0]["id"]
    b = call("/capture", {"text": "천천히 모임 자료 나 정리하기", "mode": "task"})[1]["parts"][0]["id"]
    c = call("/capture", {"text": "천천히 모임 자료 다 정리하기", "mode": "task"})[1]["parts"][0]["id"]
    check("세 일이 모두 줄에 선다", wait_for(lambda: all(job(i)["status"] == "queued" for i in (a, b, c))))
    call("/worker", {"action": "resume"})
    both3 = wait_for(lambda: [job(i)["status"] for i in (a, b, c)].count("running") == 3, 15)
    check("Claude 주간 100% 여도 서로 다른 스레드 3개가 Gemini 로 동시에 돈다", bool(both3), [job(i)["status"] for i in (a, b, c)])
    check("세 일 모두 끝난다", wait_for(lambda: all(job(i)["status"] == "done" for i in (a, b, c)), 30))

    # 2b. 같은 스레드 2개(T1) + 다른 스레드 1개(T2) → 같은 스레드는 순서대로, 다른 스레드는 동시에!
    call("/worker", {"action": "pause"})
    t1_a = call("/capture", {"text": "천천히 회의록 초안 쓰기", "mode": "task"})[1]["parts"][0]["id"]
    t1_b = call("/capture", {"text": "천천히 회의록 표 추가하기", "mode": "task"})[1]["parts"][0]["id"]
    t2_a = call("/capture", {"text": "천천히 학급 공지 초안 쓰기", "mode": "task"})[1]["parts"][0]["id"]
    check("스레드 시험 3개가 줄에 선다", wait_for(lambda: all(job(i)["status"] == "queued" for i in (t1_a, t1_b, t2_a))))
    # t1_a 와 t1_b 를 같은 스레드에 묶어 둔다
    con = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    tid1 = con.execute("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", (t1_a,)).fetchone()[0]
    con.execute("UPDATE thread_items SET thread=? WHERE kind='job' AND ref=?", (tid1, t1_b))
    con.commit()
    con.close()
    call("/worker", {"action": "resume"})

    def thread_split():
        sa, sb, sc = job(t1_a), job(t1_b), job(t2_a)
        if sa["status"] == "running" and sc["status"] == "running" and sb["status"] == "queued":
            return sa, sb, sc
        return None
    got = wait_for(thread_split, 15)
    check("다른 스레드(t2_a)는 함께 돌고, 같은 스레드 뒤 일(t1_b)은 기다린다", got is not None,
          [(job(i)["status"], job(i).get("wait_why")) for i in (t1_a, t1_b, t2_a)])
    check("같은 스레드 대기 까닭이 화면 데이터에 실린다", got and "같은 스레드" in (got[1].get("wait_why") or ""), got[1] if got else None)
    check("앞 일이 끝나면 같은 스레드 뒤 일도 이어서 끝난다", wait_for(lambda: all(job(i)["status"] == "done" for i in (t1_a, t1_b, t2_a)), 35))

    # 2c. 플롭 코드 고치기 2개 + 플롭 검토(think) 1개 + 다른 프로젝트 코드(SHOP) 1개
    call("/worker", {"action": "pause"})
    f1 = call("/capture", {"text": "천천히 need=code 플롭 단추 고치기", "mode": "task"})[1]["parts"][0]["id"]
    f2 = call("/capture", {"text": "천천히 need=code 플롭 색깔 고치기", "mode": "task"})[1]["parts"][0]["id"]
    ft = call("/capture", {"text": "천천히 need=think 플롭 구조 고민하기", "mode": "task"})[1]["parts"][0]["id"]
    sc = call("/capture", {"text": "천천히 need=code SHOP 목록 고치기", "mode": "task"})[1]["parts"][0]["id"]
    check("충돌 시험 4개가 줄에 선다", wait_for(lambda: all(job(i)["status"] == "queued" for i in (f1, f2, ft, sc))))
    # f1, f2, ft 는 플롭 고치기([플롭 고치기] 태그), sc 는 SHOP 프로젝트 코드로 지정
    db_exec("UPDATE jobs SET body='[플롭 고치기] ' || body, topic='플롭', need='code' WHERE id IN (?,?)", (f1, f2))
    db_exec("UPDATE jobs SET body='[플롭 고치기] ' || body, topic='플롭', need='think' WHERE id=?", (ft,))
    db_exec("UPDATE jobs SET topic='SHOP', need='code' WHERE id=?", (sc,))
    call("/worker", {"action": "resume"})

    def code_split():
        s1, s2, st_, ss = job(f1), job(f2), job(ft), job(sc)
        if s1["status"] == "running" and st_["status"] == "running" and ss["status"] == "running" and s2["status"] == "queued":
            return s1, s2, st_, ss
        return None
    got2 = wait_for(code_split, 15)
    check("플롭 코드 1개 + 플롭 검토(think) + SHOP 코드는 동시에 돌고, 둘째 플롭 코드(f2)만 기다린다", got2 is not None,
          [(job(i)["status"], job(i).get("wait_why")) for i in (f1, f2, ft, sc)])
    check("plop 코드 대기 까닭이 'plop 고치는 앞 일이 끝나면 시작' 으로 보인다",
          got2 and "plop 고치는" in (got2[1].get("wait_why") or ""), got2[1] if got2 else None)   # tests1-1210 낱말 바뀜
    check("/status.txt 에도 대기 까닭이 보인다", "plop 고치는" in call("/status.txt", raw=True)[1])
    check("네 일 모두 끝난다", wait_for(lambda: all(job(i)["status"] == "done" for i in (f1, f2, ft, sc)), 35))

    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
