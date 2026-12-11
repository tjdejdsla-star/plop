"""끝에서 끝까지 시험: 가짜 plop · 진짜 중계(wrangler dev) · 가짜 APNs · Mac 쪽 link · 폰 역할 linkclient.

    python3 tests/e2e.py            (relay/ 에 npm install 이 되어 있어야 함)
"""
import base64, hashlib, json, os, shutil, socket, struct, subprocess, sys, tempfile, threading, time, urllib.request
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(ROOT, "..", "server"))   # the Mac side of the link lives in server/
for extra in ("/tmp/noiselib",):
    if os.path.isdir(extra):
        sys.path.append(extra)
import linkcrypto as lc
import link as L
import linkclient as LC
from wsock import WS, WSClosed
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives import serialization, hashes
from cryptography.hazmat.primitives.asymmetric.utils import encode_dss_signature

PLOP, RELAY, APNS, LANP = 18787, 8790, 9911, 47999
RELAY_URL = "http://127.0.0.1:%d" % RELAY
results = []


def check(name, cond, extra=""):
    results.append((name, bool(cond)))
    print(("  ok   " if cond else "  FAIL ") + name + (("  " + str(extra)) if extra and not cond else ""))


# ---------------------------------------------------------------- 가짜 APNs
APNS_GOT = []
KEY = ec.generate_private_key(ec.SECP256R1())


