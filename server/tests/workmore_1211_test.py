#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""workmore-1211 시험. python3 tests/workmore_1211_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="workmore-"))
DATA, PORT = T + "/data", _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
GHD = T + "/ghdata"
for d in (DATA, T + "/Work", T + "/home", GHD, T + "/sites"):
    os.makedirs(d)
json.dump({}, open(DATA + "/config.json", "w"))
for name, body in (("claude", '#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE)),
                   ("gh", '#!/bin/sh\nexec "%s" "%s/fake_gh.py" "$@"\n' % (sys.executable, HERE))):
    with open(T + "/" + name, "w") as f:
        f.write(body)
    os.chmod(T + "/" + name, 0o755)
G = dict(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", HOME=T + "/home")
env = dict(os.environ, HOME=T + "/home", HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_WORK_DIR=T + "/Work",
           HUB_PORT=str(PORT), HUB_CLAUDE=T + "/claude", HUB_CODEX=T + "/none", HUB_AGY=T + "/none", HUB_GH=T + "/gh",
           FAKE_GH_DIR=GHD, HUB_SITE_ROOT=T + "/sites", HUB_GITPR_WATCH="0", HUB_DIFFX_WATCH="0", HUB_MODELS_REFRESH="0", HUB_BACKUP_DAILY="0", PLOP_CLAUDE_PROJECTS=T + "/cprojects", PLOP_CODEX_SESSIONS=T + "/csessions",
           HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0", HUB_RAM_GATE="0",
           PLOP_LINK_OFF="1", PYTHONDONTWRITEBYTECODE="1", **{k: v for k, v in G.items() if k != "HOME"})
for k in ("HUB_PARALLEL", "PLOP_INSIDE"):
    env.pop(k, None)
os.environ.update(FAKE_GH_DIR=GHD, HUB_DATA=DATA, HUB_SITE_ROOT=T + "/sites")
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:900]), flush=True)
    if not ok:
        bad.append(name)




def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.3)
    return None


def db(sql, args=()):
    c = sqlite3.connect(DATA + "/hub.db")
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args)]
    finally:
        c.close()


def jl(path, rows):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")



import re  # noqa: E402
from datetime import datetime, timedelta  # noqa: E402
G2 = dict(os.environ, **G)


def git(d, *a):
    return subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True, env=G2)


def raw(path):
    try:
        with urllib.request.urlopen(BASE + path, timeout=30) as r:
            return r.status, r.headers.get("Content-Type"), r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("Content-Type"), e.read()


# ---- 0) 서버 없이
import workmore as wm  # noqa: E402
t = wm.read_until("2099-12-31")
check("끝 날짜 읽기", datetime.fromtimestamp(t).strftime("%Y-%m-%d %H:%M") == "2099-12-31 23:59", t)
check("빈 끝은 None", wm.read_until("까지") is None)
check("자연어 끝", wm.read_until("다음 주 금요일까지") is not None)
now = datetime(2026, 12, 14, 8, 0)
tm = (now + timedelta(days=1)).strftime("%Y-%m-%d")
fs = wm.free_slots([{"start": tm + " 10:00", "end": tm + " 11:00"}, {"day": "2026-12-16", "all_day": True}], 3, now=now)
check("빈 시간 계산", [(x["day"], x["from"], x["to"]) for x in fs] == [("2026-12-14", "09:00", "18:00"), (tm, "09:00", "10:00"), (tm, "11:00", "18:00")], fs)
check("캘린더 읽기 꼴", wm.calendar_busy(2, ask=lambda k, p, m: '답: [{"start": "2026-12-14 10:00", "end": "2026-12-14 11:00"}]') == [{"start": "2026-12-14 10:00", "end": "2026-12-14 11:00"}])
try:
    wm.calendar_busy(2, ask=lambda k, p, m: '[{"error": "권한 없음"}]')
    check("캘린더 오류는 RuntimeError", False)
except RuntimeError:
    check("캘린더 오류는 RuntimeError", True)
check("폴더 말 알아듣기", wm.FOLDER_ASK.search("/tmp/abc 이 폴더로 일해 줘") and wm.FOLDER_ASK.search("~/Work/x 에서 작업해 주세요"))
check("폴더 말 아닌 것", not wm.FOLDER_ASK.search("폴더 정리해 줘") and not wm.FOLDER_ASK.search("/tmp/abc 열어 줘"))
cl = wm._clean(lambda d, strict=True: {})
check("sparse 정리", cl({"sparse": ["src/", "docs"]}) == {"sparse": ["src", "docs"]})
try:
    cl({"sparse": ["../x"]})
    check("sparse 밖 폴더 거절", False)
