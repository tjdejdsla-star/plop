#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""확인 카드 푸시: 같은 일은 10분에 한 번만 울린다.
- 10분 안에 또 뜬 카드는 소리 없이 바꿔 쓰고, 10분 답이 없으면 한 번만 더 울린다(같은 일의 카드는 합쳐서)
- 답했거나 저절로 허용된 카드는 울리지 않는다. 줄도 일도 없는 카드는 늘 울린다
- 서버를 다시 켜도 셈이 이어지고, 밀린 카드가 한꺼번에 울리지 않는다
시계와 보내기는 가짜다. 바깥으로는 아무것도 보내지 않는다. python3 tests/ask_once_1224_test.py"""
import json, os, sys, tempfile, types

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.realpath(tempfile.mkdtemp(prefix="askonce1224-")) + "/data"
os.makedirs(DATA)


def conf(**notify):
    with open(DATA + "/config.json", "w") as f:
        json.dump({"notify": dict({"quiet": ""}, **notify)}, f)
    config.reload()


with open(DATA + "/config.json", "w") as f:
    f.write("{}")
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import config, notice, notifkey, presence, pushlog  # noqa: E402
import store as storemod  # noqa: E402
from channels import apns  # noqa: E402
import dispatch, flow, preview  # noqa: E402

conf()
import time as real  # noqa: E402
clock = real.time()
fake = types.SimpleNamespace(**{k: getattr(real, k) for k in ("sleep", "strftime", "localtime", "monotonic")}, time=lambda: clock)
apns.time = fake
storemod.time = types.SimpleNamespace(**{k: getattr(real, k) for k in dir(real) if k[0] != "_" and k != "time"}, time=lambda: clock)
looking = False
presence.watching = lambda now, mac_away=None: looking
st = storemod.Store(DATA + "/plop.db")
dispatch.ensure(st)
flow.ensure(st)
sent = []


def boot():
    """새로 켠 서버처럼: 메모리에 있던 것은 모두 사라지고 store 만 남는다."""
    p = apns.Push()
    p.store, p.idle_fn, p.ready, p.badge = st, (lambda: 1e9), (lambda: True), (lambda: None)
    p.devices = lambda: [{"token": "a" * 64, "env": "production"}]
    p.post_fn = lambda tok, env, note: (sent.append(note) or (200, ""))
    notifkey.GATE = notifkey.Gate()
    return p


p = boot()
st.notify = lambda kind, title, text, extra=None: p.send(kind, title, text, extra or {})


def job(thread=True):
    j = st.add_job(None, "일", "일", "", [], status="running")
    if thread:
        t = st.x("INSERT INTO threads(title,state,created,updated) VALUES('줄','open',?,?)", (clock, clock))
        st.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES('job',?,?,?)", (j, t, clock))
    return j


def ask(j, title="해도 될까요", timeout=9000, **k):
    return st.add_ask("명령", title, "ls", "일", job_id=j, timeout=timeout, **k)


def go(minutes):
    """시계를 돌리며 1분마다 살핀다."""
    global clock
    for _ in range(minutes):
        clock += 60
        p.warn_closing(clock)


def loud():
    """그동안 울린 수. 셈은 비운다."""
    n = sum(1 for x in sent if "sound" in x["payload"].get("aps", {}))
    sent.clear()
    return n


def clean():
    global clock
    for r in st.q("SELECT id FROM asks WHERE status='pending'"):
        st.decide(r["id"], True)
    clock += 3600
    p.warn_closing(clock)
    sent.clear()


# 1. 잇달은 물음: 첫 장만 울리고 나머지는 같은 자리에 소리 없이
j = job()
ask(j)
assert sent[-1]["payload"]["aps"]["sound"] == apns.SOUND[1] and sent[-1]["payload"]["aps"]["interruption-level"] == "active"
go(3)
b = ask(j, "두 번째")
aps = sent[-1]["payload"]["aps"]
assert "sound" not in aps and aps["interruption-level"] == "passive" and aps["alert"]["subtitle"] == "두 번째", aps
assert sent[0]["collapse"] == sent[-1]["collapse"] and sent[-1]["payload"]["nid"] == "ask-%d" % b
assert pushlog.read(1)[-1]["sent"] and pushlog.read(1)[-1]["why"] == "같은 일이라 소리 없이"
assert loud() == 1

# 2. 여러 장이 10분 답이 없으면 합쳐서 한 번만, 그 뒤로는 안 울림. 5분 뒤 닫혀요는 소리 없이
go(6)
assert loud() == 0
go(1)
assert len(sent) == 1 and sent[0]["payload"]["nid"] == "ask-%d" % b
assert pushlog.read(1)[-1]["why"] == "10분 답 없어 다시 울림"
assert loud() == 1
go(130)
assert loud() == 0
go(12)
assert [x["payload"]["aps"]["alert"]["title"] for x in sent] == ["5분 뒤 닫혀요"] * 2 and loud() == 0
clean()

# 2-1. 먼저 뜬 카드가 나중에 닫혀도 저마다 닫히기 전에 한 번 알린다(소리는 합쳐서)
j = job()
ask(j, timeout=1500), ask(j, timeout=1400)
go(24)
assert sum(x["payload"]["aps"]["alert"]["title"] == "5분 뒤 닫혀요" for x in sent) == 2 and loud() == 2
clean()

# 3. 10분 뒤 새 물음은 다시 울림
j = job()
st.decide(ask(j), True)
go(11)
ask(j)
assert loud() == 2
clean()

# 4. 답하면 안 울림(처음 울린 것도, 소리 없이 뜬 것도)
j = job()
a, b = ask(j), ask(j)
st.decide(a, True)
st.decide(b, False)
go(30)
assert loud() == 1
clean()

# 5. 줄이 없으면 일 번호로 묶는다. 다른 일은 따로 울린다
j, k = job(False), job(False)
ask(j), ask(j), ask(k)
assert loud() == 2
go(10)
assert loud() == 2, "일마다 한 번씩"
clean()

# 6. 줄도 일도 없는 카드는 지금 그대로: 늘 울리고, 닫히기 5분 전에 한 번 더
ask(None, timeout=1800), ask(None, timeout=9000)
assert loud() == 2
go(24)
assert loud() == 0
go(4)
assert loud() == 1
clean()

# 7. 저절로 허용된 카드는 아무 통로로도 알리지 않는다. 보내기 전에 답한 카드도 안 보냄
j = job()
preview._SRV["srv"], preview._super, was = types.SimpleNamespace(STORE=st), (lambda jid: True), preview._super
assert preview.mac_ok(j, ["computer-use"]) is True
assert loud() == 0 and not [x for x in pushlog.read(1) if x["title"] == "Mac 앱 조작"]
assert st.q("SELECT status FROM asks WHERE title='Mac 앱 조작'")[0]["status"] == "allowed", "기록은 남음"
preview._super = was
a = ask(j, tell=False)
st.decide(a, True)
assert p.send("ask", "늦은 카드", "", {"id": a, "level": 1}) == 0 and pushlog.read(1)[-1]["why"] == "이미 답한 카드"
clean()

# 8. 다시 켠 뒤: 셈이 이어진다
j = job()
ask(j)
go(4)
p = boot()
ask(j)
assert loud() == 1, "켜기 전에 울린 것을 기억함"
go(6)
assert loud() == 1
p = boot()
go(30)
assert loud() == 0, "이미 다시 울린 카드는 켜도 안 울림"
clean()

# 9. 오래 꺼져 있다 켜지면 밀린 카드가 여럿이어도 한 번만
for _ in range(3):
    ask(job())
assert loud() == 3
clock += 7200
p = boot()
go(5)
assert loud() == 1
clean()

# 10. 이 규칙이 처음 켜질 때 이미 오래 기다린 카드는 안 울리고, 막 뜬 카드는 놓치지 않는다
ask(job())
clock += 1200
ask(job())
st.x("DELETE FROM kv WHERE k=?", (notifkey.ASK_KV,))
sent.clear()
p = boot()
go(5)
assert loud() == 0
go(5)
assert loud() == 1
clean()

# 11. 보고 있으면 안 울리고, 화면을 닫은 뒤에도 답이 없으면 한 번
looking = True
ask(job())
go(15)
assert not sent
looking = False
go(20)
assert loud() == 1
clean()

# 12. 보내지 못했으면 다시 울린 것으로 치지 않는다
j = job()
ask(j)
sent.clear()
ok, p.post_fn = p.post_fn, lambda tok, env, note: (0, "끊김")
go(10)
p.post_fn = ok
go(11)
assert loud() == 1
clean()

# 13. 받는 사람이 든 줄은 다시 울릴 때도 잠금 화면에 싣지 않는다
ask(job(), more={"say": "비밀 주소", "plain": {"line": "비밀 주소로 보내요", "shut": True}})
go(10)
assert sent and not any("비밀" in json.dumps(x, ensure_ascii=False) for x in sent)
clean()

# 14. 끄면 예전 그대로: 늘 울리고 10분 뒤 다시 울림 없음
conf(ask_once=False)
assert notice.prefs()["ask_once"] is False
j = job()
ask(j), ask(j)
go(20)
assert loud() == 2
print("ask_once_1224_test ok")
