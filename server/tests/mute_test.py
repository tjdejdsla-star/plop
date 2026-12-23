#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-363 답하지 않는 Gemini: 거절당한 뒤 말없이 끝내면 까닭을 알려 이어 하게 하고, 그래도 안 되면 Claude 가 이어받는다.
임시 폴더에만 쓴다 (가짜 Claude·Gemini):  PLOP_RAM_GATE=0 python3 tests/mute_test.py"""
import os, sys, tempfile, threading, time

os.environ["PLOP_RAM_GATE"] = "0"
os.environ["PLOP_REPORT_GATE"] = "0"
T = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(T))
tmp = tempfile.mkdtemp(prefix="plop363-")
os.makedirs(tmp + "/Work/_AI작업실/drafts")
os.makedirs(tmp + "/data")
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_CARDS=T + "/cards-test.json",
                  PLOP_CLAUDE=T + "/fake_claude.py", PLOP_AGY=T + "/fake_agy.py", PLOP_CODEX="/nonexistent/codex")
for f in ("fake_claude.py", "fake_agy.py"):
    os.chmod(os.path.join(T, f), 0o755)

import config, server, store, talkroute, worker  # noqa: E402
n = 0


def ok(cond, what=""):
    global n
    assert cond, what
    n += 1


conf = config.get()
BOTH, ALONE = [config._ref("claude"), config._ref("gemini")], [config._ref("gemini")]
conf["roles"] = dict(conf["roles"], work=BOTH, talk=BOTH)
config.get = lambda: conf
st = store.Store(os.path.join(tmp, "data", "plop.db"))
st.set("paused", True)
w = worker.Worker(st, "http://127.0.0.1:0")
server.STORE, server.WORKER = st, w
talkroute.install(st, w, server.ROUTES, server.Bad)
srv = server.Server(("127.0.0.1", 0), server.H)
w.plop_url = "http://127.0.0.1:%d" % srv.server_address[1]
threading.Thread(target=srv.serve_forever, daemon=True).start()


def run(raw):
    eid = st.add_entry(raw, "test")
    jid = st.add_job(eid, raw, raw, "작업실", [{"t": "하기", "who": "AI", "s": "w"}], status="queued", need="research", lvl="normal")
    st.update_job(jid, quiet=True, want="gemini")
    w.active[jid] = {"run": None, "cancel": False, "engine": None, "quick": False, "thread": None, "code": None}
    try:
        w._run(jid)
    finally:
        w.active.pop(jid, None)
    j = st.job(jid)
    j["said"] = " | ".join(x["t"] for x in (j.get("notes") or []))
    return j


# 1) 거절당한 뒤 말없이 끝냄 → 같은 대화에서 까닭을 듣고 Gemini 가 마저 한다 (한 번 더 묻기·넘기기 없이)
a = run("거절뒤멈춤 자료 조사")
ok(a["status"] == "done" and a["engine"] == "gemini" and "까닭 듣고 마저 함 비밀" in (a["summary"] or ""), (a["status"], a["engine"], a["summary"]))
ok("한 번 더 물었어요" not in a["said"] and "이어받" not in a["said"], a["said"])

# 2) 다시 물어도 말이 없음 → 끝남으로 적지 않고 Claude 가 이어받아 끝낸다
b = run("계속말없이 자료 조사")
ok(b["status"] == "done" and b["engine"] == "claude", (b["status"], b["engine"], b["said"]))
ok("Gemini: 답 없이 멈췄어요. 다음 AI 로 넘겨서" in b["said"], b["said"])
ok("답 없이 멈춰 Claude가 이어받았어요" in str(b["pick"]), b["pick"])

# 3) 답을 내기 전에 프로그램이 죽음 → 실패로 두지 않고 Claude 로
c = run("툭끊김 자료 조사")
ok(c["status"] == "done" and c["engine"] == "claude" and "끝까지 하지 못했어요" in c["said"], (c["status"], c["engine"], c["said"]))

# 4) 켜져 있는데 소식이 없음 → MUTE_SEC 뒤 끊고 Claude 로 (idle_min 15분을 기다리지 않는다)
worker.MUTE_SEC, t0 = 2, time.time()
d = run("멈춰있기 자료 조사")
ok(d["status"] == "done" and d["engine"] == "claude" and time.time() - t0 < 30, (d["status"], d["engine"], time.time() - t0, d["said"]))

# 5) 명령이 도는 중이면 MUTE_SEC 로 끊지 않는다. 넘길 AI 가 없을 때(soon=0)도 예전대로
class R:
    killed = False
    def kill(self):
        self.killed = True


for soon, tool, want in ((1, False, True), (1, True, False), (0, False, False)):
    r, beat = R(), {"at": time.time(), "idle": False, "end": False, "tool": tool}
    w._idle_guard(a["id"], r, beat, soon=soon)
    time.sleep(2.2)
    beat["end"] = True
    ok(r.killed is want, (soon, tool, r.killed))

# 6) 넘길 AI 가 없으면 끝남이 아니라 실패로, 다시 하라는 말
conf["roles"]["work"] = ALONE
e = run("계속말없이 혼자 조사")
ok(e["status"] == "failed" and "답 없이 멈췄어요" in (e["error"] or ""), (e["status"], e["error"]))
conf["roles"]["work"] = BOTH

# 7) 새 차례를 따르되 이미 실패한 계정은 건너뛴다.
class E:
    def __init__(self, name):
        self.name = name


cands = [(E("first"), "m1"), (E("second"), "m2")]
fresh = [(E("first"), "m3"), (E("new"), "m4"), (E("second"), "m2")]
w._handoff_order(cands, 0, fresh)
ok([(e.name, m) for e, m in cands] == [("first", "m1"), ("new", "m4"), ("second", "m2")], cands)

# 8) 대화: 빈 답이나 끊김이면 Claude 가 답한다
for q in ("빈답시험 안녕", "툭끊김 안녕"):
    rid = st.add_talk("hub", "", done=False)
    rid = rid if isinstance(rid, int) else rid["id"]
    w._talk(rid, q, "test", True, want="gemini")
    row = st.q("SELECT * FROM talk WHERE id=?", (rid,))[0]
    ok(row["done"] and not row["failed"] and row["engine"] == "claude" and "이어받았어요" in (row["why"] or ""), dict(row))

print("mute_test %d개 통과" % n, flush=True)
os._exit(0)
