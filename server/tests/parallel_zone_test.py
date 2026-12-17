#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-334 시험: 플롭 고치기 일은 고칠 곳이 겹칠 때만 기다리고, 같은 data 에 서버는 하나만 켜지며,
하는 중인 일이 바깥에서 '기다림'으로 바뀌어도 바로잡고, 다시 켜 달라는 부탁이 하던 일을 끊지 않는다.
python3 tests/parallel_zone_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ["HUB_FIXWS"] = "0"   # 12-03 부터 고치기 일은 사본에서 고쳐 구역을 안 본다. 이 시험은 사본을 끈 때(fix_workspace=false)의 구역 나누기를 본다 (사본 쪽은 fix_parallel_1203_test)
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


# ---------------------------------------------------------------- 1. 단위: 구역 어림과 겹침 판정
print("1. 단위: 고칠 곳 어림 · 겹침 · 동시 개수 · 다시 켜기 보호")
tmp_u = os.path.realpath(tempfile.mkdtemp(prefix="hub334u-"))
os.makedirs(tmp_u + "/data")
os.environ["HUB_DATA"] = tmp_u + "/data"
os.environ["HUB_CONFIG"] = tmp_u + "/data/config.json"
json.dump({"parallel": 10, "ram_gate": False, "engines": {"gemini": {"type": "agy"}}}, open(tmp_u + "/data/config.json", "w"))

import config, store, worker  # noqa: E402
config.reload()
hold0 = worker.APP_HOLD
worker.APP_HOLD = tmp_u + "/hold"   # 앱 원본을 직접 고치지 않는 때(지금)처럼
open(worker.APP_HOLD, "w").close()
Z = worker.fix_zones
check("물방울 일은 물방울 구역만", Z("물방울 떨림 애니메이션 없애기") == ("plop:web:drop",), Z("물방울 떨림 애니메이션 없애기"))
check("목록과 대화창을 함께 건드리면 두 구역", set(Z("맨 아래 목록 대화창 잘림 고치기")) == {"plop:web:list", "plop:web:talk"})
check("화면 낱말만 있으면 화면 전체", Z("버튼 색 고치기") == ("plop:web",))
check("서버 일은 서버 구역", Z("동시 실행 다시 시작") == ("plop:server",))
check("어림이 안 되면 플롭 전체를 잡는다", Z("이상한 것 고치기") == ("plop",))
worker.APP_HOLD = tmp_u + "/no-hold"
check("앱 원본을 직접 고치는 때는 화면 일이 앱 구역도 잡는다", "plop:app" in Z("버튼 색 고치기") and "plop:app" not in Z("서버 알림 고치기"))
worker.APP_HOLD = tmp_u + "/hold"
C = worker.zones_clash
check("다른 화면 구역끼리는 안 겹친다", not C(("plop:web:drop",), ("plop:web:talk", "plop:server")))
check("같은 구역은 겹친다", C(("plop:web:drop", "plop:web:list"), ("plop:web:list",)))
check("화면 전체는 화면의 작은 구역과 겹친다", C(("plop:web",), ("plop:web:set",)) and C(("plop:web:set",), ("plop:web",)))
check("플롭 전체는 무엇과도 겹친다", C(("plop",), ("plop:server",)) and C(("plop:web:job",), ("plop",)))
check("화면 전체와 서버는 안 겹친다", not C(("plop:web",), ("plop:server",)))
check("다른 프로젝트 코드와는 안 겹친다", not C(("plop",), ("code:shop",)))

w = worker.Worker(store.Store(tmp_u + "/data/hub.db"), "http://127.0.0.1:1")
fixj = {"id": 1, "title": "물방울 떨림 없애기", "raw": "물방울 떨리는 것 없애 줘", "body": "[플롭 고치기] 물방울", "need": "code"}
check("플롭 고치기 일의 구역은 제목과 원문으로 어림한다", w._code_scope(fixj) == ("plop:web:drop",), w._code_scope(fixj))
check("플롭 고치기여도 고민·조사는 구역을 잡지 않는다", w._code_scope(dict(fixj, need="think")) is None)
check("처음에는 새 일을 막지 않는다", not w.draining())
w.restarting = time.time()
check("다시 켜라고 시킨 직후에는 새 일을 꺼내지 않는다", w.draining())
w.restarting = time.time() - 61
check("1분이 지나도 안 꺼졌으면 다시 일을 꺼낸다", not w.draining())
w.request_restart()
check("바깥에서 다시 켜 달라고 하면 새 일을 멈추고 기다린다", w.draining() and w.restart_wanted == -1)
w.restart_wanted = None

