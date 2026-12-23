#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217 묶음 3: 푸시 기준.
- 내 차례(등급 1)는 그대로, 같은 줄의 내 차례·끝남은 한 collapse-id(줄 열쇠)
- 끝남은 같은 열쇠로 10분에 한 번, 같은 줄이 10분 안에 내 차례로 울렸으면 끝남은 안 울림
- 할 일 없는 경고는 그날 그 열쇠로 처음만
- 소식·보고·등급 6 은 울리지 않음(notify.ring 에 적은 것만), 소식 묶음 thread-id 는 news
- 뒤처리 일의 끝남은 울리지 않음, 밖 Claude·Codex 끝남은 끝남처럼 10분 한 번
바깥으로는 아무것도 보내지 않는다(보내기는 가짜). python3 tests/pushgate_1217_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="pushgate1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)


def conf(notify):
    with open(DATA + "/config.json", "w") as f:
        json.dump({"notify": notify}, f)
    config.reload()


with open(DATA + "/config.json", "w") as f:
    json.dump({"notify": {"quiet": ""}}, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import config, notifkey, presence, pushlog  # noqa: E402
from store import Store  # noqa: E402
from channels import apns  # noqa: E402

presence.watching = lambda now, mac_away=None: False
st = Store(DATA + "/plop.db")
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref))")
p = apns.Push()
p.store = st
p.idle_fn = lambda: 1e9                       # Mac 안 씀
p.devices = lambda: [{"token": "a" * 64, "env": "production"}]
p.ready = lambda: True
p.badge = lambda: None
sent = []
p.post_fn = lambda tok, env, note: (sent.append(note) or (200, ""))

now = time.time()
st.x("INSERT INTO threads(project,title,state,created,updated) VALUES('정원','물 주기','open',?,?)", (now, now))
t1 = st.q("SELECT max(id) AS i FROM threads")[0]["i"]
j1 = st.add_job(None, "물 주기 일", "물 주기 일", "정원", [], status="done")
st.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (j1, t1, now))
j2 = st.add_job(None, "다른 일", "다른 일", "", [], status="done")
st.add_ask("perm", "고칠까요", "", "worker", job_id=j1, blocking=False)
a1 = st.q("SELECT max(id) AS i FROM asks")[0]["i"]

# 1. 같은 줄: 내 차례 → 끝남은 안 울림, 둘 다 줄 열쇠
assert p.send("ask", "고칠까요", "", {"id": a1, "level": 1, "nid": "ask-%d" % a1}) == 1
assert sent[-1]["collapse"] == "t:%d" % t1, sent[-1]["collapse"]
assert p.send("ask", "고칠까요", "", {"id": a1, "level": 1, "nid": "ask-%d" % a1}) == 1, "내 차례는 되풀이돼도 그대로"
assert p.send("done", "물 주기 일", "", {"id": j1, "level": 4, "nid": "done-%d" % j1}) == 0
assert pushlog.read(1)[-1]["why"] == "내 차례 뒤 끝남", pushlog.read(1)[-1]

# 2. 줄 없는 끝남: 같은 열쇠는 10분에 한 번, 10분 지나면 다시
n0 = len(sent)
assert p.send("done", "다른 일", "", {"id": j2, "level": 4, "nid": "done-%d" % j2}) == 1
assert p.send("done", "다른 일", "", {"id": j2, "level": 4, "nid": "done-%d" % j2}) == 0
assert pushlog.read(1)[-1]["why"] == "10분 안 되풀이"
k = notifkey.GATE.push_key("done", {"id": j2}, "다른 일", "", now)
notifkey.GATE.sent[k] = (now - 700, "done")
assert p.send("done", "다른 일", "", {"id": j2, "level": 4, "nid": "done-%d" % j2}) == 1
assert len(sent) == n0 + 2

# 3. 할 일 없는 경고: 그날 처음만(숫자만 다른 글도 같은 열쇠)
assert p.send("msg", "서버 감시", "책장 · 꺼졌어요 3분", {"id": 50, "level": 3, "kind": "alert", "agent": "servers", "nid": "a-50"}) == 1
assert p.send("msg", "서버 감시", "책장 · 꺼졌어요 12분", {"id": 51, "level": 3, "kind": "alert", "agent": "servers", "nid": "a-51"}) == 0
assert pushlog.read(1)[-1]["why"] == "오늘 이미 같은 경고"
# 바꿔 쓰기(소리 없이 앞 알림을 바꿈)는 거르지 않는다
assert p.send("msg", "서버 감시", "책장 · 다시 켜졌어요", {"level": 5, "rewrite": True, "nid": "srv-web", "agent": "servers"}) == 1

# 4. 소식·보고는 울리지 않음. 소식 묶음은 news
assert p.send("msg", "정리", "어제 받은 글 12개", {"id": 60, "level": 6, "agent": "classroom", "nid": "m-60"}) == 0
assert pushlog.read(1)[-1]["why"] == "소식은 울리지 않음"
assert p.send("msg", "정리", "보고서 만들었어요", {"id": 61, "level": 4, "agent": "tidy", "nid": "m-61"}) == 0
# notify.ring 에 적은 것만 울림
conf({"quiet": "", "ring": [{"agent": "classroom", "re": "^좋은 아침"}]})
assert p.send("msg", "교실", "좋은 아침이에요", {"id": 62, "level": 6, "agent": "classroom", "nid": "m-62"}) == 1
assert sent[-1]["payload"]["aps"]["thread-id"] == "news", sent[-1]["payload"]["aps"]
assert p.send("msg", "교실", "다른 소식", {"id": 63, "level": 6, "agent": "classroom", "nid": "m-63"}) == 0
assert notifkey.rings("classroom", "좋은 아침이에요", []) is False, "빈 목록이면 아무것도 안 울림"
conf({"quiet": ""})

# 5. 밖 Claude·Codex 끝남: 끝남처럼 10분 한 번
assert p.send("msg", "Codex", "끝났어요", {"id": 70, "level": 4, "agent": "codex", "nid": "m-70"}) == 1
assert p.send("msg", "Codex", "끝났어요", {"id": 71, "level": 4, "agent": "codex", "nid": "m-71"}) == 0

# 6. 뒤처리 일의 끝남은 울리지 않음
notifkey.aftercare("delivery_test")
j3 = st.add_job(None, "배포 확인", "배포 확인", "", [], status="done", kind="delivery_test")
assert p.send("done", "배포 확인", "", {"id": j3, "level": 4, "nid": "done-%d" % j3}) == 0
assert pushlog.read(1)[-1]["why"] == "뒤처리 일"

# 7. plan 은 미리 보기: 몇 번 불러도 열쇠에 안 적힘
q = time.time()
assert p.plan("done", "새 일", "", {"level": 4, "nid": "d-x"}, q) and p.plan("done", "새 일", "", {"level": 4, "nid": "d-x"}, q)

print("pushgate_1217_test ok")