except ValueError:
    check("sparse 밖 폴더 거절", True)
check("sparse 느슨하게는 버림", cl({"sparse": ["../x", "ok"]}, False) == {"sparse": ["ok"]})
os.makedirs(T + "/Work/proj")
json.dump({"run": "npm start", "scripts": {"a": "echo a"}}, open(T + "/Work/proj/plop.json", "w"))
sc = wm._scripts(lambda d: [{"name": "a", "cmd": "echo a", "from": "plop.json"}])(T + "/Work/proj")
check("plop.json run 을 스크립트 맨 앞에", sc[0] == {"name": "run", "cmd": "npm start", "from": "plop.json"}, sc)


class FS:
    def q(self, sql, args=()):
        return [{"thread": 5}] if "thread_items" in sql else []

    def get(self, k, d=None):
        return {"5": "시험이 모두 통과"} if k == "done_when" else d

    def job(self, j):
        return {"id": j}


jn = wm._job_note(lambda st, j: "")(FS(), 9)
check("끝 기준이 지시문에", "[끝 기준]" in jn and "시험이 모두 통과" in jn, jn)
check("끝 기준이 검토 기준에", wm._checks_for(lambda st, d, j: ["원래"])(FS(), DATA, {"id": 9}) == ["원래", "(줄의 끝 기준) 시험이 모두 통과"])

# 그림 전·후용 기록(plop 자기 코드 꼴)
snap = T + "/snap"
for side, b in (("old", b"\x89PNG-old"), ("new", b"\x89PNG-new")):
    os.makedirs(snap + "/" + side + "/img")
    open(snap + "/%s/img/a.png" % side, "wb").write(b)
os.makedirs(DATA + "/site")
json.dump({"job": 4242, "sites": [], "hub": [{"state": "merged", "here": T + "/Work", "dir": snap, "files": [{"rel": "img/a.png"}]}]},
          open(DATA + "/site/4242.json", "w"))