# 줄에서 꺼내는 순서 (엔진은 돌리지 않고 꺼내기만 본다)
config.get().update(fix_parallel=3)  # 이전 설정이 남아 있어도 독립적인 수정을 막지 않는다.
st = w.store
threads = {}
w._slot = lambda jid: None
w._job_thread = lambda j: threads.get(j["id"])


def addq(title, thread=None):
    jid = st.add_job(0, title, title, "c", [], status="queued", body="[플롭 고치기] " + title, need="code")
    threads[jid] = thread
    return jid


def finish(jid):
    w.active.pop(jid, None)
    st.update_job(jid, status="done")


def look(*ids):
    w._dispatch()
    return [(st.job(i)["status"], w.wait_reasons.get(i)) for i in ids]


a, b, c = addq("물방울 떨림 없애기"), addq("물방울 목록 굴절 바꾸기"), addq("목록 스크롤 고치기")
got = look(a, b, c)
check("겹치는 앞 일(물방울)이 도는 동안 둘째는 기다리고, 겹치지 않는 셋째(목록)는 먼저 나간다",
      [g[0] for g in got] == ["running", "queued", "running"] and "plop 고치는" in (got[1][1] or ""), got)
finish(c)
w.passed_since[b] = time.time() - 16 * 60   # 둘째가 16분째 밀렸다
d = addq("목록 글자 고치기")
got = look(b, d)
check("오래(15분) 밀린 일은 구역을 맡아, 같은 곳을 고칠 뒤 일이 더는 앞지르지 못한다",
      [g[0] for g in got] == ["queued", "queued"] and "plop 고치는" in (got[1][1] or ""), got)
finish(a)
got = look(b, d)
check("앞 일이 끝나면 밀렸던 일이 먼저 나간다", [g[0] for g in got] == ["running", "queued"], got)
e, f, g_ = addq("물방울 색 고치기", thread=7), addq("대화창 잘림 고치기", thread=7), addq("대화창 입력 고치기", thread=8)
got = look(e, f, g_)
check("같은 스레드의 앞 일이 못 나갔으면 뒤 일은 겹치지 않아도 앞지르지 않는다",
      [x[0] for x in got] == ["queued", "queued", "running"] and "같은 스레드" in (got[1][1] or ""), got)
for i in (b, d, e, f, g_):
    finish(i)
w.passed_since.clear()
many = [addq(t) for t in ("물방울 고치기", "대화창 고치기", "서버 알림 고치기", "설정 창 고치기")]
got = look(*many)
check("직접 고칠 때도 네 구역이 다르면 모두 시작한다", all(x == ("running", None) for x in got), got)
for i in many:
    finish(i)

# 사본에서는 같은 구역도 함께 시작하지만 대화 순서와 전체 자리 제한은 지킨다.
os.environ["HUB_FIXWS"] = "1"
config.get().update(parallel=5)
many = [addq("물방울 고치기", thread=t) for t in (1, 2, 3, 4, 1, 5, 6)]
got = look(*many)
check("서로 다른 대화의 사본 다섯 개가 같은 구역에서 시작한다",
      [x[0] for x in got] == ["running"] * 4 + ["queued", "running", "queued"], got)
check("같은 대화는 앞 일을 기다리고 나머지는 전체 자리를 기다린다",
      "같은 스레드" in got[4][1] and got[6][1] == "앞의 일이 끝나면 시작", got)
finish(many[0])
got = look(many[4], many[6])
check("앞 대화가 끝나면 다음 수정이 자리를 이어받는다", [x[0] for x in got] == ["running", "queued"], got)
for i in many[1:]:
    finish(i)
worker.APP_HOLD = tmp_u + "/no-hold"
many = [addq(t) for t in ("물방울 고치기", "설정 창 고치기", "서버 알림 고치기")]
got = look(*many)
check("앱 원본을 함께 쓸 때만 기다리고 서버 일은 진행한다",
      [x[0] for x in got] == ["running", "queued", "running"] and "plop 고치는" in got[1][1], got)
