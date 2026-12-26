# -*- coding: utf-8 -*-
"""시험용 중계 흉내(relay/src/index.js 와 같은 약속). 바깥에 닿지 않고, 시험이 줄을 끊거나 받은 알림을 볼 수 있다.

    relay = FakeRelay(8871); relay.start(); ...; relay.notes; relay.cut_host()
    relay = FakeRelay(8871, tls=certificate("/tmp/x"))      진짜 중계처럼 https 로
"""
import datetime
import json
import os
import re
import socket
import socketserver
import ssl
import struct
import sys
import threading
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "server"))
import linkcrypto as lc
from wsock import TLS, WS, WSClosed

T_OPEN, T_DATA, T_CLOSE = 1, 2, 3
MAX_FRAME = 70000


class FakeRelay:
    def __init__(self, port, tls=None):
        self.tls = tls
        self.lock = threading.RLock()
        self.port = port
        self.hosts, self.clients = {}, {}   # 방 -> 줄,  (방, 번호) -> 줄
        self.boxes, self.notes = {}, []     # 알림 상자, 보내 달라고 받은 것
        self.shared = {}                    # 맡아 둔 결과 링크: 번호 -> 잠긴 글
        self.dials = []                     # PC 가 붙은 때마다 {"room", "headers"}
        self.pings = 0
        self.refuse = 0                     # 0 이 아니면 PC 를 이 번호로 거절
        self.next = 1
        self.server = None

    def start(self):
        relay = self

        class One(socketserver.BaseRequestHandler):
            def handle(self):
                sock = self.request
                try:
                    relay.talk(TLS(relay.tls.wrap_socket(sock, server_side=True)) if relay.tls else sock)
                except OSError:   # 도중에 끊긴 줄
                    pass

        class Server(socketserver.ThreadingTCPServer):
            daemon_threads = allow_reuse_address = True

        self.server = Server(("127.0.0.1", self.port), One)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def stop(self):
        """중계가 통째로 사라진 것처럼."""
        self.server.shutdown()
        self.server.server_close()
        for ws in list(self.hosts.values()) + list(self.clients.values()):
            ws.cut()

    def cut_host(self):
        """말없이 줄이 끊긴 것처럼."""
        for ws in list(self.hosts.values()):
            ws.cut()

    def register(self):
        """폰이 하는 등록. push_id 를 돌려준다."""
        pid = lc.b64u(os.urandom(16))
        self.boxes[pid] = True
        return pid

    # ---- 받은 것 하나
    def talk(self, sock):
        raw = b""
        while b"\r\n\r\n" not in raw:
            got = sock.recv(4096)
            if not got:
                return
            raw += got
        head, rest = raw.split(b"\r\n\r\n", 1)
        lines = head.decode("latin-1").split("\r\n")
        method, path, _ = lines[0].split(" ")
        hdrs = {l.split(":", 1)[0].strip().lower(): l.split(":", 1)[1].strip() for l in lines[1:] if ":" in l}
        m = re.match(r"^/v1/(host|client)/([a-z2-7]{26})$", path)
        if m and hdrs.get("upgrade", "").lower() == "websocket":
            return (self.host if m[1] == "host" else self.client)(sock, hdrs, rest, m[2])
        take = {"/v1/push/send": self.push, "/v1/share/put": self.put, "/v1/share/stop": self.unshare,
                "/v1/push/register": self.sign_up, "/v1/push/update": self.sign_again, "/v1/push/forget": self.sign_off}.get(path)
        if method == "POST" and take:
            want = int(hdrs.get("content-length") or 0)
            while len(rest) < want:
                rest += sock.recv(65536)
            return answer(sock, *take(json.loads(rest)))
        answer(sock, 404, {"ok": False, "error": "not-found"})

    def sign_up(self, d):
        """폰이 기기 번호를 맡기고 대신 쓸 번호를 받는다."""
        if not re.match(r"^[0-9a-f]{64,200}$", str(d.get("token"))):
            return 400, {"ok": False, "error": "bad-token"}
        return 200, {"ok": True, "push_id": self.register(), "secret": lc.b64u(os.urandom(32))}

    def sign_again(self, d):
        return (200, {"ok": True}) if d.get("push_id") in self.boxes else (404, {"ok": False, "error": "gone"})

    def sign_off(self, d):
        self.boxes.pop(d.get("push_id"), None)
        return 200, {"ok": True}

    def push(self, d):
        if not re.match(r"^[A-Za-z0-9_-]{22}$", str(d.get("push_id"))):
            return 400, {"ok": False, "error": "bad-push-id"}
        if not re.match(r"^[A-Za-z0-9_-]{1,3000}$", str(d.get("c"))):
            return 400, {"ok": False, "error": "bad-content"}
        if d["push_id"] not in self.boxes:
            return 404, {"ok": False, "error": "gone", "gone": True}
        self.notes.append(d)
        return 200, {"ok": True}

    def put(self, d):
        """결과 링크 하나를 맡는다."""
        sid = lc.b64u(os.urandom(16))
        self.shared[sid] = d["c"]
        return 200, {"ok": True, "id": sid, "until": (time.time() + d["days"] * 86400) * 1000}

    def unshare(self, d):
        gone = self.shared.pop(d["id"], None) is None
        return (404, {"ok": False, "error": "gone"}) if gone else (200, {"ok": True})

    def host(self, sock, hdrs, rest, room):
        tok = hdrs.get("authorization", "")[7:]
        if self.refuse:
            return answer(sock, self.refuse, {"ok": False})
        if not tok or lc.room_of(lc.unb64u(tok)) != room:
            return answer(sock, 401, {"ok": False, "error": "not-this-room"})
        ws = Line(sock, hdrs, rest)
        with self.lock:
            old = self.hosts.get(room)
            self.hosts[room] = ws
            self.dials.append({"room": room, "headers": hdrs})
        if old:
            old.close(4001, "replaced")
        try:
            while True:
                msg = ws.recv()
                if isinstance(msg, str):
                    self.pings += msg == "ping"
                    ws.send("pong")
                    continue
                if len(msg) > MAX_FRAME:
                    return ws.close(1009, "too-big")
                kind, cid = struct.unpack("!BI", msg[:5])
                c = self.clients.get((room, cid))
                if not c:
                    if kind != T_CLOSE:
                        ws.send(struct.pack("!BI", T_CLOSE, cid))
                elif kind == T_DATA:
                    c.send(msg[5:])
                elif kind == T_CLOSE:
                    c.close(4000, "closed-by-mac")
        except (WSClosed, OSError):
            pass
        finally:
            with self.lock:
                mine = self.hosts.get(room) is ws
                if mine:
                    del self.hosts[room]
            ws.cut()
            if mine:
                for (r, _), c in list(self.clients.items()):
                    if r == room:
                        c.close(4004, "mac-offline")

    def client(self, sock, hdrs, rest, room):
        ws = Line(sock, hdrs, rest)
        host = self.hosts.get(room)
        if not host:
            return ws.close(4004, "mac-offline")
        with self.lock:
            cid, self.next = self.next, self.next + 1
            self.clients[(room, cid)] = ws
        host.send(struct.pack("!BI", T_OPEN, cid))
        try:
            while True:
                msg = ws.recv()
                if isinstance(msg, bytes):
                    host.send(struct.pack("!BI", T_DATA, cid) + msg)
        except (WSClosed, OSError):
            pass
        finally:
            self.clients.pop((room, cid), None)
            ws.cut()
            try:
                host.send(struct.pack("!BI", T_CLOSE, cid))
            except (WSClosed, OSError):
                pass


