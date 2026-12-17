#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""use2-1211: 사용량 읽기 꼴(397)·선불 잔액(398)·읽기 끄기(399)·자동화 한 번에 드는 양(409).
진짜 키체인·바깥·AI 없음. python3 tests/use2_1211_test.py"""
import json, os, sys, tempfile, threading, time, types
from datetime import datetime, timedelta
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="use2-1211-"))
os.makedirs(T + "/data")
json.dump({"usage": {"low_balance": 2}}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0",
                  HUB_SCHED_TICK="3600", HUB_KEYBOX_STORE=T + "/store")
SEEN = []


class Up(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_GET(self):
        h = {k.lower(): v for k, v in self.headers.items()}
        SEEN.append((self.path, h.get("authorization", "")))
        if self.path == "/api/v1/credits":
            code, out = 200, {"data": {"total_credits": 20, "total_usage": 8.5}}
        elif self.path == "/user/balance":
            code, out = 200, {"is_available": True, "balance_infos": [{"currency": "USD", "total_balance": "0.80"}]}
        elif self.path == "/v1/models":
            code, out = 200, {"data": []}
        else:
            code, out = 404, {}
        b = json.dumps(out).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)


up = ThreadingHTTPServer(("127.0.0.1", 0), Up)
threading.Thread(target=up.serve_forever, daemon=True).start()
os.environ["HUB_KEYLEND_TEST_UPSTREAM"] = "127.0.0.1:%d" % up.server_address[1]
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, keybox, keylend, aiusage, usage, schedule  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)

print("1. 사용량 읽기 꼴 (397)")
script = T + "/u.py"
open(script, "w").write('import json; print(json.dumps({"plan": "Pro", "windows": [{"name": "하루", "pct": 41.6, "reset": "2030-01-01T00:00:00Z"}, {"name": "x"}]}))')
eng = types.SimpleNamespace(type="newai", name="newai", conf={"usage_cmd": [sys.executable, script]})
got = aiusage._ask(eng)
check("usage_cmd 의 JSON 읽기", got["plan"] == "Pro" and len(got["windows"]) == 1 and got["windows"][0]["pct"] == 42 and got["windows"][0]["reset"], got)
check("읽을 수 있는 AI", aiusage._reads(eng) and not aiusage._reads(types.SimpleNamespace(type="other", conf={})))
aiusage.SOURCES["other"] = lambda e, p, f: {"windows": [aiusage._win("이번 주", 10)]}
check("SOURCES 에 더한 종류", aiusage._ask(types.SimpleNamespace(type="other", conf={}))["windows"][0]["pct"] == 10
      and aiusage._reads(types.SimpleNamespace(type="other", conf={})))
check("옛 종류는 그대로", aiusage._reads(types.SimpleNamespace(type="agy", conf={})))

print("2. 사용량 읽기 끄기 (399)")
routes = []
Bad = type("Bad", (Exception,), {"__init__": lambda self, c, m: Exception.__init__(self, c, m)})
usage.install_refresh(st, types.SimpleNamespace(clear_cooldown=lambda e=None: {}), routes, Bad)
R = {(p, m): f for p, m, f in routes}


class H:
    def __init__(self, d=None, command="GET"):
        self.d, self.command = d or {}, command

    def body(self):
        return dict(self.d)


check("처음은 읽음", R[(r"/usage/settings", "GET")](H(), {})["read"] is True)
out = R[(r"/usage/settings", "POST")](H({"read": False}, "POST"), {})
check("끄기", out["read"] is False and "어림" in out["say"] and aiusage.read_off(st), out)
import engines  # noqa: E402
was = engines.confs
engines.confs = lambda: (_ for _ in ()).throw(AssertionError("읽으면 안 됨"))
try:
    aiusage.refresh(st)
    check("꺼 두면 묻지 않음", True)
finally:
    engines.confs = was
b = usage.build(st)
check("state.usage.read_off", b.get("read_off") is True, {k: b[k] for k in b if k in ("read_off", "est")})
try:
    R[(r"/usage/settings", "POST")](H({"read": "no"}, "POST"), {})
    check("틀린 값 400", False)
except Bad as e:
    check("틀린 값 400", e.args[0] == 400)
R[(r"/usage/settings", "POST")](H({"read": True}, "POST"), {})
check("다시 켜기", not aiusage.read_off(st) and "read_off" not in usage.build(st))

print("3. 선불 잔액 (398)")
keybox.put("OPENROUTER_KEY", "sk-or-aaaaaaaaaaaaaaaa1111", hosts=["openrouter.ai"])
keybox.put("DEEPSEEK", "sk-dsbbbbbbbbbbbbbbbb2222", hosts=[])
keybox.put("OPENAI_X", "sk-cccccccccccccccccc3333", hosts=["api.openai.com"])
keylend.refresh_balances(force=True)
bal = {b["key"]: b for b in keylend.balances()}
check("잔액 읽는 곳만", set(bal) == {"OPENROUTER_KEY", "DEEPSEEK"}, bal)
check("openrouter: 넣은 돈 − 쓴 돈", bal["OPENROUTER_KEY"]["left"] == 11.5 and bal["OPENROUTER_KEY"]["unit"] == "$" and not bal["OPENROUTER_KEY"]["low"])
check("deepseek(이름으로 곳 짐작)·모자람", bal["DEEPSEEK"]["left"] == 0.8 and bal["DEEPSEEK"]["low"], bal["DEEPSEEK"])
check("키 값은 목록에 안 남음", "sk-or-aaaa" not in open(T + "/data/keybox.json").read())
check("Bearer 로 물음", any(p == "/api/v1/credits" and a.startswith("Bearer ") for p, a in SEEN), SEEN)
probs = keylend.balance_problems()
check("모자란 것만 문제 줄", [p["id"] for p in probs] == ["balance:DEEPSEEK"] and probs[0]["kind"] == "money" and "0.8" in probs[0]["say"], probs)
import diag  # noqa: E402
check("진단 문제에 붙음", keylend.balance_problems in diag.EXTRA)
check("사용량 화면에 잔액", len(usage.build(st).get("balances") or []) == 2)
n = len(SEEN)
keylend.refresh_balances()
check("6시간 안에는 다시 안 물음", len(SEEN) == n)
keylend._TEST_AT.clear()
check("키 시험은 그대로", keylend.test_key("OPENAI_X")["ok"] is True)

print("4. 자동화 한 번에 드는 양·건강 (409)")


class FakeWorker:
    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        eid = st.add_entry(text, src)
        jid = st.add_job(eid, text, text[:30], "work", [], status="queued")
        return {"parts": [{"id": jid}]}


import workmore  # noqa: E402  진짜처럼 차례 기록은 workmore 가
schedule.Scheduler.fire = workmore._fire(schedule.Scheduler.fire)
sch = schedule.Scheduler(st, FakeWorker(), tick=3600)
sid = sch.add("뉴스 요약해 줘", {"type": "daily", "at": "09:00"}, datetime.now() + timedelta(hours=1), "매일 오전 9시")["id"]
check("돌기 전엔 없음", "cost" not in sch.public(sch.row(sid)))
for tok in (30000, 50000):
    sch.fire(sch.row(sid))
    jid = json.loads(sch.row(sid)["last_ref"])["jobs"][0]
    st.x("INSERT INTO runs(job_id,kind,started,finished,input_tokens,output_tokens,cost) VALUES(?,?,?,?,?,?,?)", (jid, "work", time.time(), time.time(), tok, 0, 0))
    st.x("UPDATE jobs SET status='done' WHERE id=?", (jid,))
sch._costc = {}
p = sch.public(sch.row(sid))
check("한 번에 드는 양(값 없으면 토큰)", p["cost"]["tokens"] == 40000 and p["cost"]["say"] == "한 번에 약 4만 토큰 써요" and p["health"] == "ok", p)
import estimate  # noqa: E402
was_cal = estimate.calib
estimate.calib = lambda s, k: {"k": 2.0, "n": 5, "src": "measured"}
st.x("UPDATE runs SET cost=0.6")
sch._costc = {}
p = sch.public(sch.row(sid))
check("한도 % 로", p["cost"]["pct"] == 1.2 and p["cost"]["say"] == "한 번에 이번 주 한도 약 1.2% 써요", p["cost"])
estimate.calib = was_cal
st.x("UPDATE jobs SET status='failed' WHERE id=?", (jid,))
sch._costc = {}
check("실패면 health failed", sch.public(sch.row(sid))["health"] == "failed")

print("통과 %d" % ok_n)
