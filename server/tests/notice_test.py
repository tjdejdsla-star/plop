#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-246 알림 등급·아이폰 푸시 시험 (설계 플롭-242). 바깥으로는 아무것도 보내지 않는다(보내기는 가짜로 바꿔 끼움).
python3 tests/notice_test.py  (몇 초)"""
import json, os, subprocess, sys, tempfile, time, urllib.request
from datetime import datetime, timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop246-"))
DATA = tmp + "/data"
os.makedirs(DATA + "/secrets")
CONF = {"apns": {"team_id": "ABCDE12345"}, "notify": {"quiet": ""}}
with open(DATA + "/config.json", "w") as f:
    json.dump(CONF, f)
KEY = DATA + "/secrets/AuthKey_TESTKEY123.p8"
subprocess.run(["/usr/bin/openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", tmp + "/ec.pem"], check=True)
subprocess.run(["/usr/bin/openssl", "pkcs8", "-topk8", "-nocrypt", "-in", tmp + "/ec.pem", "-out", KEY], check=True)
subprocess.run(["/usr/bin/openssl", "ec", "-in", tmp + "/ec.pem", "-pubout", "-out", tmp + "/pub.pem"], check=True, capture_output=True)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json")
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
import config, notice, store as storemod  # noqa: E402
from channels import apns, Channel  # noqa: E402

def conf(**kw):
    CONF.update(kw)
    with open(DATA + "/config.json", "w") as f:
        json.dump(CONF, f)
    config.reload()

# ---- 1. 등급 (설계 1장)
L = storemod.msg_level
assert L("ask", True, False) == 1 and L("info", True, False) == 1
assert L("alert", False, False, 2) == 2 and L("alert", False, False) == 3
assert L("report", False, False) == 4 and L("report", False, True) == 5
assert L("info", False, False) == 6 and L("info", False, False, 6) == 6 and L("info", False, True) == 5, "828: 등급 없는 말은 소식(6), 끝남(4) 아님"
st = storemod.Store(tmp + "/plop.db")
import dispatch, flow  # noqa: E402  notif-1217: 배지는 flow.inbox 의 내 차례 숫자라 줄 표가 있어야 함
dispatch.ensure(st)
flow.ensure(st)
got = []
st.notify_fns.append(lambda k, t, x, e: got.append((k, t, x, e)))
mid = st.msg_send("plop", "지금 할까요?", kind="ask", options=["지금 하기", "넘어가기"], wait=True, label="플롭")
assert got[-1][0] == "msg" and got[-1][3]["level"] == 1 and got[-1][3]["nid"] == "msg-%d" % mid and got[-1][3]["open"] == "agent:plop"
st.msg_send("plop", "알림: 약 먹기", kind="alert", level=2, open="talk")
assert got[-1][3]["level"] == 2 and got[-1][3]["open"] == "talk"
n = len(got)
st.msg_send("plop", "하루 정리", kind="report", quiet=True)
assert len(got) == n, "조용한 보고는 바깥 알림 없음"
st.msg_send("servers", "책장 · 꺼졌어요", kind="alert", level=3, nid="srv-web")
assert got[-1][3]["level"] == 3 and got[-1][3]["rewrite"] and got[-1][3]["nid"] == "srv-web"
pub = st.msg_list()
assert [m for m in pub if m["id"] == mid][0]["level"] == 1
assert any(m.get("nid") == "srv-web" and m["level"] == 3 for m in pub)
st.msg_reply("plop", "지금", reply_to=mid)
assert any(k == "clear" and e["nids"] == ["msg-%d" % mid] for k, _, _, e in got), "답하면 다른 기기 알림 지우기"
aid = st.add_ask("write_work", "화면 파일 고치기", "cp a b && sed -i x web/index.html", "숲 개편", more={"say": "화면 파일을 고치려 해요"})
e = got[-1][3]
assert got[-1][0] == "ask" and e["level"] == 1 and e["open"] == "ask:%d" % aid and e["say"] == "화면 파일을 고치려 해요"
st.decide(aid, True)
assert got[-1][0] == "clear" and got[-1][3]["nids"] == ["ask-%d" % aid]

# ---- 2. 바깥 통로 기본은 등급 1~3 (텔레그램 등)
ch = Channel("t", {})
assert ch.wants("ask", {"level": 1}) and ch.wants("msg", {"level": 3}) and not ch.wants("done", {"level": 4})
assert ch.wants("msg", {"level": 5, "rewrite": True}) and not ch.wants("clear", {"level": 1})
assert Channel("t", {"events": ["done"]}).wants("done", {"level": 4})

# ---- 3. 열쇠로 만든 표(JWT)가 Apple 이 확인하는 방식(ES256)으로 맞게 서명되는가
P = apns.PUSH
P.store = st
assert P.ready() and apns.team_id() == "ABCDE12345"
tok = P.jwt()
h, c, s = tok.split(".")
pad = lambda x: x + "=" * (-len(x) % 4)
import base64  # noqa: E402
assert json.loads(base64.urlsafe_b64decode(pad(h))) == {"alg": "ES256", "kid": "TESTKEY123"}
assert json.loads(base64.urlsafe_b64decode(pad(c)))["iss"] == "ABCDE12345"
raw = base64.urlsafe_b64decode(pad(s))
assert len(raw) == 64
def der(v):
    v = v.lstrip(b"\0")
    v = b"\0" + v if v[0] & 0x80 else v
    return b"\x02" + bytes([len(v)]) + v
sig = der(raw[:32]) + der(raw[32:])
with open(tmp + "/sig.der", "wb") as f:
    f.write(b"\x30" + bytes([len(sig)]) + sig)
v = subprocess.run(["/usr/bin/openssl", "dgst", "-sha256", "-verify", tmp + "/pub.pem", "-signature", tmp + "/sig.der"],
                   input=(h + "." + c).encode(), capture_output=True)
assert v.returncode == 0 and b"Verified OK" in v.stdout, v.stdout

# ---- 4. 무엇을 어떻게 보내나 (설계 2·3장)
now = time.time()
P.idle_fn = lambda: 5.0          # Mac 앞에 있음
p = P.plan("ask", "화면 파일 고치기", "cp a b", {"id": 7, "level": 1, "nid": "ask-7", "open": "ask:7", "say": "화면 파일을 고치려 해요"}, now)
a = p["payload"]["aps"]
assert a["interruption-level"] == "active" and a["category"] == "HUB_ASK" and a["sound"] == "plop-n1.caf"
assert a["alert"]["body"] == "화면 파일을 고치려 해요" and "cp a b" not in json.dumps(p), "명령 원문은 잠금화면에 안 감"
assert p["payload"]["askID"] == 7 and p["collapse"] == "ask-7" and a["thread-id"] == "ask" and a["badge"] >= 0
assert "category" not in P.plan("ask", "t", "", {"id": 8, "level": 1, "mac": True}, now)["payload"]["aps"]
assert P.plan("msg", "플롭", "알림: 약", {"id": 3, "level": 2, "agent": "plop"}, now)["payload"]["aps"]["category"] == "HUB_REMIND"
assert P.plan("done", "일", "", {"level": 4}, now) is None, "맥 앞에 있으면 끝남은 아이폰에 안 보냄"
assert P.plan("failed", "일", "", {"level": 3}, now) is None
assert P.plan("msg", "플롭", "보고", {"level": 5}, now) is None and P.plan("done", "x", "", {"level": 5, "quick": True}, now) is None
P._idle = (0, 0)
P.idle_fn = lambda: 600.0        # 자리에 없음
f = P.plan("failed", "책장 글 고치기", "Traceback /Users/x", {"id": 9, "level": 3, "nid": "failed-9", "open": "job:9"}, now)
assert f and f["payload"]["aps"]["category"] == "HUB_FAILED" and "/Users" not in json.dumps(f) and f["payload"]["jobID"] == 9
r = P.plan("msg", "서버 감시", "책장 · 다시 켜졌어요", {"level": 5, "rewrite": True, "nid": "srv-web"}, now)
assert r and "sound" not in r["payload"]["aps"] and r["payload"]["aps"]["interruption-level"] == "passive" and r["collapse"] == "srv-web"
# notif-1217: 소식은 기본으로 울리지 않는다. notify.ring 에 적은 것만
assert P.plan("msg", "회의에이전트", "좋은 아침이에요", {"id": 39, "level": 6, "agent": "meeting", "nid": "msg-39"}, now) is None
conf(notify={"quiet": "", "ring": [{"agent": "meeting", "re": "^좋은 아침"}]})
# 828: 소식(6)은 끝남(4)과 섞이지 않는다 — 소리·묶음·고르기 칸이 따로
nw = P.plan("msg", "회의에이전트", "좋은 아침이에요", {"id": 40, "level": 6, "agent": "meeting", "nid": "msg-40"}, now)
na = nw["payload"]["aps"]
assert na["sound"] == "default" and na["sound"] != apns.SOUND[4] and na["thread-id"] == "news" and "category" not in na
assert nw["payload"]["level"] == 6 and nw["priority"] == 5
assert P.plan("msg", "회의에이전트", "좋은 아침이에요", {"id": 41, "agent": "meeting"}, now)["payload"]["level"] == 6, "등급 없이 온 말도 소식"
conf(notify={"quiet": "", "done": "off"})
assert notice.prefs()["news"] == "off", "소식 칸을 고른 적 없으면 끝남 칸 값을 따른다(예전 그대로)"
conf(notify={"quiet": "", "done": "off", "news": "always"})
assert P.plan("done", "일", "", {"level": 4}, now) is None and P.plan("msg", "a", "b", {"level": 6}, now), "끝남을 꺼도 소식은 온다"
conf(notify={"quiet": "", "done": "always", "news": "off"})
assert P.plan("msg", "a", "b", {"level": 6}, now) is None and P.plan("done", "일", "", {"level": 4, "nid": "done-x"}, now), "소식을 꺼도 끝남은 온다"
assert notice.state()["news"] == "off"
conf(notify={"quiet": ""})
P.recent_done = []
d1 = P.plan("done", "가", "", {"level": 4, "nid": "done-1"}, now)
d2 = P.plan("done", "나", "", {"level": 4, "nid": "done-2"}, now + 10)
d3 = P.plan("done", "다", "", {"level": 4, "nid": "done-3"}, now + 20)
assert d1["collapse"] == "done-1" and d2["collapse"] == "done-2"
assert d3["collapse"] == "done-batch" and d3["payload"]["aps"]["alert"]["title"] == "끝난 일 3개" and "가 · 나 · 다" == d3["payload"]["aps"]["alert"]["body"]
assert P.plan("done", "라", "", {"level": 4}, now + 400)["payload"]["aps"]["alert"]["title"] == "끝났어요", "2분 지나면 따로"
c = P.plan("clear", "", "", {"nids": ["ask-7"]}, now)
assert c["type"] == "background" and c["payload"] == {"aps": {"content-available": 1}, "clear": ["ask-7"]}

# ---- 5. 조용한 시간: 1·2만, 3·4는 모았다가 한 장
t = datetime.now()
conf(notify={"quiet": "%02d:00-%02d:00" % (t.hour, (t.hour + 1) % 24)})
assert notice.quiet_now() and notice.state()["quiet"]
assert P.plan("failed", "일", "", {"level": 3}, now) is None and P.plan("done", "일", "", {"level": 4}, now) is None
assert P.plan("ask", "t", "", {"level": 1, "id": 7}, now), "답 기다림은 밤에도"
assert P.held == {"failed": 1, "done": 1}
sent = []
P.post_fn = lambda tok, env, note: (sent.append((tok, env, note)), (200, ""))[1]
assert P.register("ab" * 32, "sandbox") and not P.register("nothex!", "sandbox")
assert P.flush_digest(now) == 1 and sent[-1][2]["payload"]["aps"]["alert"]["body"] == "밤사이 끝난 일 1개 · 멈춘 일 1개" and P.held == {}
conf(notify={"quiet": ""})
assert not notice.quiet_now()

# ---- 6. 보내기: 개발판·정식판 기기 번호, 지워진 기기
calls = []
def fake(tok, env, note):
    calls.append(env)
    return (400, "BadDeviceToken") if env == "sandbox" else (200, "")
P.post_fn = fake
assert P.send("ask", "t", "", {"level": 1, "id": 2}) == 1 and calls == ["sandbox", "production"]
assert P.devices()[0]["env"] == "production", "맞는 쪽을 기억함"
P.post_fn = lambda tok, env, note: (410, "Unregistered")
P.send("ask", "t", "", {"level": 1, "id": 2})
assert P.devices() == [] and P.status()["on"] is False
P.register("cd" * 32, "production")
P.post_fn = lambda tok, env, note: (403, "InvalidProviderToken")
P.send("ask", "t", "", {"level": 1, "id": 2})
assert P.status() == {"on": False, "say": "보내지 못했어요 (InvalidProviderToken)", "devices": 1, "can_test": True}
P.post_fn = lambda tok, env, note: (sent.append((tok, env, note)), (200, ""))[1]
assert P.test() == 1 and P.status()["on"] and sent[-1][2]["payload"]["aps"]["alert"]["title"] == "시험 알림이에요"

# ---- 7. 확인 카드 닫히기 5분 전 한 번 더
aid = st.add_ask("command", "명령 돌리기", "ls", "플롭", timeout=200, more={"say": "목록을 보려 해요"})
sent.clear()
P.warn_closing(time.time())
P.warn_closing(time.time())
assert len(sent) == 1 and sent[0][2]["payload"]["aps"]["alert"]["title"] == "5분 뒤 닫혀요" and sent[0][2]["collapse"] == "ask-%d" % aid
st.add_ask("command", "밖 세션", "ls", "플롭", timeout=100, more={"src": {"app": "claude"}})
P.warn_closing(time.time())
assert len(sent) == 1, "플롭 밖 세션 카드는 다시 울리지 않음"

# ---- 9. 서버 주소: 기기 알리기, 조용한 시간 고르기, state.notice
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
env = dict(os.environ, PLOP_SERVER_PORT=str(PORT), PLOP_WORK_DIR=tmp + "/Work", PLOP_CLAUDE=tmp + "/none", PLOP_AGY=tmp + "/none",
           PLOP_CODEX=tmp + "/none", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_SESSIONS_DIR=tmp + "/sessions",
           PLOP_SCHED_TICK="99999", PLOP_DATA=tmp + "/data2", PLOP_CONFIG=tmp + "/data2/config.json", PYTHONDONTWRITEBYTECODE="1")
for d in (tmp + "/Work/_AI작업실", tmp + "/sessions", tmp + "/data2"):
    os.makedirs(d, exist_ok=True)
srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
try:
    def call(path, body=None):
        req = urllib.request.Request("http://127.0.0.1:%d%s" % (PORT, path), data=json.dumps(body).encode() if body is not None else None,
                                     headers={"Content-Type": "application/json"})
        with urllib.request.urlopen(req, timeout=10) as r:
            return json.load(r)
    for _ in range(60):
        try:
            call("/health")
            break
        except Exception:
            time.sleep(0.25)
    s = call("/state")["notice"]
    assert s["span"] == "23:00-07:00" and s["push"]["on"] is False and ("키" in s["push"]["say"] or "열쇠" in s["push"]["say"]), s
    assert call("/notify/settings", {"quiet": ""})["span"] == ""
    assert call("/notify/settings", {"quiet": "22:00-07:00"})["span"] == "22:00-07:00"
    try:
        call("/notify/settings", {"quiet": "아무때나"})
        raise AssertionError("틀린 값을 받음")
    except urllib.error.HTTPError as x:
        assert x.code == 400
    assert call("/push/register", {"token": "ef" * 32, "env": "sandbox"})["ok"]
    with open(tmp + "/data2/push-devices.json") as f:
        assert json.load(f)["devices"][0]["env"] == "sandbox"
finally:
    srv.terminate()
    srv.wait(5)

# ---- 10. 진짜 보내기 부분(curl): 이 Mac 안의 가짜 Apple 서버로 머리글·본문·답 읽기를 본다
import http.server, threading  # noqa: E402
seen = {}
class Fake(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        seen["path"], seen["head"] = self.path, {k.lower(): v for k, v in self.headers.items()}
        seen["body"] = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        bad = self.path.endswith("/" + "00" * 32)
        out = json.dumps({"reason": "BadDeviceToken"}).encode() if bad else b""
        self.send_response(400 if bad else 200)
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)
    def log_message(self, *a):
        pass
fake = http.server.HTTPServer(("127.0.0.1", 0), Fake)
threading.Thread(target=fake.serve_forever, daemon=True).start()
apns.HOSTS["sandbox"] = "http://127.0.0.1:%d" % fake.server_port
P.post_fn = P._curl
note = P.plan("ask", "파일 고치기", "", {"id": 5, "level": 1, "nid": "ask-5", "open": "ask:5", "say": "고치려 해요"}, time.time())
assert P._curl("ab" * 32, "sandbox", note) == (200, "")
h = seen["head"]
assert seen["path"] == "/3/device/" + "ab" * 32 and h["authorization"].startswith("bearer ey") and h["apns-topic"] == "app.sungdong.hub"
assert h["apns-push-type"] == "alert" and h["apns-priority"] == "10" and h["apns-collapse-id"] == "ask-5"
assert seen["body"]["aps"]["alert"]["title"] == "내 차례예요" and seen["body"]["askID"] == 5
assert P._curl("00" * 32, "sandbox", note) == (400, "BadDeviceToken")
ps = subprocess.run(["ps", "-axww", "-o", "command"], capture_output=True, text=True).stdout
assert P.jwt() not in ps, "열쇠로 만든 표는 명령 줄에 보이지 않음"
fake.shutdown()
print("notice_test: 다 통과")
