# -*- coding: utf-8 -*-
"""시험용 중계 흉내(relay/src/index.js 와 같은 약속). 바깥에 닿지 않고, 시험이 줄을 끊거나 받은 알림을 볼 수 있다.

    relay = FakeRelay(8871); relay.start(); ...; relay.notes; relay.cut_host()
"""
import base64
import json
import os
import re
import socket
import socketserver
import struct
import sys
import threading

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "server"))
import linkcrypto as lc
from wsock import WS, WSClosed

T_OPEN, T_DATA, T_CLOSE = 1, 2, 3
MAX_FRAME = 70000


class FakeRelay:
    def __init__(self, port):
        self.lock = threading.RLock()
        self.port = port
        self.hosts, self.clients = {}, {}   # 방 -> 줄,  (방, 번호) -> 줄
        self.boxes, self.notes = {}, []     # 알림 상자, 보내 달라고 받은 것
        self.dials = []                     # PC 가 붙은 때마다 {"room", "headers"}
        self.pings = 0
        self.refuse = 0                     # 0 이 아니면 PC 를 이 번호로 거절
        self.next = 1
        self.server = None

    def start(self):
        relay = self

        class One(socketserver.BaseRequestHandler):
            def handle(self):
                relay.talk(self.request)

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
        if method == "POST" and path == "/v1/push/send":
            want = int(hdrs.get("content-length") or 0)
            while len(rest) < want:
                rest += sock.recv(65536)
            return answer(sock, *self.push(json.loads(rest)))
        answer(sock, 404, {"ok": False, "error": "not-found"})

    def push(self, d):
        if not re.match(r"^[A-Za-z0-9_-]{22}$", str(d.get("push_id"))):
            return 400, {"ok": False, "error": "bad-push-id"}
        if not re.match(r"^[A-Za-z0-9_-]{1,3000}$", str(d.get("c"))):
            return 400, {"ok": False, "error": "bad-content"}
        if d["push_id"] not in self.boxes:
            return 404, {"ok": False, "error": "gone", "gone": True}
        self.notes.append(d)
        return 200, {"ok": True}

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


def answer(sock, code, obj):
    body = json.dumps(obj).encode()
    sock.sendall(b"HTTP/1.1 %d X\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % (code, len(body)) + body)
