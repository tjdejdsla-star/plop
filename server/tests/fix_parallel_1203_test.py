#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-03 시험: 플롭 고치기 일은 각자 사본에서 동시에 고치고 끝나면 바뀐 줄만 합친다(겹치면 최신 위에 다시 얹기),
plop 이 다시 켜져도 돌던 AI 는 끊기지 않고 새 plop 이 이어받는다, 다시 켜기는 하던 일이 다 끝나기를 기다리지 않는다.
python3 tests/fix_parallel_1203_test.py   (시험용 사본 폴더에서 돈다. 진짜 plop 은 건드리지 않는다)"""
import json, os, shutil, signal, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier
from unittest.mock import patch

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
            print(json.dumps(show, ensure_ascii=False, default=str)[:1500] if not isinstance(show, str) else show[:1500])
        raise SystemExit(1)
    ok_n += 1


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.15)
    return None


T = os.path.realpath(tempfile.mkdtemp(prefix="plop1203-"))
os.environ["HUB_FIXWS_ROOT"] = T + "/ws-unit"
os.environ["HUB_DATA"] = T + "/udata"
os.environ["HUB_CONFIG"] = T + "/udata/config.json"
os.makedirs(T + "/udata")
json.dump({"parallel": 10, "ram_gate": False}, open(T + "/udata/config.json", "w"))
import config, fixws, runlive, store, worker  # noqa: E402
config.reload()

# ---------------------------------------------------------------- 1. 사본과 합치기
print("1. 사본에서 고치고 바뀐 줄만 합치기")
live = T + "/live"
os.makedirs(live + "/web")
os.makedirs(live + "/data")
open(live + "/a.py", "w").write("x = 1\ny = 2\nz = 3\n")
open(live + "/web/index.html", "w").write("".join("<p>%d</p>\n" % i for i in range(1, 21)))
open(live + "/data/hub.db", "w").write("기록")
open(live + "/a.py.bak-plopfix-9", "w").write("옛 사본")
w1, w2 = fixws.prepare(live, 1), fixws.prepare(live, 2)
check("사본을 뜬다(설정·기록 data 와 .bak 은 빼고)", os.path.exists(w1 + "/a.py") and not os.path.exists(w1 + "/data/hub.db")
      and not os.path.exists(w1 + "/a.py.bak-plopfix-9") and os.path.isdir(w1 + "/data"))
check("같은 일은 같은 사본을 다시 쓴다", fixws.prepare(live, 1) == w1)
open(w1 + "/a.py", "w").write("x = 10\ny = 2\nz = 3\n")
open(w2 + "/a.py", "w").write("x = 1\ny = 2\nz = 30\n")
open(w2 + "/web/new.css", "w").write("p{}\n")
r1 = fixws.merge(live, 1)
check("첫 일을 합친다", r1["ok"] and r1["files"] == ["a.py"] and r1["py"], r1)
check("합칠 때 옛 원본을 사본 상자 bak 에 두고 원본 옆엔 안 만든다", open(fixws.box(live, 1) + "/bak/a.py").read() == "x = 1\ny = 2\nz = 3\n" and not os.path.exists(live + "/a.py.bak-plopfix-1"))
r2 = fixws.merge(live, 2)
check("같은 파일의 다른 줄을 고친 둘째 일도 합친다(첫 일의 줄은 살림)", r2["ok"] and open(live + "/a.py").read() == "x = 10\ny = 2\nz = 30\n", r2)
check("새로 만든 파일도 넣는다", open(live + "/web/new.css").read() == "p{}\n" and "web/new.css" in r2["files"])
check("합친 기록(바뀐 줄)을 data/fixws 에 남긴다", "z = 30" in open(live + "/data/fixws/2.diff").read())

w3, w4 = fixws.prepare(live, 3), fixws.prepare(live, 4)
open(w3 + "/a.py", "w").write("x = 10\ny = '셋'\nz = 30\n")
open(w4 + "/a.py", "w").write("x = 10\ny = '넷'\nz = 30\n")
txt = open(w4 + "/web/index.html").read()
open(w4 + "/web/index.html", "w").write(txt.replace("<p>20</p>", "<p>스물</p>"))
check("셋째 일을 합친다", fixws.merge(live, 3)["ok"])
before = open(live + "/web/index.html").read()
r4 = fixws.merge(live, 4)
check("같은 줄을 다르게 고친 넷째 일은 겹침으로 보고 아무것도 넣지 않는다",
      not r4["ok"] and r4["conflicts"] == ["a.py"] and open(live + "/a.py").read().count("셋") == 1
      and open(live + "/web/index.html").read() == before, r4)
nw, diff = fixws.rebase(live, 4)
check("겹치면 최신 원본에서 새 사본을 뜨고, 앞서 바꾼 줄을 남긴다",
      "셋" in open(nw + "/a.py").read() and "'넷'" in open(diff).read() and os.path.isdir(fixws.box(live, 4) + "/prev/hub"))
txt = open(nw + "/a.py").read()
open(nw + "/a.py", "w").write(txt.replace("z = 30", "z = '넷'"))
r4 = fixws.merge(live, 4)
check("다시 얹은 것은 합쳐진다", r4["ok"] and "z = '넷'" in open(live + "/a.py").read() and "셋" in open(live + "/a.py").read(), [r4, open(live + "/a.py").read()])

w5 = fixws.prepare(live, 5)
open(w5 + "/a.py", "w").write("x = (\n")
good = open(live + "/a.py").read()
r5 = fixws.merge(live, 5)
check("합친 서버 코드가 문법이 깨지면 되돌린다", not r5["ok"] and r5["broken"] == ["a.py"] and open(live + "/a.py").read() == good, r5)
w6 = fixws.prepare(live, 6)
open(w6 + "/a.py.bak-plopfix-6", "w").write("AI 가 만든 사본")
r6 = fixws.merge(live, 6)
check("바뀐 것이 없으면(사본 안 .bak 은 셈하지 않음) 합칠 것도 없다", r6["ok"] and r6["files"] == [] and not r6["py"], r6)
fixws.drop(live, 6)
check("사본을 치운다", not os.path.exists(fixws.box(live, 6)))

# 모두 같은 기준에서 출발한다. 같은 줄을 바꾼 둘 중 한쪽만 충돌해야 한다.
shared = Path(live, "shared.txt")
shared.write_text("".join("base-%d\n" % x for x in range(50)))
edits = {11: 0, 12: 10, 13: 20, 14: 30, 15: 40, 16: 0}
ready = Barrier(len(edits), timeout=20)


def change(jid):
    path = Path(fixws.prepare(live, jid), shared.name)
    lines = path.read_text().splitlines(keepends=True)
    lines[edits[jid]] = "job-%d\n" % jid
    path.write_text("".join(lines))
    ready.wait()
    return jid, fixws.merge(live, jid)


with ThreadPoolExecutor(max_workers=len(edits)) as pool:
    merged = dict(pool.map(change, edits))
blocked = [i for i, result in merged.items() if not result["ok"]]
check("여섯 사본 중 같은 줄을 다르게 쓴 한 건만 보류한다",
      len(blocked) == 1 and blocked[0] in (11, 16) and merged[blocked[0]]["conflicts"] == [shared.name], merged)
rows = shared.read_text().splitlines()
check("나머지 다섯 건이 한 파일에 모두 남는다",
      all(rows[line] == "job-%d" % jid for jid, line in edits.items() if jid not in blocked), rows)

# ---------------------------------------------------------------- 2. 파일로 도는 실행과 이어받기
print("2. 파일로 도는 AI 를 이어받기")
rd = T + "/rdata"
os.makedirs(rd)
prog = T + "/prog.py"
open(prog, "w").write("import sys, time\nsys.stdin.read()\nfor i in range(6):\n    print('줄%d' % i, flush=True)\n    time.sleep(0.4)\n")
lv = runlive.spawn(rd, 7, [sys.executable, prog], "글", dict(os.environ), T)
first = []
for line in lv.lines():
    first.append(line)
    if len(first) == 2:
        break   # plop 이 꺼진 것처럼 읽다 만다
check("실행 중인 일은 이어받을 수 있다고 본다", 7 in runlive.adoptable(rd) and runlive.state(rd, 7)["done"] is False)
lv2 = runlive.attach(rd, 7)
got = [l.strip() for l in lv2.lines()]
check("이어받으면 처음부터 끝까지 다 읽는다", got == ["줄%d" % i for i in range(6)], got)
check("끝난 코드를 안다", lv2.returncode() == 0)
lv2.consumed()
check("다 읽은 실행은 다시 이어받지 않는다", runlive.attach(rd, 7) is None and 7 not in runlive.adoptable(rd))
lv3 = runlive.spawn(rd, 8, [sys.executable, "-c", "import time; time.sleep(30)"], "", dict(os.environ), T)
time.sleep(0.3)
meta = json.load(open(runlive.dir_for(rd, 8) + "/meta.json"))
check("시작 시각으로 같은 프로그램인지 확인한다", runlive.alive(meta) and not runlive.alive(dict(meta, lstart="Mon Jan  1 00:00:00 2001")))
lv3.kill()
check("멈추면 무리째 꺼진다", wait_for(lambda: not runlive.alive(meta), 5))
check("rc 없이 꺼진 실행은 이어받지 않는다", runlive.attach(rd, 8) is None)

# ---------------------------------------------------------------- 3. 다시 켜도 되는가
print("3. 다시 켜기는 하던 일이 끝나기를 기다리지 않는다")
w = worker.Worker(store.Store(T + "/udata/hub.db"), "http://127.0.0.1:1")


class R:
    def __init__(self, d):
        self.detached = d


w.restart_wanted, w.restart_since = -1, time.time() - 30
w.active = {1: {"live": True, "run": R(True)}, 2: {"live": True, "run": R(True)}}
check("하는 일이 모두 이어받을 수 있게 도는 중이면 바로 다시 켠다", w._restart_ok())
w.active[3] = {"live": False, "run": R(True)}
check("결과를 정리하는 중인 일이 있으면 기다린다", not w._restart_ok())
w.active[3] = {"live": True, "run": R(False)}
check("이어받을 수 없는 AI 가 도는 일이 있으면 기다린다", not w._restart_ok())
del w.active[3]
w.restart_since = time.time()
check("부탁 직후 몇 초는 다른 고치기 일과 한 번에 넣으려고 모은다", not w._restart_ok())
fixj = {"id": 11, "title": "물방울 고치기", "raw": "물방울", "body": "[플롭 고치기] 물방울", "need": "code"}
check("사본에서 고치는 일은 구역이 같아도 겹침으로 보지 않는다", w._clash_scope(fixj, ("plop:web:drop",)) is None)
check("앱 원본 빌드 자리는 그대로 겹침으로 본다", w._clash_scope(fixj, ("plop:web", "plop:app")) == ("plop:app",))
check("고민·조사만 하는 고치기 일은 사본을 뜨지 않는다", w._ws(dict(fixj, need="think")) is None)
with patch.object(fixws, "prepare", side_effect=OSError("시험용 사본 실패")), patch.object(w.store, "note"):
    try:
        w._ws(fixj)
    except OSError:
        check("사본 실패 시 원본에서 대신 실행하지 않는다", True)
    else:
        check("사본 실패 시 원본에서 대신 실행하지 않는다", False)

# ---------------------------------------------------------------- 4. 통합: 진짜 서버 + 가짜 Claude
print("4. 통합: 다시 켜도 이어받기, 고치기 셋이 동시에, 겹치면 다시 얹기")
hub = T + "/hub"
fixws._clone(HUB, hub)
open(hub + "/zz_note.txt", "w").write("1\n2\n3\n4\n5\n")
os.makedirs(T + "/hub-ios")
open(T + "/hub-ios/.install-hold", "w").close()   # 지금 진짜 plop 처럼: 앱 원본은 앱 담당만 고친다(화면 일이 앱 빌드 자리를 잡지 않음)
data, work = T + "/data", T + "/Work"
os.makedirs(data)
os.makedirs(work + "/_AI작업실")
claude = T + "/claude"
open(claude, "w").write("#!%s\nimport subprocess, sys\nsys.exit(subprocess.call([sys.executable, %r] + sys.argv[1:]))\n" % (sys.executable, HERE + "/fake_claude.py"))
os.chmod(claude, 0o755)
json.dump({"owner": {"name": "시험 사용자", "about": "시험"},
           "engines": {"claude": {"type": "claude_code"}},
           "roles": {"plan": ["claude"], "talk": ["claude"], "work": ["claude"]},
           "route": {"missions": "off", "council": "off"},
           "parallel": 10, "ram_gate": False, "self_restart": False, "fix_parallel": 3}, open(data + "/config.json", "w"), ensure_ascii=False)
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=data, HUB_WORK_DIR=work, HUB_PORT=str(PORT), HUB_CLAUDE=claude, HUB_CODEX=T + "/none", HUB_AGY=T + "/none",
           HUB_CARDS=HERE + "/cards-test.json", HUB_RAM_GATE="0", HUB_SELF_RESTART="0", HUB_PROBE="0", FAKE_SLOW="5", FAKE_SLOWER="5",
           FAKE_PLAN_DELAY="0.1", PYTHONDONTWRITEBYTECODE="1", HUB_FIXWS_ROOT=T + "/plop-고치기사본", HUB_RESTART_GATHER="1")
for k in ("HUB_PARALLEL", "HUB_CONFIG"):
    env.pop(k, None)
os.environ["HUB_FIXWS_ROOT"] = env["HUB_FIXWS_ROOT"]   # 아래에서 서버의 사본 자리를 들여다본다


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def db(sql, args=(), one=True):
    con = sqlite3.connect(data + "/hub.db", timeout=10)
    try:
        cur = con.execute(sql, args)
        con.commit()
        return cur.fetchone() if one else cur.fetchall()
    finally:
        con.close()


def notes(jid):
    return " ".join(str(r[0]) for r in db("SELECT text FROM notes WHERE job_id=?", (jid,), one=False)) if db(
        "SELECT name FROM sqlite_master WHERE name='notes'") else str(db("SELECT notes FROM jobs WHERE id=?", (jid,))[0] or "")


def start_server():
    p = subprocess.Popen([sys.executable, hub + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "a"))
    p.stdout.readline()
    assert wait_for(lambda: call("/health")[0] == 200, 15)
    return p


def add_tasks(texts):
    ids = [call("/capture", {"text": t, "mode": "task"})[1]["parts"][0]["id"] for t in texts]
    assert wait_for(lambda: all(job(i)["status"] in ("queued", "running", "done") for i in ids)), "줄에 서지 않음"
    return ids


def fake_runs(word):
    try:
        return sum(1 for l in open(work + "/models.log", encoding="utf-8") if word in l)
    except OSError:
        return 0


srv = start_server()
try:
    # 4a. 다시 켜도 이어받기
    (aj,) = add_tasks(["천천히 모임 자료 정리하기"])
    check("일이 파일로 도는 AI 로 시작한다", wait_for(lambda: job(aj)["status"] == "running" and os.path.exists(runlive.dir_for(data, aj) + "/meta.json"), 15))
    ameta = json.load(open(runlive.dir_for(data, aj) + "/meta.json"))
    db("INSERT INTO asks(job_id,kind,title,what,frm,status,blocking,created) VALUES(?,?,?,?,?,?,?,?)", (aj, "Bash", "시험 확인", "ls", "시험", "pending", 1, time.time()))
    srv.send_signal(signal.SIGTERM)   # launchctl kickstart -k 처럼 (launchd 는 SIGTERM 을 보낸다. server.py _stop 이 이어받을 AI 는 남겨야 한다)
    srv.wait(5)
    check("plop 이 꺼져도 AI 는 계속 돈다", runlive.alive(ameta))
    srv = start_server()
    check("다시 켜진 plop 은 그 일을 '하는 중'으로 두고 이어받는다", job(aj)["status"] == "running" and "이어받았어요" in json.dumps(job(aj), ensure_ascii=False), job(aj))
    check("이어받는 일의 확인 카드는 닫지 않는다", db("SELECT status FROM asks WHERE job_id=? AND title='시험 확인'", (aj,))[0] == "pending")
    db("UPDATE asks SET status='expired' WHERE job_id=?", (aj,))
    check("이어받은 일이 끝까지 끝난다", wait_for(lambda: job(aj)["status"] == "done", 30), job(aj))
    check("AI 는 한 번만 돌았다(처음부터 다시 돌리지 않음)", fake_runs("천천히 모임 자료") == 1, open(work + "/models.log", encoding="utf-8").read())
    check("결과 요약이 남는다", "처리함" in (job(aj).get("summary") or "") or "처리함" in json.dumps(job(aj), ensure_ascii=False), job(aj))

    # 4b. 고치기 셋이 같은 구역이어도 동시에, 바뀐 줄만 합치고 겹치면 다시 얹는다
    call("/worker", {"action": "pause"})
    ids = add_tasks(["천천히 모임 자료 %d 정리하기" % i for i in range(3)])
    raws = ["천천히 물방울 떨림 없애기 사본편집=zz_note.txt:1:A", "천천히 물방울 굴절 바꾸기 사본편집=zz_note.txt:5:B",
            "천천히 물방울 색 바꾸기 더천천히 사본편집=zz_note.txt:1:C"]
    for i, r in zip(ids, raws):
        db("UPDATE jobs SET status='queued', title=?, raw=?, body=?, topic='플롭', need='code' WHERE id=?", (r.split(" 사본")[0], r, "[플롭 고치기] " + r, i))
    call("/worker", {"action": "resume"})
    a, b, c = ids
    seen = []

    def all_running():
        s = [(job(i)["status"], job(i).get("wait_why")) for i in ids]
        seen.append(s)
        return all(x[0] == "running" for x in s)
    check("같은 물방울 구역의 고치기 일 셋이 한꺼번에 돈다", wait_for(all_running, 15), seen[:3] + seen[-3:])
    check("일마다 자기 사본에서 고친다", wait_for(lambda: all(os.path.isdir(fixws.work_dir(hub, i)) for i in ids), 5))
    check("앞의 두 일이 끝난다", wait_for(lambda: job(a)["status"] == "done" and job(b)["status"] == "done", 30), [job(i) for i in (a, b)])
    lines = open(hub + "/zz_note.txt").read().split("\n")
    check("둘이 고친 줄이 모두 원본에 들어갔다", lines[0] == "A" and lines[4] == "B", lines)
    check("합친 일의 사본은 치우고 기록은 남긴다", not os.path.exists(fixws.box(hub, a)) and os.path.exists(data + "/fixws/%d.diff" % a))
    check("옛 원본은 사본 상자에 남고 원본 옆엔 없다", os.path.exists(fixws.box(hub, a) + "/bak/zz_note.txt") and not os.path.exists(hub + "/zz_note.txt.bak-plopfix-%d" % a))
    check("같은 줄을 고친 셋째는 겹쳐서 최신 위에 다시 얹으러 간다", wait_for(lambda: "다시 얹어요" in json.dumps(job(c), ensure_ascii=False), 30), job(c))
    check("다시 얹은 셋째도 끝난다", wait_for(lambda: job(c)["status"] == "done", 40), job(c))
    lines = open(hub + "/zz_note.txt").read().split("\n")
    check("셋째가 다시 얹은 것이 들어가고 앞 일의 줄은 살아 있다", lines[0] == "A" and lines[4] == "B" and "rebased-by-fake" in lines, lines)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()
    for d in os.listdir(data + "/run/live") if os.path.isdir(data + "/run/live") else []:
        m = runlive._read_json(os.path.join(data, "run", "live", d, "meta.json"))
        if m and runlive.alive(m):
            runlive.Live(os.path.join(data, "run", "live", d), m, None).kill()
print("\n모두 통과 (%d개)" % ok_n)