class Apns(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = json.loads(self.rfile.read(n))
        tok = self.path.rsplit("/", 1)[-1]
        jwt = self.headers.get("authorization", "")[7:]
        ok_sig = False
        try:
            h, c, s = jwt.split(".")
            raw = base64.urlsafe_b64decode(s + "==")
            der = encode_dss_signature(int.from_bytes(raw[:32], "big"), int.from_bytes(raw[32:], "big"))
            KEY.public_key().verify(der, (h + "." + c).encode(), ec.ECDSA(hashes.SHA256()))
            ok_sig = True
        except Exception:
            pass
        APNS_GOT.append({"token": tok, "body": body, "headers": dict(self.headers), "sig": ok_sig})
        if tok.startswith("dead"[:0] + "dddd"):
            out, code = b'{"reason":"Unregistered"}', 410
        else:
            out, code = b"", 200
        self.send_response(code)
        self.send_header("Content-Length", str(len(out)))
        self.end_headers()
        self.wfile.write(out)


def wait_http(url, secs=60):
    t = time.time()
    while time.time() - t < secs:
        try:
            with urllib.request.urlopen(url, timeout=2) as r:
                return json.loads(r.read())
        except Exception:
            time.sleep(0.5)
    raise SystemExit("not up: " + url)


def post(url, body):
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def main():
    os.environ["NO_PROXY"] = os.environ["no_proxy"] = "127.0.0.1,localhost"
    os.environ["PLOP_WS_LAX"] = "1"          # wrangler dev 는 accept 값을 틀리게 줌(진짜 Cloudflare 는 맞음)
    os.environ["WRANGLER_SEND_METRICS"] = "false"
    procs = []
    tmp = tempfile.mkdtemp(prefix="plop-link-e2e-")
    try:
        procs.append(subprocess.Popen([sys.executable, os.path.join(ROOT, "tests", "fake_plop.py"), str(PLOP)]))
        threading.Thread(target=ThreadingHTTPServer(("127.0.0.1", APNS), Apns).serve_forever, daemon=True).start()
        pem = KEY.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()).decode()
        relay_dir = os.path.join(ROOT, "relay")
        with open(os.path.join(relay_dir, ".dev.vars"), "w") as f:
            f.write('APNS_KEY="%s"\nAPNS_KEY_ID="KEYID12345"\nAPNS_TEAM_ID="TEAM123456"\nAPNS_TOPIC="app.example.plop"\n'
                    'APNS_ORIGIN="http://127.0.0.1:%d"\nAPNS_SANDBOX_ORIGIN="http://127.0.0.1:%d"\n' % (pem.replace("\n", "\\n"), APNS, APNS))
        log = open(os.path.join(tmp, "wrangler.log"), "w")
        procs.append(subprocess.Popen(["npx", "wrangler", "dev", "--port", str(RELAY), "--ip", "127.0.0.1",
                                       "--persist-to", os.path.join(tmp, "wr")], cwd=relay_dir, stdout=log, stderr=log,
                                      start_new_session=True))
        h = wait_http(RELAY_URL + "/v1/health", 120)
        check("relay health, push configured", h.get("ok") and h.get("push"), h)

        lk = L.Link(tmp, lambda: PLOP, "test", conf={"relay": RELAY_URL, "lan_port": LANP, "bonjour": False, "name": "시험 Mac"})
        lk.start()
        for _ in range(40):
            if lk.relay_online:
                break
            time.sleep(0.25)
        check("mac online at relay", lk.relay_online, lk.relay_error)
        st = os.stat(os.path.join(tmp, "link", "keys.json")).st_mode & 0o777
        check("keys.json is 600", st == 0o600, oct(st))

        # 짝짓기 → 중계로만
        p = lk.start_pairing()
        qr = LC.parse_qr(p["qr"])
        check("qr carries key/room/relay", qr["k"] == lk.keys.pub and qr["r"] == lk.room and qr["u"] == RELAY_URL, qr)
        me = lc.KeyPair.generate()
        c = LC.Client(me, qr["k"], qr["r"], qr["u"], lan=qr["l"])
        hello = c.connect(pair=qr["t"], prefer=("relay",))
        check("paired over relay", hello.get("ok") and c.via == "relay" and len(lk.devices) == 1, hello)
        s, hd, b = c.request("GET", "/state?x=1")
        d = json.loads(b)
        hh = {k.lower(): v for k, v in d["headers"].items()}
        check("request reaches plop", s == 200 and d["path"] == "/state?x=1")
        check("marked as link + outside", L.is_link({"X-Plop-Link": hh.get("x-plop-link")}) and hh.get("x-forwarded-for") == "plop-link"
              and hh.get("x-plop-device") == hello["device"], hh)
        body = os.urandom(300000)
        s, hd, b = c.request("POST", "/up", body)
        check("300KB upload intact", json.loads(b)["sha"] == hashlib.sha256(body).hexdigest())
        t0 = time.time()
        s, hd, b = c.request("GET", "/big=3000000", timeout=60)
        check("3MB download intact over relay", b == bytes(i % 251 for i in range(3000000)), len(b))
        print("     3MB via relay %.2fs" % (time.time() - t0))
        rid, q = c.start("GET", "/events")
        got = []
        while True:
            kind, dd = q.get(timeout=10)
            if kind == "data":
                got.append(dd)
            if kind in ("end", "err"):
                break
        check("SSE streamed in parts", b"".join(got).count(b"data:") == 3 and len(got) >= 2, got)
        c.close()

        # 같은 표 다시, 모르는 기기
        other = lc.KeyPair.generate()
        try:
            LC.Client(other, qr["k"], qr["r"], qr["u"]).connect(pair=qr["t"], prefer=("relay",))
            check("used pair token refused", False)
        except LC.Refused as e:
            check("used pair token refused", e.why == "pair-expired", e.why)
        try:
            LC.Client(other, qr["k"], qr["r"], qr["u"]).connect(prefer=("relay",))
            check("unknown device refused", False)
        except LC.Refused as e:
            check("unknown device refused", e.why == "unknown-device", e.why)
        # 가짜 Mac 열쇠(QR 을 위조)로는 악수 실패
        fake = lc.KeyPair.generate()
        try:
            LC.Client(me, fake.pub, qr["r"], qr["u"]).connect(prefer=("relay",), timeout=3)
            check("wrong mac key fails", False)
        except Exception:
            check("wrong mac key fails", True)

        # 다시 잇기: 같은 Wi-Fi 먼저
        c2 = LC.Client(me, qr["k"], qr["r"], qr["u"], lan=["127.0.0.1:%d" % LANP])
        hello2 = c2.connect()
        check("reconnect without pairing, direct LAN first", hello2.get("ok") and c2.via == "lan", c2.via)
        t0 = time.time()
        s, hd, b = c2.request("GET", "/big=3000000", timeout=60)
        check("3MB direct", len(b) == 3000000)
        print("     3MB direct %.2fs" % (time.time() - t0))

        # 되풀이(replay) → 끊김
        raw = c2.tx.encrypt(b"", bytes([1]) + b'{"t":"ping"}')
        c2.ws.send(raw)
        c2.ws.send(raw)
        ev = None
        t = time.time()
        while time.time() - t < 5:
            try:
                e = c2.events.get(timeout=1)
            except Exception:
                continue
            if e.get("t") == "closed":
                ev = e
                break
        check("replayed message closes session", ev is not None)

        # 알림: 폰이 중계에 등록 → 잠근 열쇠를 Mac 에 → Mac 이 보냄 → APNs 가 받은 것은 잠긴 글
        code, reg = post(RELAY_URL + "/v1/push/register", {"token": "ab" * 32, "env": "production"})
        check("push register", code == 200 and reg.get("push_id"), reg)
        c3 = LC.Client(me, qr["k"], qr["r"], qr["u"])
        c3.connect(prefer=("relay",))
        nkey = os.urandom(32)
        c3.send_json({"t": "push", "push_id": reg["push_id"], "key": lc.b64u(nkey)})
        time.sleep(0.5)
        n = lk.notify("새 결과", "보고서가 끝났어요. 내용은 중계가 못 봐요.", thread="t1", collapse="c1")
        check("notify sent 1", n == 1, n)
        g = APNS_GOT[-1] if APNS_GOT else {}
        check("apns jwt signed ES256", g.get("sig"))
        check("apns payload has no plain text", "보고서" not in json.dumps(g.get("body", {}), ensure_ascii=False)
              and g.get("body", {}).get("aps", {}).get("mutable-content") == 1)
        dec = json.loads(lc.open_note(nkey, g["body"]["e"]))
        check("phone can open the note", dec["title"] == "새 결과" and "중계가" in dec["body"], dec)
        check("apns headers", g["headers"].get("apns-topic") == "app.example.plop" and g["headers"].get("apns-collapse-id") == "c1")
        # 기기 번호 바꾸기(비밀값 필요) → 죽은 번호 → Mac 이 지움
        code, r = post(RELAY_URL + "/v1/push/update", {"push_id": reg["push_id"], "secret": "x" * 22, "token": "dd" * 32, "env": "production"})
        check("update with wrong secret refused", code == 403, r)
        code, r = post(RELAY_URL + "/v1/push/update", {"push_id": reg["push_id"], "secret": reg["secret"], "token": "dd" * 32, "env": "production"})
        check("update with secret", code == 200, r)
        n = lk.notify("x", "y")
        check("dead token → push removed on Mac", n == 0 and not lk.devices[hello["device"]].get("push"))
        code, r = post(RELAY_URL + "/v1/push/send", {"push_id": reg["push_id"], "c": "abc"})
        check("relay forgot dead token", code in (404, 410), (code, r))

        # 기기 끊기 → 바로 닫히고 다시 못 들어옴
        lk.forget(hello["device"])
        t = time.time()
        closed = False
        while time.time() - t < 5:
            try:
                e = c3.events.get(timeout=1)
            except Exception:
                continue
            if e.get("t") in ("bye", "closed"):
                closed = True
                break
        check("forget closes live session", closed)
        try:
            LC.Client(me, qr["k"], qr["r"], qr["u"]).connect(prefer=("relay",))
            check("forgotten device refused", False)
        except LC.Refused as e:
            check("forgotten device refused", e.why == "unknown-device")

        # 중계 지킴: 남의 방 열쇠, Mac 없는 방, 같은 열쇠로 두 번째 Mac
        try:
            WS.connect(RELAY_URL.replace("http", "ws") + "/v1/host/" + lk.room, {"Authorization": "Bearer " + lc.b64u(os.urandom(32))})
            check("wrong host token 401", False)
        except WSClosed as e:
            check("wrong host token 401", e.status == 401, e.status)
        empty = lc.room_of(os.urandom(32))
        w = WS.connect(RELAY_URL.replace("http", "ws") + "/v1/client/" + empty)
        try:
            w.sock.settimeout(5)
            w.recv()
            check("no mac → 4004", False)
        except WSClosed as e:
            check("no mac → 4004", e.code == 4004, e.code)
        dup = WS.connect(RELAY_URL.replace("http", "ws") + "/v1/host/" + lk.room, {"Authorization": "Bearer " + lc.b64u(lk.host_token)})
        time.sleep(1.0)
        check("second host replaces first (first backs off)", lk.relay_error == "replaced" or not lk.relay_online, lk.relay_error)
        dup.close()
        lk.shutdown()
    finally:
        if os.environ.get("E2E_LOG"):
            os.system("grep -v 'Request.cf\\|cancelled\\|    at ' %s | tail -40" % os.path.join(tmp, "wrangler.log"))
        import signal
        for p in procs:
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except Exception:
                p.terminate()
        for p in procs:
            try:
                p.wait(5)
            except Exception:
                p.kill()
        try:
            os.remove(os.path.join(ROOT, "relay", ".dev.vars"))
        except OSError:
            pass
        shutil.rmtree(tmp, ignore_errors=True)
    bad = [n for n, ok in results if not ok]
    print("\n%d/%d passed" % (len(results) - len(bad), len(results)))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