for i in many:
    finish(i)
os.environ["HUB_FIXWS"] = "0"

lk = store.lock_server(tmp_u + "/data")
check("서버 자리를 잡는다", lk is not None)
check("잡혀 있으면 두 번째는 못 잡는다", store.lock_server(tmp_u + "/data") is None and store.server_alive(tmp_u + "/data"))
lk.close()
check("놓으면 다시 잡을 수 있다", not store.server_alive(tmp_u + "/data"))
worker.APP_HOLD = hold0

# ---------------------------------------------------------------- 2. 통합: 실제 서버 + 가짜 Gemini
print("2. 통합: 겹치지 않는 플롭 고치기는 동시에, 서버는 하나만, 하는 중은 하는 중으로")
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub334s-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
agy_bin = "%s/agy" % tmp
with open(agy_bin, "w") as f:
    f.write('#!%s\nimport os, subprocess, sys, time\n'
            'pr = next((x for x in sys.argv[1:] if x.startswith("--print=")), "")\n'
            'if "천천히" in pr and ("[맡은 일]" in pr or "[이어서 시키는 말]" in pr):\n'
            '    time.sleep(float(os.environ.get("FAKE_SLOW", "4")))\n'
            'sys.exit(subprocess.call([sys.executable, %r] + sys.argv[1:]))\n' % (sys.executable, HERE + "/fake_agy.py"))
os.chmod(agy_bin, 0o755)
json.dump({
    "owner": {"name": "시험 사용자", "about": "시험"},
    "engines": {"gemini": {"type": "agy", "bin": agy_bin, "work_via": "print", "warm": False}},
    "roles": {"plan": ["gemini"], "talk": ["gemini"], "work": ["gemini"]},
    "route": {"missions": "off", "council": "off"},
    "parallel": 10, "ram_gate": False, "self_restart": False,
    "app_src": tmp + "/hub-ios",   # tests1-1210 앱 원본 자리를 시험 안에 (진짜처럼 .install-hold: 화면 일이 앱 빌드 자리를 잡지 않음)
}, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
os.makedirs(tmp + "/hub-ios", exist_ok=True)
open(tmp + "/hub-ios/.install-hold", "w").close()
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT),
           HUB_CLAUDE=tmp + "/none", HUB_AGY=agy_bin, HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/cards-test.json",
           HUB_RAM_GATE="0", HUB_SELF_RESTART="0", HUB_PROBE="0", FAKE_SLOW="9", FAKE_PLAN_DELAY="0.1", PYTHONDONTWRITEBYTECODE="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_CONFIG", None)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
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


def db_exec(sql, args=()):
    con = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    try:
        con.execute(sql, args)
        con.commit()
    finally:
        con.close()


def db_one(sql, args=()):
    con = sqlite3.connect(tmp + "/data/hub.db", timeout=10)
    try:
        return con.execute(sql, args).fetchone()[0]
    finally:
        con.close()


def fix_jobs(titles):
    """플롭 고치기 일을 제목대로 줄에 세운다 (서로 다른 스레드)."""
    ids = [call("/capture", {"text": "천천히 모임 자료 %d 정리하기" % (i + int(time.time() * 10) % 100000), "mode": "task"})[1]["parts"][0]["id"]
           for i in range(len(titles))]
    assert wait_for(lambda: all(job(i)["status"] == "queued" for i in ids)), "줄에 서지 않음"
    for i, t in zip(ids, titles):
        db_exec("UPDATE jobs SET title=?, raw=?, body=?, topic='플롭', need='code' WHERE id=?", (t, t, "[플롭 고치기] " + t, i))
    return ids


def statuses(ids):
    return [(job(i)["status"], job(i).get("wait_why")) for i in ids]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/srv.err", "w"))
