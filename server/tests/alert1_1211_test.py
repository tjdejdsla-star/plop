#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""alert1-1211: 밖 AI 훅 상태·걸기(567), 알림 소리(571), 푸시에 줄 번호(577). 바깥으로 보내지 않음, 진짜 ~/.claude 는 안 건드림(HOME 바꿈).
python3 tests/alert1_1211_test.py"""
import json, os, subprocess, sys, tempfile, time
from _tools import check

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="alert1211-"))
DATA = tmp + "/data"
os.makedirs(DATA + "/secrets")
os.makedirs(tmp + "/home/.claude")
os.makedirs(tmp + "/home/.codex")
os.environ["HOME"] = tmp + "/home"
json.dump({"apns": {"team_id": "ABCDE12345"}, "notify": {"quiet": ""}}, open(DATA + "/config.json", "w"))
KEY = DATA + "/secrets/AuthKey_TESTKEY123.p8"
subprocess.run(["/usr/bin/openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", tmp + "/ec.pem"], check=True)
subprocess.run(["/usr/bin/openssl", "pkcs8", "-topk8", "-nocrypt", "-in", tmp + "/ec.pem", "-out", KEY], check=True)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import config, notice, presence, store as storemod  # noqa: E402
from channels import apns  # noqa: E402


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class H:
    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b


st = storemod.Store(tmp + "/plop.db")
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref))")
if "topic" not in [r[1] for r in st.db.execute("PRAGMA table_info(jobs)")]:
    st.x("ALTER TABLE jobs ADD COLUMN topic TEXT")
routes = []
notice.install(st, routes, Bad)
presence.install(st, routes, Bad)
R = {(r[0], r[1]): r[2] for r in routes}


def call(path, method, b=None):
    try:
        return 200, R[(path, method)](H(b), {})
    except Bad as e:
        return e.code, e.msg


P = apns.PUSH
P.store = st
P._idle = (0, 0)
P.idle_fn = lambda: 600.0
now = time.time()
st.x("INSERT INTO threads(project,title,state,created,updated) VALUES('정원','물 주기','open',?,?)", (now, now))
t1 = st.q("SELECT max(id) AS i FROM threads")[0]["i"]
j1 = st.add_job(None, "물 주기 일", "물 주기 일", "정원", [], status="done")
st.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (j1, t1, now))

print("1. 기본")
s = notice.state()
check("state.notice sound all·outside true", s["sound"] == "all" and s["outside"] is True, s)
check("ai_hook 둘 다 꺼짐", s["ai_hook"].get("claude", {}).get("on") is False and s["ai_hook"].get("codex", {}).get("on") is False, s["ai_hook"])
n = P.plan("done", "물 주기 일", "", {"level": 4, "nid": "d1", "id": j1}, now)
pay = n["payload"]
check("끝남 푸시에 threadID·project·jobID", pay.get("threadID") == t1 and pay.get("project") == "정원" and pay.get("jobID") == j1, pay)
check("소리 있음", pay["aps"].get("sound") == "plop-n4.caf", pay["aps"])

print("2. 소리 (571)")
c, out = call(r"/notify/settings", "POST", {"sound": "ask"})
check("sound ask 저장", c == 200 and out["sound"] == "ask", (c, out))
n = P.plan("done", "물 주기 일", "", {"level": 4, "nid": "d2", "id": j1}, now)
check("내 차례만이면 끝남은 소리 없음", "sound" not in n["payload"]["aps"], n["payload"]["aps"])
c, out = call(r"/notify/settings", "POST", {"sound": "loud"})
check("모르는 값 400", c == 400, (c, out))
call(r"/notify/settings", "POST", {"sound": "off"})
check("끔이면 소리 없음", "sound" not in (P.plan("done", "가", "", {"level": 4, "nid": "d3"}, now) or {"payload": {"aps": {}}})["payload"]["aps"])
call(r"/notify/settings", "POST", {"sound": "all"})

print("3. 밖 AI (567)")
c, out = call(r"/notify/settings", "POST", {"outside": False})
check("outside false 저장", c == 200 and out["outside"] is False, (c, out))
check("밖 AI 끝남 푸시 안 함", P.plan("msg", "Codex", "끝났어요", {"level": 4, "nid": "m1", "agent": "codex"}, now) is None)
call(r"/notify/settings", "POST", {"outside": True})
check("다시 켜면 보냄", P.plan("msg", "Codex", "끝났어요", {"level": 4, "nid": "m2", "agent": "codex"}, now) is not None)
c, out = call(r"/notify/ai_hook", "POST", {"app": "claude", "on": True})
check("Claude 훅 걸기", c == 200 and out["ai_hook"]["claude"]["on"] is True, (c, out))
sj = json.load(open(tmp + "/home/.claude/settings.json"))
check("시험 HOME 의 settings.json 에만 적힘", "PermissionRequest" in sj.get("hooks", {}) and "Stop" in sj["hooks"], sj)
c, out = call(r"/notify/ai_hook", "POST", {"app": "claude", "on": False})
check("Claude 훅 빼기", c == 200 and out["ai_hook"]["claude"]["on"] is False, (c, out))
notice.config.save({"ai_hook_fixed": True})
check("늘 켜진 기능으로 두면 스위치를 보내지 않음", notice.state()["ai_hook"] == {})
notice.config.save({"ai_hook_fixed": False})
check("아니면 다시 보냄", notice.state()["ai_hook"].get("claude", {}).get("on") is False)
c, out = call(r"/notify/ai_hook", "POST", {"app": "gemini", "on": True})
check("모르는 app 400", c == 400, (c, out))
c, out = call(r"/notify/ai_hook", "POST", {"app": "claude"})
check("on 없음 400", c == 400, (c, out))
print("통과 %d, 실패 0" % check.n)