class Line:
    """여러 스레드가 함께 쓰는 웹소켓 한 줄."""

    def __init__(self, sock, hdrs, rest):
        self.sock, self.lock = sock, threading.Lock()
        self.ws = WS.accept(sock, hdrs, rest)

    def recv(self):
        return self.ws.recv()

    def send(self, data):
        with self.lock:
            self.ws.send(data)

    def close(self, code, why):
        try:
            self.ws.close(code, why)
        except (WSClosed, OSError):
            pass

    def cut(self):
        try:
            self.sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def certificate(folder):
    """localhost 의 시험용 인증서. 믿을 곳은 folder/ca.pem (SSL_CERT_FILE 로 알려 준다)."""
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import ec
    now = datetime.datetime.now(datetime.timezone.utc)

    def make(name, issuer, sign, ca):
        key = ec.generate_private_key(ec.SECP256R1())
        who = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, name)])
        uses = dict.fromkeys(("digital_signature", "content_commitment", "key_encipherment", "data_encipherment", "key_agreement",
                              "key_cert_sign", "crl_sign", "encipher_only", "decipher_only"), False)
        uses["key_cert_sign" if ca else "digital_signature"] = True
        c = (x509.CertificateBuilder().subject_name(who).issuer_name(issuer or who).public_key(key.public_key())
             .serial_number(x509.random_serial_number()).not_valid_before(now - datetime.timedelta(days=1))
             .not_valid_after(now + datetime.timedelta(days=30))
             .add_extension(x509.BasicConstraints(ca, None), True)
             .add_extension(x509.KeyUsage(**uses), True)
             .add_extension(x509.SubjectKeyIdentifier.from_public_key(key.public_key()), False)
             .add_extension(x509.AuthorityKeyIdentifier.from_issuer_public_key((sign or key).public_key()), False)
             .add_extension(x509.SubjectAlternativeName([x509.DNSName("localhost")]), False))
        return key, c.sign(sign or key, hashes.SHA256())
    ca_key, ca = make("plop test ca", None, None, True)
    key, cert = make("localhost", ca.subject, ca_key, False)
    pem = serialization.Encoding.PEM
    with open(os.path.join(folder, "ca.pem"), "wb") as f:
        f.write(ca.public_bytes(pem))
    with open(os.path.join(folder, "relay.pem"), "wb") as f:
        f.write(cert.public_bytes(pem) + key.private_bytes(pem, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    ctx = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
    ctx.load_cert_chain(os.path.join(folder, "relay.pem"))
    return ctx


def answer(sock, code, obj):
    body = json.dumps(obj).encode()
    sock.sendall(b"HTTP/1.1 %d X\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % (code, len(body)) + body)
