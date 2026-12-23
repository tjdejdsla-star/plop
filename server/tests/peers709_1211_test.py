"""여러 Mac 시험(709·702): 이 프로세스 안에 상대 Mac(link 주인 + 가짜 plop)을 띄워 짝짓기·요청·넘기기. 바깥 중계 안 씀.
python3 tests/peers709_1211_test.py"""
import json, os, socket, sys, tempfile, threading, time, types
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = tempfile.mkdtemp(prefix="peers709-")
os.environ["PLOP_DATA"] = os.path.join(T, "me")
os.makedirs(os.environ["PLOP_DATA"])
sys.path.insert(0, HERE)
import link  # noqa
import peers  # noqa
OK, BAD = 0, []
def check(n, c, i=""):
    global OK
    if c: OK += 1
    else: BAD.append(n); print("실패:", n, i)
SEEN = []
class P(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def _out(self, obj, code=200):
        b = json.dumps(obj, ensure_ascii=False).encode(); self.send_response(code)
        self.send_header("Content-Type", "application/json"); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        SEEN.append((self.path, self.headers.get("X-Plop-Link")))
        if self.path == "/health": self._out({"ok": True, "worker": "idle", "version": "9.9"})
        elif self.path == "/inbox": self._out({"me": [{"id": 7, "title": "확인할 것", "sub": "물어요"}], "new": [{"id": 8, "title": "끝난 것"}]})
        else: self._out({"error": "no"}, 404)
    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0); d = json.loads(self.rfile.read(n) or b"{}")
        SEEN.append((self.path, d)); self._out({"ok": True, "parts": [{"id": 99}], "echo": d.get("text")})
fp = ThreadingHTTPServer(("127.0.0.1", 0), P); threading.Thread(target=fp.serve_forever, daemon=True).start()
def free():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close(); return p
lanp = free()
other = os.path.join(T, "other"); os.makedirs(other)
lk = link.Link(other, lambda: fp.server_address[1], "9.9", conf={"relay": False, "lan_port": lanp, "bonjour": False, "name": "작업실 Mac"})
lk.copy_of = None
lk.start()
time.sleep(0.5)
lk.start_pairing()
qr = lk.public_pairing()["qr"]
check("QR 글", qr.startswith("plop://pair#"), qr)
# QR 의 같은 Wi-Fi 자리를 127.0.0.1 로 (시험용)
qr2 = qr.split("&l=")[0] + "&l=127.0.0.1:%d" % lanp if "&l=" in qr else qr + "&l=127.0.0.1:%d" % lanp
rest = qr.split("&l=")[1].split("&", 1)[1] if "&l=" in qr and "&" in qr.split("&l=")[1] else ""
qr2 = qr2 + ("&" + rest if rest else "")
peers.my_name = lambda: "집 Mac"
try:
    p = peers.pair(qr2)
    check("짝짓기", p["name"] and p["device"], p)
except Exception as e:
    check("짝짓기", False, repr(e)); p = None
name = p["name"] if p else ""
L = peers.listing()
check("목록", L["peers"] and L["peers"][0]["online"] and L["peers"][0]["me"] == 1 and L["peers"][0]["new"] == 1 and L["peers"][0]["via"] == "lan", L)
check("상대 plop 은 link 로 받음", any(x[0] == "/health" and x[1] for x in SEEN), SEEN)
check("상대 기기 목록에 Mac 으로", any(d.get("kind") == "mac" and d.get("name") == "집 Mac" for d in lk.status()["devices"]), lk.status()["devices"])
p2 = peers.pair(qr2)   # 이미 아는 기기면 다시 짝지어도 같은 자리
check("다시 짝지어도 하나", p2["device"] == p["device"] and len(peers.peers()) == 1 and len(lk.status()["devices"]) == 1, (p2, lk.status()["devices"]))
# 702 한 목록
st = types.SimpleNamespace()
import flow
flow.inbox = lambda store, full=False: {"me": [{"id": 1, "title": "여기 것", "sub": ""}], "new": []}
E = peers.everything(st)
check("모든 Mac 한 목록", {(x["mac"], x["title"]) for x in E["items"]} >= {("집 Mac", "여기 것"), (name, "확인할 것"), (name, "끝난 것")} and E["items"][0]["phase"] == "me", E)
# 709 넘기기
out = peers.forward_capture({"text": "사진 정리해 줘", "mac": name})
check("그 Mac 으로 넘김", out.get("mac") == name and out.get("echo") == "사진 정리해 줘" and ("/capture", {"text": "사진 정리해 줘"}) in SEEN, (out, SEEN[-2:]))
check("이 Mac 이면 None", peers.forward_capture({"text": "x", "mac": "here"}) is None and peers.forward_capture({"text": "x", "mac": "집 Mac"}) is None)
w = types.SimpleNamespace(active={1: 1})
check("auto: 안 바쁘면 이 Mac", peers.pick("auto", w) is None)
w2 = types.SimpleNamespace(active={1: 1, 2: 2})
check("auto: 바쁘고 노는 Mac 있으면 그쪽", peers.pick("auto", w2) == name)
try:
    peers.pick("없는 Mac"); check("모르는 Mac", False)
except KeyError:
    check("모르는 Mac", True)
out = {}
peers.state_plus(out)
check("state.macs", out.get("macs") and out["macs"][0]["name"] == name and out["macs"][0]["online"], out)
# 상대가 지우면 끊김
did = p["device"]
lk.forget(did)
c = peers.poll_one(name)
check("지워지면 끊김 알림", c["online"] is False and "지워졌" in (c.get("error") or ""), c)
check("이 plop 에서 지우기", peers.forget(name) and not peers.peers())
st_mode = oct(os.stat(peers._path()).st_mode & 0o777)
check("키 파일 600", st_mode == "0o600", st_mode)
src = open(os.path.join(HERE, "server.py"), encoding="utf-8").read()
check("capture 에 붙음", "peers.forward_capture(d, WORKER)" in src)
lk.shutdown()
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.stdout.flush()
os._exit(1 if BAD else 0)