# 저장소 기록용
os.makedirs(T + "/repo")
git(T + "/repo", "init", "-q", "-b", "main")
open(T + "/repo/a.txt", "w").write("a")
git(T + "/repo", "add", "a.txt")
git(T + "/repo", "commit", "-q", "-m", "plop #5: 첫 고침")
json.dump({"issues": ["https://github.com/a/b/issues/7"]}, open(GHD + "/state.json", "w"))
json.dump({"devices": [{"token": "tok-secret-123", "env": "dev", "at": 1}]}, open(DATA + "/push-devices.json", "w"))

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    # ---- 1) 예약: 횟수·끝·같은 줄·기록
    check("끝 못 읽으면 400", call("/schedule", {"text": "보고서 정리", "when": "매일 아침 8시", "until": "언젠가"})[0] == 400)
    check("횟수 틀리면 400", call("/schedule", {"text": "보고서 정리", "when": "매일 아침 8시", "max_runs": "두번"})[0] == 400)
    c, d = call("/schedule", {"text": "보고서 정리", "when": "매일 아침 8시", "max_runs": 2, "until": "2099-12-31", "thread": True})
    sid = d.get("item", {}).get("id")
    check("예약에 횟수·끝", c == 200 and d["item"]["max_runs"] == 2 and d["item"]["until"].startswith("2099-12-31") and d["item"]["thread_mode"] == "first", d)
    check("목록에도", any(x["id"] == sid and x.get("left") == 2 for x in call("/schedule")[1]["schedule"]))
    call("/schedule/%d/run" % sid, {})
    j1 = (call("/schedule/%d/runs" % sid)[1]["runs"] or [{}])[0].get("jobs", [None])[0]
    wait_for(lambda: call("/jobs/%d" % j1)[1]["job"]["status"] == "done", 90)
    call("/schedule/%d/run" % sid, {})
    c, d = call("/schedule/%d/runs" % sid)
    check("차례 기록 둘", c == 200 and d["count"] == 2 and all(x["manual"] for x in d["runs"]), d)
    j2 = d["runs"][0]["jobs"][0]
    th = [r["thread"] for r in db("SELECT ref, thread FROM thread_items WHERE kind='job' AND ref IN (?,?)", (j1, j2))]
    check("두 번째 차례도 같은 줄", len(th) == 2 and th[0] == th[1] and d.get("thread") == th[0], (th, d))
    st = [x for x in call("/schedule")[1]["schedule"] if x["id"] == sid]
    check("횟수 다 차면 멈춤", not st and db("SELECT status, last_note FROM sched WHERE id=?", (sid,))[0]["status"] == "done",
          db("SELECT status, last_note FROM sched WHERE id=?", (sid,)))
    check("없는 예약 기록 404", call("/schedule/99999/runs")[0] == 404)
    wait_for(lambda: call("/jobs/%d" % j2)[1]["job"]["status"] == "done", 90)

    # ---- 2) 찾기: 대화·메모
    c0 = sqlite3.connect(DATA + "/hub.db")
    c0.execute("INSERT INTO talk(role, text, at) VALUES('me', '고양이 밥 주기 잊지 말기', ?)", (time.time(),))
    c0.execute("UPDATE jobs SET notes=? WHERE id=?", (json.dumps([{"at": time.time(), "t": "펭귄 그림은 왼쪽에"}]), j1))
    c0.commit()
    c0.close()
    c, d = call("/find?where=talk&q=" + urllib.parse.quote("고양이"))
    check("대화 찾기", c == 200 and d["items"] and "고양이" in d["items"][0]["text"], d)
    c, d = call("/find?where=note&q=" + urllib.parse.quote("펭귄"))
    check("메모 찾기", c == 200 and d["items"] and d["items"][0]["job"] == j1, d)
    c, d = call("/find?where=plop&q=" + urllib.parse.quote("보고서"))
    check("plop 찾기에 대화·메모 칸", c == 200 and "talk" in d and "notes" in d, d)

    # ---- 3) 백업 되살리기
    c, d = call("/backup", {"why": "시험"})
    name = d.get("name")
    c0 = sqlite3.connect(DATA + "/hub.db")
    c0.execute("INSERT INTO kv(k, v) VALUES('after_backup', '1')")
    c0.commit()
    c0.close()
    check("되살리기 confirm 없으면 400", call("/backup/restore", {"name": name})[0] == 400)
    check("없는 백업 404", call("/backup/restore", {"name": "plop-백업-20000101-000000.zip", "confirm": True})[0] == 404)
    c, d = call("/backup/restore", {"name": name, "confirm": True})
    check("되살리기", c == 200 and d["restart"] is True and "hub.db" in d["restored"] and d["before"] != name and "다시 켜야" in d["say"], d)
    check("되살린 뒤 백업 뒤에 생긴 것 없음", not db("SELECT k FROM kv WHERE k='after_backup'"))
    check("되살리기 전 백업 남음", any(x["name"] == d.get("before") for x in call("/backup")[1]["items"]))
    check("백업 7개까지", call("/backup")[1]["keep"] == 7)

    # ---- 4) 기기
    c, d = call("/devices")
    ids = [x["id"] for x in d.get("devices") or []]
    check("기기 목록(이 Mac·푸시)", c == 200 and "mac" in ids and any(i.startswith("push-") for i in ids) and "tok-secret" not in json.dumps(d), d)
    pid = ([i for i in ids if i.startswith("push-")] or ["push-x"])[0]
    check("끊기 confirm 없으면 400", call("/devices/%s/forget" % pid, {})[0] == 400)
    check("이 Mac 은 못 끊음", call("/devices/mac/forget", {"confirm": True})[0] == 400)
    c, d = call("/devices/%s/forget" % pid, {"confirm": True})
    check("푸시 기기 끊기", c == 200 and pid not in [x["id"] for x in d["devices"]] and json.load(open(DATA + "/push-devices.json"))["devices"] == [], d)

    # ---- 5) 공유 (중계 꺼짐 → 이 Mac 주소)
    check("공유 confirm 없으면 400", call("/done/%d/share" % j1, {"on": True})[0] == 400)
    check("없는 일 404", call("/done/99999/share", {"on": True, "confirm": True})[0] == 404)
    c, d = call("/done/%d/share" % j1, {"on": True, "confirm": True})
    check("공유 링크(Mac 주소)", c == 200 and d["how"] == "mac" and "/s/" in d["url"] and "Mac" in d["say"] and d["until"] > time.time() + 6 * 86400, d)
    tok = d.get("url", "").rsplit("/", 1)[-1]
    c, ct, b = raw("/s/" + tok)
    check("보기 쪽", c == 200 and "text/html" in (ct or "") and b"<h1>" in b, (c, ct, b[:200]))
    c, d = call("/done/%d/share" % j1, {"on": False})
    check("공유 끄기", c == 200 and d["stopped"] >= 1, d)
    check("끈 뒤 404", raw("/s/" + tok)[0] == 404)

    # ---- 6) 끝 기준
    tid = th[0]
    check("끝 기준 저장", call("/threads/%d/done_when" % tid, {"text": "시험이 모두 통과"})[1] == {"thread": tid, "done_when": "시험이 모두 통과"})
    check("끝 기준 읽기", call("/threads/%d/done_when" % tid)[1]["done_when"] == "시험이 모두 통과")
    check("없는 줄 404", call("/threads/99999/done_when", {"text": "x"})[0] == 404)
    check("끝 기준 지우기", call("/threads/%d/done_when" % tid, {"text": ""})[1]["done_when"] == "")

    # ---- 7) 캘린더 빈 시간
    check("days 틀리면 400", call("/calendar/free?days=20")[0] == 400)
    check("캘린더 연결 없으면 409", call("/calendar/free?days=2")[0] == 409)

    # ---- 8) 폴더
    c, d = call("/projects/P1/folders", {"path": T + "/Work/proj"})
    check("폴더 묶기", c == 200 and d["dir"] == os.path.realpath(T + "/Work/proj"), d)
    c, d = call("/project/P1/scripts")
    check("plop.json run 이 스크립트에", c == 200 and d["scripts"][0]["name"] == "run", d)
    check("path 없으면 400", call("/projects/P1/folders", {"x": 1})[0] == 400)
    check("없는 폴더 400", call("/projects/P1/folders", {"path": T + "/nope"})[0] == 400)
    c, d = call("/project/P1/rules", {"sparse": ["src"]})
    check("규칙 sparse", c == 200 and call("/project/P1/rules")[1]["rules"].get("sparse") == ["src"], (c, d))
    check("sparse 틀리면 400", call("/project/P1/rules", {"sparse": ["../x"]})[0] == 400)
    c, d = call("/projects/P1/folders", {"path": T + "/Work/proj", "on": False})
    check("폴더 떼기", c == 200 and d["dir"] == "", d)
    os.makedirs(T + "/Work/새폴더")
    c, d = call("/capture", {"text": T + "/Work/새폴더 이 폴더로 일해 줘"})
    check("'이 폴더로 일해 줘' 는 묶기", c == 200 and not d.get("parts") and call("/projects/" + urllib.parse.quote("새폴더") + "/folders")[1]["dir"]
          == os.path.realpath(T + "/Work/새폴더"), d)
    check("답 한 줄", "프로젝트" in (db("SELECT text FROM talk ORDER BY id DESC LIMIT 1")[0]["text"]))

    # ---- 9) 그림 전·후
    c, ct, b = raw("/jobs/4242/diff/img?path=img/a.png&side=before")
    check("그림 전", c == 200 and ct == "image/png" and b == b"\x89PNG-old", (c, ct, b[:40]))
    check("그림 뒤", raw("/jobs/4242/diff/img?path=img/a.png&side=after")[2] == b"\x89PNG-new")
    check("그림 아니면 400", raw("/jobs/4242/diff/img?path=a.txt")[0] == 400)
    check("모르는 그림 404", raw("/jobs/4242/diff/img?path=img/b.png")[0] == 404)
    check("side 틀리면 400", raw("/jobs/4242/diff/img?path=img/a.png&side=mid")[0] == 400)

    # ---- 10) 저장소 기록·이슈
    c, d = call("/site/log?n=5&repo=" + urllib.parse.quote(T + "/repo"))
    check("저장소 기록", c == 200 and d["branch"] == "main" and d["items"][0]["job"] == 5 and d["items"][0]["title"] == "plop #5: 첫 고침", d)
    check("git 아니면 400", call("/site/log?repo=" + urllib.parse.quote(T + "/Work"))[0] == 400)
    check("없는 저장소 404", call("/site/log?repo=" + urllib.parse.quote(T + "/nope"))[0] == 404)
    c, d = call("/issues")
    check("내 이슈", c == 200 and d["items"] and d["items"][0]["number"] == 7 and sorted(d["items"][0]["tags"]) == ["assigned", "opened"], d)
finally:
    srv.terminate()
    srv.wait(10)
os.environ["HUB_DATA"] = DATA
check("매일 백업: 하루 안이면 안 함", wm.daily_once() is None)
check("매일 백업: 하루 지나면 함", (wm.daily_once(now=time.time() + 25 * 3600) or {}).get("why") == "매일 저절로")
print("\n%s  (실패 %d)" % ("모두 통과" if not bad else "실패: " + ", ".join(bad), len(bad)))
sys.exit(1 if bad else 0)
