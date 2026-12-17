# -*- coding: utf-8 -*-
"""plop 계정 연결 (내 Mac 과 연동하기). 표준 라이브러리만 쓴다.

하는 일
  1. 짝짓기: 계정 서버에서 여덟 글자 코드를 받아 Mac 에 보여 주고, 로그인한 아이폰이 그 코드를 넣으면
     이 Mac 의 열쇠(hub_id, hub_secret)를 받아 data/secrets/account.json 에 둔다(600).
  2. 중계: 열쇠가 있으면 계정 서버에 WebSocket 으로 늘 붙어 있다가, 아이폰이 보낸 요청을
     127.0.0.1 의 플롭으로 넘기고 답을 조각으로 돌려준다. 실시간 알림(/events)도 그대로 흐른다.
     중계로 온 요청은 바깥 주소(터널)로 온 것과 똑같이 다룬다(X-Forwarded-For) → /internal 은 막힘.

열쇠 파일이 없으면 아무것도 하지 않는다. 그래서 지금처럼 혼자 쓰는 방식(plop.example.com + Cloudflare 잠금)은 그대로다.

server.py 에서:  import account; account.install(ROUTES, Bad, data_dir=DATA, port_fn=lambda: PORT, version=VERSION)
약속: plop-account/API.md
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210

import base64
import hashlib
import http.client
import json
import os
import queue
import socket
import ssl
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from urllib.parse import urlparse

DEFAULT_SERVER = "https://account.sungdong.app"
GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC11B65"
PING_EVERY = 25
DEAD_AFTER = 75
PASS_RES = ("content-type", "cache-control", "content-disposition", "x-hub-api", "content-security-policy",
            "x-content-type-options", "etag", "last-modified", "accept-ranges", "content-range", "location")
CHUNK = 192 * 1024
# 중계로 넘긴 요청에만 붙이는 표시. 플롭이 켜질 때마다 새로 만들고 밖으로 내보내지 않으므로,
# 터널로 들어온 요청이 같은 머리글을 흉내 내도 맞출 수 없다(access_guard 등이 is_relay 로 확인).
RELAY_MARK = base64.urlsafe_b64encode(os.urandom(24)).decode().rstrip("=")


def is_relay(headers):
    v = headers.get("X-Plop-Relay") if headers is not None else None
    return bool(v) and len(v) == len(RELAY_MARK) and __import__("hmac").compare_digest(v, RELAY_MARK)


def log(msg):
    sys.stderr.write("[account] %s\n" % msg)


# ---------------------------------------------------------------- 작은 WebSocket 손님
class WSClosed(Exception):
    pass


class WS:
    def __init__(self, sock):
        self.sock = sock
        self.send_lock = threading.Lock()
        self.buf = b""

    @classmethod
    def connect(cls, url, headers=None, timeout=15):
        u = urlparse(url)
        secure = u.scheme in ("wss", "https")
        host = u.hostname
        port = u.port or (443 if secure else 80)
        path = (u.path or "/") + (("?" + u.query) if u.query else "")
        sock = socket.create_connection((host, port), timeout=timeout)
        if secure:
            ctx = ssl.create_default_context()
            import wsock
            sock = wsock.TLS(ctx.wrap_socket(sock, server_hostname=host))     # 읽는 실과 쓰는 실이 함께 써도 안 깨지게
        key = base64.b64encode(os.urandom(16)).decode()
        lines = ["GET %s HTTP/1.1" % path, "Host: %s" % (host if u.port in (None, 80, 443) else "%s:%d" % (host, port)),
                 "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + key, "Sec-WebSocket-Version: 13",
                 "User-Agent: plop-hub"]
        for k, v in (headers or {}).items():
            lines.append("%s: %s" % (k, v))
        sock.sendall(("\r\n".join(lines) + "\r\n\r\n").encode("utf-8"))
        raw = b""
        while b"\r\n\r\n" not in raw:
            got = sock.recv(4096)
            if not got:
                raise WSClosed("handshake cut")
            raw += got
            if len(raw) > 65536:
                raise WSClosed("handshake too big")
        head, rest = raw.split(b"\r\n\r\n", 1)
        status = head.split(b"\r\n", 1)[0].decode("latin-1")
        if " 101 " not in status + " ":
            body = rest.decode("utf-8", "replace")[:300]
            code = int(status.split(" ")[1]) if len(status.split(" ")) > 1 and status.split(" ")[1].isdigit() else 0
            err = WSClosed("handshake %s %s" % (status, body))
            err.status = code
            err.body = body
            raise err
        want = base64.b64encode(hashlib.sha1((key + GUID).encode()).digest()).decode()
        hdrs = {l.split(b":", 1)[0].strip().lower(): l.split(b":", 1)[1].strip() for l in head.split(b"\r\n")[1:] if b":" in l}
        # wrangler dev(시험용 로컬 서버)는 이 값을 다시 만들어 틀리게 주므로 시험에서만 넘어간다
        if hdrs.get(b"sec-websocket-accept", b"").decode() != want and os.environ.get("PLOP_WS_LAX") != "1":
            raise WSClosed("bad accept")
        ws = cls(sock)
        ws.buf = rest
        return ws

    def _read(self, n):
        while len(self.buf) < n:
            got = self.sock.recv(65536)
            if not got:
                raise WSClosed("eof")
            self.buf += got
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send(self, text, opcode=1):
        data = text.encode("utf-8") if isinstance(text, str) else text
        head = bytes([0x80 | opcode])
        n = len(data)
        if n < 126:
            head += bytes([0x80 | n])
        elif n < 65536:
            head += bytes([0x80 | 126]) + struct.pack("!H", n)
        else:
            head += bytes([0x80 | 127]) + struct.pack("!Q", n)
        mask = os.urandom(4)
        # 가면 씌우기: 큰 조각도 빠르게 (int 로 한꺼번에 XOR)
        m = (mask * (n // 4 + 1))[:n]
        body = (int.from_bytes(data, "big") ^ int.from_bytes(m, "big")).to_bytes(n, "big") if n else b""
        with self.send_lock:
            self.sock.sendall(head + mask + body)

    def send_json(self, obj):
        self.send(json.dumps(obj, ensure_ascii=False, separators=(",", ":")))

    def recv(self):
        """글 한 통을 돌려준다. ping 은 알아서 pong, 닫힘은 WSClosed."""
        parts, first_op = [], None
        while True:
            b0, b1 = self._read(2)
            fin, op = b0 & 0x80, b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack("!H", self._read(2))[0]
            elif n == 127:
                n = struct.unpack("!Q", self._read(8))[0]
            mask = self._read(4) if b1 & 0x80 else None
            data = self._read(n) if n else b""
            if mask:
                data = bytes(c ^ mask[i % 4] for i, c in enumerate(data))
            if op == 8:
                raise WSClosed("closed %s" % (struct.unpack("!H", data[:2])[0] if len(data) >= 2 else ""))
            if op == 9:
                self.send(data, opcode=10)
                continue
            if op == 10:
                continue
            if op in (1, 2):
                first_op, parts = op, [data]
            elif op == 0:
                parts.append(data)
            if fin:
                out = b"".join(parts)
                return out.decode("utf-8", "replace") if first_op == 1 else out

    def close(self):
        try:
            with self.send_lock:
                self.sock.sendall(bytes([0x88, 0x80]) + os.urandom(4))
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:
            self.sock.close()
        except Exception as _oops_e:
            oops.note(_oops_e)


# ---------------------------------------------------------------- 연결 상태
class Account:
    def __init__(self, data_dir, port_fn, version="", server=None):
        self.data_dir = data_dir
        self.port_fn = port_fn
        self.version = version
        self.server = (server or os.environ.get("PLOP_ACCOUNT_SERVER") or self._config_server() or DEFAULT_SERVER).rstrip("/")
        self.lock = threading.Lock()
        self.pairing = None        # {"code","wait","until","link","error"}
        self.online = False
        self.last_error = None
        self.ws = None
        self.stop = threading.Event()
        self.relay_thread = None
        self.reqs = {}             # id -> Req

    # ---- 파일
    @property
    def path(self):
        return os.path.join(self.data_dir, "secrets", "account.json")

    def _config_server(self):
        try:
            with open(os.path.join(self.data_dir, "config.json"), encoding="utf-8") as f:
                return (json.load(f).get("account") or {}).get("server")
        except Exception:
            return None

    def link(self):
        try:
            with open(self.path, encoding="utf-8") as f:
                d = json.load(f)
            return d if d.get("hub_id") and d.get("hub_secret") else None
        except Exception:
            return None

    def save_link(self, d):
        os.makedirs(os.path.dirname(self.path), mode=0o700, exist_ok=True)
        safefile.write_json(self.path, d, indent=1, mode=0o600)

    def drop_link(self):
        try:
            os.remove(self.path)
        except OSError:
            pass

    # ---- 계정 서버에 묻기
    def call(self, path, body=None, auth=None, timeout=15):
        req = urllib.request.Request(self.server + path, method="POST" if body is not None else "GET")
        req.add_header("User-Agent", "plop-hub/" + self.version)
        if body is not None:
            req.data = json.dumps(body).encode("utf-8")
            req.add_header("Content-Type", "application/json")
        if auth:
            req.add_header("Authorization", auth)
        try:
            with urllib.request.urlopen(req, timeout=timeout) as r:
                return json.loads(r.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            try:
                d = json.loads(e.read().decode("utf-8"))
            except Exception:
                d = {"ok": False, "error": "계정 서버가 %d 로 답했어요." % e.code}
            d["status"] = e.code
            return d
        except Exception as e:
            return {"ok": False, "error": "계정 서버에 닿지 않아요.", "why": type(e).__name__}

    # ---- 짝짓기
    def mac_name(self):
        try:
            out = subprocess.run(["scutil", "--get", "ComputerName"], capture_output=True, text=True, timeout=3).stdout.strip()
            if out:
                return out[:60]
        except Exception as _oops_e:
            oops.note(_oops_e)
        return (socket.gethostname().split(".")[0] or "내 Mac")[:60]

    def start_pairing(self):
        d = self.call("/v1/pair/start", {"name": self.mac_name(), "version": self.version})
        if not d.get("ok"):
            raise RuntimeError(d.get("error") or "코드를 받지 못했어요.")
        with self.lock:
            self.pairing = {"code": d["code"], "wait": d["wait"], "until": time.time() + int(d.get("expires_in") or 600),
                            "link": d.get("link"), "error": None}
            mine = self.pairing
        threading.Thread(target=self._wait_pair, args=(mine,), name="account-pair", daemon=True).start()
        return self.public_pairing()

    def _wait_pair(self, mine):
        while not self.stop.is_set():
            time.sleep(2)
            with self.lock:
                if self.pairing is not mine:
                    return
            if time.time() > mine["until"] + 5:
                with self.lock:
                    if self.pairing is mine:
                        self.pairing = None
                return
            d = self.call("/v1/pair/wait", {"wait": mine["wait"]})
            if d.get("ok") and d.get("state") == "paired":
                self.save_link({"server": self.server, "hub_id": d["hub_id"], "hub_secret": d["hub_secret"],
                                "owner": d.get("owner") or {}, "paired_at": int(time.time())})
                with self.lock:
                    if self.pairing is mine:
                        self.pairing = None
                log("paired %s" % d["hub_id"])
                self.ensure_relay()
                return
            if d.get("status") in (404, 410):
                with self.lock:
                    if self.pairing is mine:
                        self.pairing = None
                return

    def public_pairing(self):
        with self.lock:
            p = self.pairing
            if not p:
                return None
            return {"code": p["code"], "link": p["link"], "expires_in": max(0, int(p["until"] - time.time()))}

    def cancel_pairing(self):
        with self.lock:
            self.pairing = None

    def unlink(self):
        lk = self.link()
        res = None
        if lk:
            res = self.call("/v1/hub/unlink", {}, auth="Hub %s.%s" % (lk["hub_id"], lk["hub_secret"]))
        self.drop_link()
        self._close_ws()
        return {"ok": True, "server_said": (res or {}).get("ok")}

    def status(self):
        lk = self.link()
        return {
            "ok": True,
            "server": self.server,
            "linked": bool(lk),
            "online": bool(lk) and self.online,
            "owner": (lk or {}).get("owner") or None,
            "hub_id": (lk or {}).get("hub_id"),
            "paired_at": (lk or {}).get("paired_at"),
            "pairing": self.public_pairing(),
            "error": self.last_error if lk else None,
        }

    # ---- 중계
    def ensure_relay(self):
        if not self.link():
            return
        with self.lock:
            if self.relay_thread and self.relay_thread.is_alive():
                return
            self.relay_thread = threading.Thread(target=self._relay_loop, name="account-relay", daemon=True)
            self.relay_thread.start()

    def _close_ws(self):
        ws = self.ws
        self.ws = None
        if ws:
            ws.close()

    def _relay_loop(self):
        wait = 2
        while not self.stop.is_set():
            lk = self.link()
            if not lk:
                self.online = False
                return
            url = lk.get("server", self.server).replace("https://", "wss://").replace("http://", "ws://") + "/v1/hub/connect"
            try:
                ws = WS.connect(url, {"Authorization": "Hub %s.%s" % (lk["hub_id"], lk["hub_secret"]), "X-Plop-Version": self.version})
            except WSClosed as e:
                self.online = False
                if getattr(e, "status", 0) == 401:   # 아이폰 쪽에서 이 Mac 을 끊었음
                    log("hub key refused, unlink")
                    self.last_error = "계정에서 이 Mac 연결이 끊겼어요."
                    self.drop_link()
                    return
                self.last_error = "계정 서버에 붙지 못했어요."
                log("connect failed: %s" % str(e)[:160])
                self.stop.wait(wait)
                wait = min(wait * 2, 60)
                continue
            except Exception as e:
                self.online = False
                self.last_error = "계정 서버에 닿지 않아요."
                log("connect error: %s" % type(e).__name__)
                self.stop.wait(wait)
                wait = min(wait * 2, 60)
                continue
            self.ws = ws
            self.online = True
            self.last_error = None
            wait = 2
            log("relay online")
            try:
                self._serve(ws)
            except WSClosed as e:
                log("relay closed: %s" % e)
            except Exception as e:
                log("relay error: %s" % type(e).__name__)
            finally:
                self.online = False
                for r in list(self.reqs.values()):
                    r.cancel()
                self.reqs.clear()
                ws.close()
                if self.ws is ws:
                    self.ws = None
            self.stop.wait(1)

    def _serve(self, ws):
        ws.sock.settimeout(PING_EVERY)
        ws.send_json({"t": "hello", "v": self.version})
        last_heard = time.time()
        while not self.stop.is_set():
            try:
                raw = ws.recv()
            except socket.timeout:
                if time.time() - last_heard > DEAD_AFTER:
                    raise WSClosed("no answer")
                ws.send_json({"t": "ping"})
                continue
            last_heard = time.time()
            if not isinstance(raw, str):
                continue
            try:
                m = json.loads(raw)
            except ValueError:
                continue
            t = m.get("t")
            if t == "req":
                r = Req(self, ws, m)
                self.reqs[r.id] = r
                if not m.get("body"):
                    r.start()
            elif t == "body":
                r = self.reqs.get(m.get("id"))
                if r:
                    if m.get("end"):
                        r.start()
                    else:
                        r.add(m.get("b") or "")
            elif t == "cancel":
                r = self.reqs.pop(m.get("id"), None)
                if r:
                    r.cancel()
            elif t == "unlinked":
                log("unlinked by account")
                self.last_error = "계정에서 이 Mac 연결이 끊겼어요."
                self.drop_link()
                raise WSClosed("unlinked")


class Req:
    """중계로 온 요청 하나. 몸통을 다 받으면 따로 실(thread)에서 플롭에 넘기고 답을 조각으로 보낸다."""

    MAX = 100 * 1024 * 1024

    def __init__(self, acct, ws, m):
        self.acct, self.ws = acct, ws
        self.id = m.get("id")
        self.method = str(m.get("m") or "GET").upper()
        self.path = str(m.get("p") or "/")
        if not self.path.startswith("/") or self.path.startswith("//"):
            self.path = "/"
        self.headers = {str(k).lower(): str(v) for k, v in (m.get("h") or {}).items()}
        self.who = str(m.get("who") or "")[:120]
        self.parts, self.size = [], 0
        self.conn = None
        self.cancelled = False

    def add(self, b64):
        try:
            data = base64.b64decode(b64)
        except Exception:
            return
        self.size += len(data)
        if self.size <= self.MAX:
            self.parts.append(data)

    def start(self):
        threading.Thread(target=self.run, name="account-req", daemon=True).start()

    def cancel(self):
        self.cancelled = True
        c = self.conn
        if c is not None:
            try:
                if c.sock:
                    c.sock.shutdown(socket.SHUT_RDWR)
            except Exception as _oops_e:
                oops.note(_oops_e)
            try:
                c.close()
            except Exception as _oops_e:
                oops.note(_oops_e)

    def send(self, obj):
        if self.cancelled:
            return False
        try:
            self.ws.send_json(obj)
            return True
        except Exception:
            self.cancelled = True
            return False

    def run(self):
        try:
            if self.size > self.MAX:
                self.send({"t": "err", "id": self.id, "msg": "보낸 것이 너무 커요."})
                return
            port = self.acct.port_fn() or 8787
            body = b"".join(self.parts) if self.parts else None
            hdrs = {k: v for k, v in self.headers.items() if k in ("content-type", "accept", "last-event-id", "x-hub-key", "accept-language", "range", "if-none-match")}
            hdrs["Host"] = "127.0.0.1:%d" % port
            hdrs["X-Forwarded-For"] = "plop-relay"         # 바깥에서 온 요청으로 다룸 (/internal 막힘)
            hdrs["X-Plop-Relay"] = RELAY_MARK
            if self.who:
                hdrs["X-Plop-User"] = self.who.encode("ascii", "replace").decode("ascii")
            long_lived = self.path.split("?")[0].rstrip("/") == "/events"
            self.conn = http.client.HTTPConnection("127.0.0.1", port, timeout=None if long_lived else 120)
            if self.cancelled:
                return
            self.conn.request(self.method, self.path, body=body, headers=hdrs)
            resp = self.conn.getresponse()
            h = {k.lower(): v for k, v in resp.getheaders() if k.lower() in PASS_RES}
            if not self.send({"t": "head", "id": self.id, "s": resp.status, "h": h}):
                return
            if self.method == "HEAD":
                self.send({"t": "end", "id": self.id})
                return
            read1 = getattr(resp, "read1", None)
            while not self.cancelled:
                chunk = read1(CHUNK) if read1 else resp.read(CHUNK)
                if not chunk:
                    break
                if not self.send({"t": "data", "id": self.id, "b": base64.b64encode(chunk).decode("ascii")}):
                    break
            self.send({"t": "end", "id": self.id})
        except Exception as e:
            if not self.cancelled:
                self.send({"t": "err", "id": self.id, "msg": "Mac 의 plop 에 닿지 못했어요."})
                log("req error %s %s" % (self.path.split("?")[0], type(e).__name__))
        finally:
            self.acct.reqs.pop(self.id, None)
            try:
                if self.conn:
                    self.conn.close()
            except Exception as _oops_e:
                oops.note(_oops_e)


# ---------------------------------------------------------------- server.py 에 붙이기
PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web", "pair.html")
ACCOUNT = None


def install(routes, bad, data_dir, port_fn, version=""):
    """/internal/account* 주소를 더하고, 이미 연결된 Mac 이면 중계를 켠다. /internal 은 Mac 안에서만 열린다."""
    global ACCOUNT
    acct = Account(data_dir, port_fn, version)
    ACCOUNT = acct

    def r_status(h, qs):
        return acct.status()

    def r_pair(h, qs):
        h.body()
        if acct.link():
            raise bad(409, "이 Mac 은 이미 계정에 연결되어 있어요. 먼저 연결을 끊어 주세요.")
        try:
            return {"ok": True, "pairing": acct.start_pairing()}
        except RuntimeError as e:
            raise bad(502, str(e))

    def r_cancel(h, qs):
        h.body()
        acct.cancel_pairing()
        return {"ok": True}

    def r_unlink(h, qs):
        h.body()
        return acct.unlink()

    def r_page(h, qs):
        try:
            with open(PAGE, "rb") as f:
                data = f.read()
        except OSError:
            raise bad(404, "연결 화면 파일이 없어요.")
        h.send_response(200)
        h.send_header("Content-Type", "text/html; charset=utf-8")
        h.send_header("Content-Length", str(len(data)))
        h.send_header("Cache-Control", "no-store")
        h.end_headers()
        h.wfile.write(data)
        return None

    routes[0:0] = [
        (r"/internal/account", "GET", r_status),
        (r"/internal/account/pair", "POST", r_pair),
        (r"/internal/account/cancel", "POST", r_cancel),
        (r"/internal/account/unlink", "POST", r_unlink),
        (r"/internal/account/page", "GET", r_page),
    ]
    acct.ensure_relay()
    return acct


if __name__ == "__main__":   # 시험용: python3 account.py serve DATA PORT  (플롭 없이 중계만)
    if len(sys.argv) >= 4 and sys.argv[1] == "serve":
        a = Account(sys.argv[2], lambda: int(sys.argv[3]), "test")
        a.ensure_relay()
        while True:
            time.sleep(3600)
