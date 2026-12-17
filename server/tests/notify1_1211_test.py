#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notify1-1211: 알림 고르기(568 종류별·574 기기별·577 보는 줄·583 안 읽음으로·584 프로젝트 조용히·592 잠금 화면 가리기).
바깥으로는 아무것도 보내지 않는다(보내기는 가짜). python3 tests/notify1_1211_test.py"""
import json, os, subprocess, sys, tempfile, time, types

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="notify1211-"))
DATA = tmp + "/data"
os.makedirs(DATA + "/secrets")
CONF = {"apns": {"team_id": "ABCDE12345"}, "notify": {"quiet": ""}}
json.dump(CONF, open(DATA + "/config.json", "w"))
KEY = DATA + "/secrets/AuthKey_TESTKEY123.p8"
subprocess.run(["/usr/bin/openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", tmp + "/ec.pem"], check=True)
subprocess.run(["/usr/bin/openssl", "pkcs8", "-topk8", "-nocrypt", "-in", tmp + "/ec.pem", "-out", KEY], check=True)
os.environ.update(HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_LINK="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import config, notice, presence, notifseen, store as storemod  # noqa: E402
from channels import apns  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class H:
    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b


st = storemod.Store(tmp + "/hub.db")
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref))")
cols = [r[1] for r in st.db.execute("PRAGMA table_info(jobs)")]
if "topic" not in cols:
    st.x("ALTER TABLE jobs ADD COLUMN topic TEXT")
routes = []
notice.install(st, routes, Bad)
presence.install(st, routes, Bad)
notifseen.install(st, routes, Bad)
R = {(r[0], r[1]): r[2] for r in routes}


def call(path, method, b=None, qs=None):
    try:
        return 200, R[(path, method)](H(b), qs or {})
    except Bad as e:
        return e.code, e.msg


P = apns.PUSH
P.store = st
now = time.time()
P._idle = (0, 0)
P.idle_fn = lambda: 600.0   # 자리에 없음(예전 규칙이면 끝남·문제를 폰으로)

print("1. 기본은 예전 규칙")
s = notice.state()
check("state.notice 에 done·problem away, hide false, mute 빈 목록, viewing", s["done"] == "away" and s["problem"] == "away" and s["hide"] is False
      and s["mute"] == {"projects": [], "threads": []} and s["viewing"] == [], s)
check("자리 비움이면 끝남 보냄", P.plan("done", "가", "", {"level": 4, "nid": "d1"}, now))
c, out = call(r"/notify/settings", "POST", {"quiet": "23:00-07:00"})
check("예전처럼 quiet 만 보내도 됨", c == 200 and out["span"] == "23:00-07:00", (c, out))
call(r"/notify/settings", "POST", {"quiet": ""})
c, out = call(r"/notify/settings", "POST", {})
check("아무 칸도 없으면 400", c == 400, (c, out))
c, out = call(r"/notify/settings", "POST", {"done": "늘"})
check("모르는 값 400", c == 400 and "away" in out, (c, out))

print("2. 종류별 스위치(568)")
c, out = call(r"/notify/settings", "POST", {"done": "off"})
check("끝남 off", c == 200 and out["done"] == "off" and out["span"] == "", out)
check("off 면 자리 비워도 끝남 안 보냄", P.plan("done", "가", "", {"level": 4}, now) is None)
check("문제는 그대로 보냄", P.plan("failed", "가", "", {"level": 3, "id": 1}, now))
c, out = call(r"/notify/settings", "POST", {"news": "always"})
check("828 소식 칸 따로", c == 200 and out["news"] == "always" and out["done"] == "off" and P.plan("msg", "가", "나", {"level": 6}, now), out)
c, out = call(r"/notify/settings", "POST", {"news": "늘"})
check("828 소식 모르는 값 400", c == 400, (c, out))
call(r"/notify/settings", "POST", {"done": "always", "problem": "off"})
P._idle = (0, 0)
P.idle_fn = lambda: 5.0   # Mac 앞
check("always 면 Mac 앞에 있어도 끝남 보냄", P.plan("done", "가", "", {"level": 4}, now + 500))
check("problem off 면 문제 안 보냄", P.plan("failed", "가", "", {"level": 3}, now) is None)
check("내 차례는 늘 보냄", P.plan("ask", "가", "", {"level": 1, "id": 3}, now))

print("3. 잠금 화면 가리기(592)")
call(r"/notify/settings", "POST", {"hide": True})
d = P.plan("done", "비밀 계획서 고치기", "요약 글", {"level": 4}, now + 1000)
a = d["payload"]["aps"]["alert"]
check("끝남은 '끝났어요'만", a == {"title": "끝났어요", "body": ""} and "비밀" not in json.dumps(d, ensure_ascii=False), d)
a = P.plan("ask", "운영 서버 고치기", "", {"level": 1, "id": 4, "say": "서버 파일을 고치려 해요"}, now)["payload"]["aps"]["alert"]
check("물음은 '내 차례예요' + 확인해 달라는 말만", a == {"title": "내 차례예요", "body": "plop 에서 확인해 주세요"}, a)
c, out = call(r"/notify/settings", "POST", {"hide": "yes"})
check("hide 는 참거짓만", c == 400, (c, out))
call(r"/notify/settings", "POST", {"hide": False, "done": "always", "problem": "always"})

print("4. 프로젝트·줄 조용히(584)")
st.x("INSERT INTO threads(project,title,state,created,updated) VALUES('정원','물 주기','open',?,?)", (now, now))
t1 = st.q("SELECT MAX(id) m FROM threads")[0]["m"]
j1 = st.add_job(None, "물 주기 일", "물 주기 일", "정원", [], status="done")
st.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (j1, t1, now))
j2 = st.add_job(None, "옛 일", "옛 일", "책", [], status="done")
st.x("UPDATE jobs SET topic='책' WHERE id=?", (j2,))
aid = st.add_ask("write_work", "정원 파일 고치기", "x", "정원", job_id=j1) if "job_id" in st.add_ask.__code__.co_varnames else None
if aid is None:
    st.x("INSERT INTO asks(job_id,kind,title,what,status,created) VALUES(?,?,?,?,?,?)", (j1, "perm", "정원 파일", "x", "pending", now))
    aid = st.q("SELECT MAX(id) m FROM asks")[0]["m"]
check("where: 일 번호 → 줄의 프로젝트", notice.where(st, "done", {"id": j1}) == ("정원", t1))
check("where: 줄 없는 옛 일은 topic", notice.where(st, "failed", {"id": j2}) == ("책", None))
check("where: 물음 번호 → 일 → 줄", notice.where(st, "ask", {"id": aid}) == ("정원", t1))
c, out = call(r"/notify/mute", "POST", {"project": "정원"})
check("정원 조용히", c == 200 and out["mute"]["projects"] == ["정원"], (c, out))
check("정원 끝남 안 보냄", P.plan("done", "물 주기 일", "", {"level": 4, "id": j1}, now + 2000) is None)
check("정원 문제도 안 보냄", P.plan("failed", "물 주기 일", "", {"level": 3, "id": j1}, now) is None)
check("정원 물음(내 차례)은 보냄", P.plan("ask", "정원 파일", "", {"level": 1, "id": aid}, now))
check("다른 프로젝트 끝남은 보냄", P.plan("done", "옛 일", "", {"level": 4, "id": j2}, now + 3000))
call(r"/notify/mute", "POST", {"project": "정원", "on": False})
c, out = call(r"/notify/mute", "POST", {"thread": t1})
check("줄 하나 조용히", out["mute"] == {"projects": [], "threads": [t1]}, out)
check("그 줄 끝남 안 보냄", P.plan("done", "물 주기 일", "", {"level": 4, "id": j1}, now + 4000) is None)
call(r"/notify/mute", "POST", {"thread": t1, "on": False})
check("풀면 다시 보냄", P.plan("done", "물 주기 일", "", {"level": 4, "id": j1}, now + 5000))
c, out = call(r"/notify/mute", "POST", {})
check("무엇을 조용히 할지 없으면 400", c == 400, (c, out))

print("5. 기기별 내 차례만(574)")
P._save([{"token": "a" * 64, "env": "production", "at": 1}, {"token": "b" * 64, "env": "production", "at": 1}])
c, out = call(r"/push/device", "POST", {"device": "b" * 64, "take": "me"})
check("b 기기는 내 차례만", c == 200 and out["take"] == "me", (c, out))
c, out = call(r"/push/device", "GET", None, {"device": ["b" * 64]})
check("다시 읽기", out["take"] == "me", out)
check("모르는 기기는 all", call(r"/push/device", "GET", None, {"device": ["c" * 64]})[1]["take"] == "all")
sent = []
P.post_fn = lambda tok, env, note: (sent.append(tok), (200, ""))[1]
note = P.plan("done", "옛 일", "", {"level": 4, "id": j2}, now + 6000)
n = P.deliver(note)
check("끝남은 a 에만", n == 1 and sent == ["a" * 64], sent)
check("건너뛴 기기는 목록에서 안 지움", len(P.devices()) == 2)
sent.clear()
n = P.deliver(P.plan("ask", "가", "", {"level": 1, "id": 9}, now))
check("내 차례는 둘 다", n == 2 and sorted(sent) == ["a" * 64, "b" * 64], sent)
call(r"/push/device", "POST", {"device": "a" * 64, "take": "me"})
sent.clear()
P.last = {"ok": True, "why": "", "at": 0}
n = P.deliver(P.plan("done", "옛 일", "", {"level": 4, "id": j2}, now + 7000))
check("둘 다 내 차례만이면 끝남은 아무 데도 안 가고, '보내지 못했어요'로 바뀌지 않음", n == 0 and sent == [] and P.last["ok"] is True, P.last)
c, out = call(r"/push/device", "POST", {"device": "a" * 64, "take": "few"})
check("take 값 400", c == 400, (c, out))
import link  # noqa: E402
check("폰 연결(link)에도 skip 이 넘어감", "skip" in link.from_note.__code__.co_varnames)

print("6. 보는 줄(577)")
P.post_fn = lambda tok, env, note: (200, "")
P._idle = (0, 0)
P.idle_fn = lambda: 5.0
P.recent_done = []
presence.note("mac-1", True, None, "mac", now=time.time())
check("Mac 앞에서 Mac 앱을 보면 폰 푸시 안 함", P.plan("done", "가", "", {"level": 4}, time.time()) is None)
P._idle = (0, 0)
P.idle_fn = lambda: 900.0
P.recent_done = []
check("Mac 앱 창만 열어 두고 자리 뜨면 폰으로 감", P.plan("done", "가", "", {"level": 4}, time.time()))
presence.note("phone-1", True, t1, "ios", now=time.time())
check("폰으로 보고 있으면 안 보냄", P.plan("done", "가", "", {"level": 4}, time.time()) is None)
check("watching(thread=) 는 그 줄만", presence.watching(thread=t1) and not presence.watching(thread=t1 + 99))
check("state.notice.viewing 에 보는 줄", notice.state()["viewing"] == [t1], notice.state()["viewing"])
c, out = call(r"/presence", "GET")
check("GET /presence threads", out["threads"] == [t1], out)
presence.note("phone-1", False, None, "ios", now=time.time())
presence.note("mac-1", False, None, "mac", now=time.time())

print("7. 다시 안 읽음으로(583)")
notifseen.mark(st, "2026-12-11 09:00:00", [1, 2])
c, out = call(r"/notif/unseen", "POST", {"key": "done:%d" % j1})
check("안 읽음으로", c == 200 and out["unread"] == ["done:%d" % j1] and out["changed"], out)
c, out = call(r"/notif/unseen", "POST", {"key": "done:%d" % j1})
check("두 번 해도 하나", out["unread"] == ["done:%d" % j1] and not out["changed"], out)
c, out = call(r"/notif/seen", "POST", {"at": "2026-12-11 10:00:00"})
check("읽음 시각만 올려서는 안 빠짐", out["unread"] == ["done:%d" % j1] and out["at"] == "2026-12-11 10:00:00", out)
c, out = call(r"/notif/seen", "POST", {"keys": ["done:%d" % j1]})
check("keys 로 읽으면 빠짐", out["unread"] == [] and out["changed"], out)
c, out = call(r"/notif/unseen", "POST", {"key": "../etc"})
check("이상한 열쇠 400", c == 400, (c, out))
c, out = call(r"/notif/seen", "POST", {"keys": "x"})
check("keys 는 목록만", c == 400, (c, out))
check("get 에 unread 칸", "unread" in notifseen.get(st))
print("통과 %d" % ok_n)
