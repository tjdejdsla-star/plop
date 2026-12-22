#!/usr/bin/env python3
"""firstrun-1211 첫 실행 한 장·awake. 임시 폴더만 쓴다(가짜 집 폴더 안의 가짜 ~/.claude·~/.codex 기록)."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "tests"))
sys.dont_write_bytecode = True
from _kit import free_port  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="firstrun-"))
HOME = T + "/home"
os.makedirs(T + "/data")
os.makedirs(T + "/Work")
json.dump({}, open(T + "/data/config.json", "w"))
os.environ.update(HOME=HOME, HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work",
                  HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0")

bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:600]))
    if not ok:
        bad.append(name)


# 가짜 기록: 폴더 셋(많이 씀·조금 씀·없는 폴더) + 집 폴더 자체 + Codex 기록 하나
proj_a, proj_b = HOME + "/Work/moneybook", HOME + "/Work/shop"
for p in (proj_a, proj_b):
    os.makedirs(p)
now = time.time()


def claude_log(dirname, cwd, n, old=False):
    d = os.path.join(HOME, ".claude", "projects", dirname)
    os.makedirs(d, exist_ok=True)
    for i in range(n):
        f = os.path.join(d, "s%d.jsonl" % i)
        with open(f, "w") as fh:
            fh.write(json.dumps({"type": "summary"}) + "\n" + json.dumps({"type": "user", "cwd": cwd, "message": "x"}) + "\n")
        t = now - (40 * 86400 if old else i * 3600)
        os.utime(f, (t, t))


claude_log("-Users-x-Work-moneybook", proj_a, 5)
claude_log("-Users-x-Work-shop", proj_b, 2)
claude_log("-Users-x-gone", HOME + "/Work/gone", 6)
claude_log("-Users-x", HOME, 9)
claude_log("-Users-x-Work-old", proj_b, 4, old=True)
day = time.localtime()
cd = os.path.join(HOME, ".codex", "sessions", "%04d" % day.tm_year, "%02d" % day.tm_mon, "%02d" % day.tm_mday)
os.makedirs(cd)
with open(cd + "/rollout-1.jsonl", "w") as fh:
    fh.write(json.dumps({"type": "session_meta", "payload": {"cwd": proj_b}}) + "\n")
with open(cd + "/rollout-2.jsonl", "w") as fh:
    fh.write(json.dumps({"type": "session_meta", "payload": {"cwd": proj_b}}) + "\n")

import config  # noqa: E402
config.reload()
import firstrun  # noqa: E402
firstrun._TEMPS = set()   # 시험 폴더가 임시 폴더 안이라

fs = firstrun.folders(fresh=True)
names = [f["name"] for f in fs]
check("지난 기록에서 폴더를 많이 쓴 순으로", names == ["moneybook", "shop"], fs)
check("30일 3번 넘게 쓴 것만 미리 고름", [f["picked"] for f in fs] == [True, True] and fs[0]["count30"] == 5 and fs[1]["count30"] == 4, fs)
check("없는 폴더·집 폴더는 뺌", all(f["name"] not in ("gone", "home") for f in fs), fs)
check("30일 지난 기록은 세지 않음(shop = Claude 2 + Codex 2)", fs[1]["count30"] == 4, fs)
check("다른 AI 도구 설정은 읽기만(기록 파일이 그대로)", os.path.getmtime(os.path.join(HOME, ".claude", "projects", "-Users-x-Work-shop", "s0.jsonl")) < now + 1)

# ---- 서버 통째로
port = free_port()
env = dict(os.environ, HUB_PORT=str(port))
srv = subprocess.Popen([sys.executable, HERE + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
base = "http://127.0.0.1:%d" % port


def call(path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(base + path, data=data, headers={"Content-Type": "application/json"} if data else {})
    try:
        with urllib.request.urlopen(r, timeout=20) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode() or "{}")


try:
    srv.stdout.readline()
    for _ in range(60):
        try:
            if call("/health")[0] == 200:
                break
        except Exception:
            time.sleep(0.5)
    c, h = call("/health")
    check("조각이 붙음(features.firstrun·awake)", (h.get("features") or {}).get("firstrun") and (h.get("features") or {}).get("awake"), h.get("features"))
    c, g = call("/firstrun")
    check("GET /firstrun 꼴", c == 200 and g["done_at"] is None and isinstance(g["ai"], list) and g["perm"] and g["awake"] is True and g["view"] == "simple"
          and g["notify"] == {"asked": False}, g)
    check("AI 상태는 ready·login·install 셋 가운데", all(a["state"] in ("ready", "login", "install") for a in g["ai"]), g["ai"])
    c, s = call("/state")
    check("state.firstrun.show", c == 200 and s["firstrun"]["show"] is True and s["firstrun"]["todo"] == [], s.get("firstrun"))
    c, e = call("/firstrun", {"folders": [HOME + "/Work/없음"]})
    check("없는 폴더는 400", c == 400, e)
    c, e = call("/firstrun", {"view": "big"})
    check("틀린 보기는 400", c == 400, e)
    c, f = call("/firstrun", {"folders": [proj_a], "perm": "basic", "notify": True, "awake": False, "view": "detail"})
    check("POST /firstrun 끝냄", c == 200 and f["done_at"] and f["projects"] == ["moneybook"] and f["awake"] is False and f["view"] == "detail"
          and f["notify"] == {"asked": True, "allowed": True}, f)
    c, s = call("/state")
    fr = s["firstrun"]
    check("끝낸 뒤 show 꺼짐, 해 볼 것 셋", fr["show"] is False and [t["id"] for t in fr["todo"]] == ["send", "phone", "schedule"] and not any(t["done"] for t in fr["todo"]), fr)
    call("/capture", {"text": "내일 아침 9시에 물 주기 알려 줘", "mode": "task"})
    time.sleep(0.5)
    c, s = call("/state")
    check("첫 일을 보내면 send 끝", s["firstrun"]["todo"][0] == {"id": "send", "done": True}, s["firstrun"])
    c, a = call("/awake")
    check("GET /awake (설정 스위치와 같은 값)", c == 200 and a["on"] is False and a["holding"] is False, a)
    c, a = call("/awake", {"on": True})
    check("POST /awake", c == 200 and a["on"] is True, a)
    c, a = call("/awake", {"always": True})
    check("POST /awake always 는 on 을 그대로 둠", c == 200 and a["on"] is True and a["always"] is True, a)
    c, a = call("/awake", {"always": "yes"})
    check("always 가 참거짓이 아니면 400", c == 400, a)
    c, a = call("/awake", {"always": False})
    c, t = call("/firstrun/todo", {"close": True})
    c, s = call("/state")
    check("해 볼 것 닫기", s["firstrun"]["todo"] == [], s["firstrun"])
    c, r = call("/firstrun/reset", {})
    c, s = call("/state")
    check("다시 보기", r["done_at"] is None and s["firstrun"]["show"] is True, s["firstrun"])
    c, p = call("/firstrun", {"perm": "nope"})
    check("틀린 권한은 400", c == 400, p)
finally:
    srv.terminate()

import awake  # noqa: E402


class W:
    active = {}


calls = []
awake.subprocess = type("S", (), {"Popen": staticmethod(lambda *a, **k: calls.append(a[0]) or type("P", (), {"poll": lambda s: None, "terminate": lambda s: calls.append("stop"), "wait": lambda s, t=None: 0})()),
                                  "DEVNULL": -3})
awake.available = lambda: True
config.save({"awake": {"on": True}})
w = W()
awake.tick(w)
check("도는 일 없으면 깨워 두지 않음", calls == [], calls)
w.active = {1: {}}
awake.tick(w)
awake.tick(w)
check("도는 일이 있으면 caffeinate -i -w <plop> 한 번", len(calls) == 1 and calls[0][:3] == ["caffeinate", "-i", "-w"], calls)
w.active = {}
awake.tick(w)
check("일이 끝나면 풂", calls[-1] == "stop", calls)
config.save({"awake": {"on": False}})
w.active = {1: {}}
awake.tick(w)
check("스위치를 끄면 일이 돌아도 안 막음", calls[-1] == "stop" and len(calls) == 2, calls)
config.save({"awake": {"on": True, "always": True}})
w.active = {}
awake.tick(w)
check("plop 켜진 동안 늘: 일이 없어도 깨워 둠", len(calls) == 3 and calls[-1][:3] == ["caffeinate", "-i", "-w"], calls)
config.save({"awake": {"on": False, "always": True}})
awake.tick(w)
check("큰 스위치를 끄면 늘 깨워 두기도 풂", calls[-1] == "stop", calls)

# ---- 걸린 시간: 이어 시킨 결과는 그 말을 한 때부터 (firstuse-1222)
import store as store_mod  # noqa: E402
import talkreply  # noqa: E402
tdb = store_mod.Store(T + "/took.db")
jid = tdb.add_job(None, "메모 쓰기", "메모 쓰기", "작업실", [{"t": "하기"}], status="planning")
b = time.time() - 1000
tdb.x("UPDATE jobs SET created=?, started=?, status='running' WHERE id=?", (b, b + 2, jid))
tdb.finish_job(jid, "썼어요.", "", "썼어요.")
tdb.x("UPDATE done SET at=? WHERE job_id=?", (b + 16, jid))
check("한 번 맡긴 일은 맡긴 때부터 16초", firstrun._took(tdb, [jid]) == {jid: [16]}, firstrun._took(tdb, [jid]))
talkreply.add_round(tdb, jid, "쉽게 고쳐 줘", at=b + 500)
tdb.x("UPDATE jobs SET status='running' WHERE id=?", (jid,))
tdb.finish_job(jid, "고쳤어요.", "", "고쳤어요.")
tdb.x("UPDATE done SET at=? WHERE id=(SELECT MAX(id) FROM done)", (b + 539,))
check("이어 시킨 결과 39초, 앞 결과는 16초 그대로", firstrun._took(tdb, [jid]) == {jid: [39, 16]}, firstrun._took(tdb, [jid]))
shown = {"done": [{"id": jid}, {"id": jid}]}
firstrun.state_part(tdb, shown)
check("화면에 실리는 값도 결과마다 따로", [d.get("took") for d in shown["done"]] == [39, 16], shown["done"])

# ---- AI 를 하나도 잇지 않고 맡긴 일: 까닭이 대화에도 남는다 (firstuse-1222)
import threading  # noqa: E402
import types  # noqa: E402
import worker  # noqa: E402
jid = tdb.add_job(None, "소식 정리", "소식 정리", "작업실", [{"t": "하기"}], status="queued")
fake = types.SimpleNamespace(store=tdb, lock=threading.Lock(), active={}, adopting={}, _choose_job=lambda j: ([], [], None))
for name in ("_no_ai", "_missing_text"):
    setattr(fake, name, types.MethodType(getattr(worker.Worker, name), fake))
keep_get = worker.engines.get
worker.engines.get = lambda name: types.SimpleNamespace(available=lambda: False)
worker.Worker._run(fake, jid)
worker.engines.get = keep_get
last = tdb.q("SELECT text FROM talk ORDER BY id DESC LIMIT 1")
check("일에 '연결된 AI 가 없어요'가 적힘", (tdb.job(jid)["status"], tdb.job(jid)["error"]) == ("failed", worker.NO_AI), tdb.job(jid).get("error"))
check("대화에도 같은 까닭 한 줄", bool(last) and last[0]["text"] == worker.NO_AI, last)

print("\n%d 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