srv.stdout.readline()
try:
    # 2a. 줄 선 순서: 물방울 / 물방울+목록 / 대화창 / 서버 / 설정 / 목록
    call("/worker", {"action": "pause"})
    drop, droplist, talk, server_j, sett, lst = ids = fix_jobs([
        "천천히 물방울 떨림 없애기", "천천히 물방울 목록 굴절 바꾸기", "천천히 대화창 잘림 고치기",
        "천천히 서버 알림 고치기", "천천히 설정 창 고치기", "천천히 목록 스크롤 고치기"])
    call("/worker", {"action": "resume"})
    got = wait_for(lambda: [job(i)["status"] for i in ids] == ["running", "queued"] + ["running"] * 4 and statuses(ids), 15)
    check("서로 겹치지 않는 다섯 구역이 동시에 돈다", bool(got), statuses(ids))
    check("앞 일과 같은 곳(물방울)을 고칠 일은 기다린다", "plop 고치는" in (got[1][1] or ""), got)

    # 2b. 서버가 켜져 있는 data 를 다른 프로그램이 열어도 하는 중인 일을 되돌리지 않는다
    check("서버가 켜져 있음을 안다", store.server_alive(tmp + "/data"))
    other = store.Store(tmp + "/data/hub.db")
    other.db.close()
    check("다른 프로그램이 기록을 열어도 하는 중인 일은 그대로 하는 중", job(drop)["status"] == "running"
          and "서버가 다시 켜져서" not in (db_one("SELECT notes FROM jobs WHERE id=?", (drop,)) or ""), job(drop))

    # 2c. 같은 data 로 두 번째 서버는 켜지지 않는다
    second = subprocess.run([sys.executable, HUB + "/server.py"], env=env, capture_output=True, timeout=20)
    check("같은 data 로 켠 두 번째 서버는 바로 끝난다", second.returncode != 0 and "이미 있어서" in second.stderr.decode("utf-8", "replace"),
          second.stderr.decode("utf-8", "replace")[-300:])
    check("두 번째 서버가 포트 기록을 덮지 않는다", open(tmp + "/data/port").read().strip() == str(PORT))
    check("두 번째 서버가 하던 일을 건드리지 않는다", job(drop)["status"] == "running" and job(talk)["status"] == "running", statuses(ids))

    # 2d. 하는 중인 일의 상태가 바깥에서 '기다림'으로 바뀌어도 일꾼이 바로잡는다
    db_exec("UPDATE jobs SET status='queued', step=1, followup=? WHERE id=?", (store.RECOVER_AGAIN, drop))
    back = wait_for(lambda: job(drop)["status"] == "running" and job(drop), 8)
    check("하는 중인 일이 '기다림'으로 바뀌면 하는 중으로 되돌린다", bool(back), job(drop))
    check("되돌릴 때 '이어서 해' 말도 지운다", db_one("SELECT followup FROM jobs WHERE id=?", (drop,)) is None)

    # 2e. 다시 켜 달라는 바깥 부탁: 하던 일은 끝까지 하고, 그동안 새 일은 기다린다
    st, r = call("/worker", {"action": "restart"})
    check("다시 켜 달라는 부탁을 받는다", st == 200 and r.get("restart") == "pending", r)
    check("기다리는 일에 '다시 켠 뒤 시작' 이 보인다", wait_for(lambda: "다시 켠 뒤" in (job(droplist).get("wait_why") or ""), 8), statuses(ids))
    check("하던 일 다섯은 끊기지 않고 끝난다", wait_for(lambda: all(job(i)["status"] == "done" for i in (drop, talk, server_j, sett, lst)), 30), statuses(ids))
    started = (drop, talk, server_j, sett, lst)
    check("끊겨서 이어 한 기록이 없다", not any("이어서" in (db_one("SELECT notes FROM jobs WHERE id=?", (i,)) or "") for i in started))
    check("한 일에 엔진은 한 번씩만 돌았다(두 번 돌지 않음)", all(db_one("SELECT COUNT(*) FROM runs WHERE job_id=? AND kind IN ('work','followup')", (i,)) == 1 for i in started))
    # 시험 서버는 스스로 다시 켜지 않는다(self_restart 꺼짐): 하던 일이 끝나면 기다리던 일이 나간다
    check("나머지 일도 차례로 끝난다", wait_for(lambda: all(job(i)["status"] == "done" for i in ids), 60), statuses(ids))
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()

check("서버가 꺼지면 자리가 풀린다", wait_for(lambda: not store.server_alive(tmp + "/data"), 5))
print("\n모두 통과 (%d개)" % ok_n)
