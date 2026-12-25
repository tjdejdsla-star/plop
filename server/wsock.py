# -*- coding: utf-8 -*-
"""아주 작은 WebSocket(RFC 6455) — 표준 라이브러리만. 손님(바깥 중계에 붙기)과 주인(같은 Wi-Fi 에서 받기) 둘 다.

account.py 의 WS 를 떼어 와 주인 쪽(가면 없이 보내기)을 더했다. 연결 코드가 이것 하나를 함께 쓴다.
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import base64
import hashlib
import os
import select
import socket
import ssl
import struct
import threading
import time
from urllib.parse import urlparse

GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
MAX_MESSAGE = 4 << 20   # 조각을 모은 한 메시지
MAX_FRAME = 1 << 20


class WSClosed(Exception):
    def __init__(self, msg="", code=0, status=0, body=""):
        super().__init__(msg)
        self.code = code
        self.status = status
        self.body = body


def _accept_of(key: str) -> str:
    return base64.b64encode(hashlib.sha1((key + GUID).encode()).digest()).decode()


class TLS:
    """SSLSocket 하나를 읽는 실과 쓰는 실이 함께 쓰게 하는 얇은 껍질.

    OpenSSL 은 한 연결에 두 실이 동시에 들어오면 속이 깨진다(BlockingIOError, 망가진 글, 말없이 멈춤).
    소켓을 기다리지 않는 꼴로 두고, OpenSSL 에 들어가는 순간만 자물쇠를 잡고, 기다리기는 자물쇠 밖에서 한다.
    """

    def __init__(self, sock):
        self.sock, self.lock, self.timeout = sock, threading.Lock(), sock.gettimeout()
        sock.setblocking(False)

    def settimeout(self, t):
        self.timeout = t

    def _do(self, fn, *a):
        end = None if self.timeout is None else time.monotonic() + self.timeout
        while True:
            with self.lock:
                try:
                    return fn(*a)
                except ssl.SSLWantReadError:
                    want = select.POLLIN
                except ssl.SSLWantWriteError:
                    want = select.POLLOUT
                fd = self.sock.fileno()
            if fd < 0:
                raise OSError("closed")
            left = 5 if end is None else end - time.monotonic()
            if left <= 0:
                raise socket.timeout("timed out")
            p = select.poll()
            p.register(fd, want)
            p.poll(min(left, 5) * 1000)      # 다른 실이 그 사이 읽어 갔을 수 있어 길어도 5초마다 다시 본다

    def recv(self, n):
        return self._do(self.sock.recv, n)

    def sendall(self, data):
        mv = memoryview(data)
        while mv:
            mv = mv[self._do(self.sock.send, mv[:16384]):]

    def shutdown(self, how):
        self.sock.shutdown(how)

    def close(self):
        with self.lock:
            self.sock.close()


class WS:
    def __init__(self, sock, client=True):
        self.sock = sock
        self.client = client          # 손님은 가면을 씌워 보내고, 주인은 맨 글로 보낸다
        self.send_lock = threading.Lock()
        self.buf = b""
        self.closed = False
        self.heard = time.monotonic()   # 마지막으로 무엇이든 받은 때. 살아 있다는 답(pong)도 든다

    # ---- 손님으로 붙기
    @classmethod
    def connect(cls, url, headers=None, timeout=15):
        u = urlparse(url)
        secure = u.scheme in ("wss", "https")
        host = u.hostname
        port = u.port or (443 if secure else 80)
        path = (u.path or "/") + (("?" + u.query) if u.query else "")
        sock = socket.create_connection((host, port), timeout=timeout)
        if secure:
            sock = TLS(ssl.create_default_context().wrap_socket(sock, server_hostname=host))
        key = base64.b64encode(os.urandom(16)).decode()
        lines = ["GET %s HTTP/1.1" % path,
                 "Host: %s" % (host if u.port in (None, 80, 443) else "%s:%d" % (host, port)),
                 "Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Key: " + key,
                 "Sec-WebSocket-Version: 13", "User-Agent: plop-link"]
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
        parts = status.split(" ")
        code = int(parts[1]) if len(parts) > 1 and parts[1].isdigit() else 0
        if code != 101:
            sock.close()
            raise WSClosed("handshake %s" % status, status=code, body=rest.decode("utf-8", "replace")[:300])
        hdrs = {l.split(b":", 1)[0].strip().lower(): l.split(b":", 1)[1].strip()
                for l in head.split(b"\r\n")[1:] if b":" in l}
        if hdrs.get(b"sec-websocket-accept", b"").decode() != _accept_of(key):
            sock.close()
            raise WSClosed("bad accept")
        ws = cls(sock, client=True)
        ws.buf = rest
        return ws

    # ---- 주인으로 받기: 이미 읽은 HTTP 머리를 넘겨받아 101 로 답한다
    @classmethod
    def accept(cls, sock, headers: dict, rest=b""):
        key = headers.get("sec-websocket-key", "")
        if not key or headers.get("upgrade", "").lower() != "websocket":
            raise WSClosed("not websocket")
        resp = ("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                "Sec-WebSocket-Accept: %s\r\n\r\n" % _accept_of(key))
        sock.sendall(resp.encode("ascii"))
        ws = cls(sock, client=False)
        ws.buf = rest
        return ws

    def _read(self, n):
        while len(self.buf) < n:
            got = self.sock.recv(65536)
            if not got:
                raise WSClosed("eof")
            self.buf += got
            self.heard = time.monotonic()
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send(self, data, opcode=None):
        if isinstance(data, str):
            data, op = data.encode("utf-8"), 1
        else:
            op = 2
        if opcode is not None:
            op = opcode
        head = bytes([0x80 | op])
        n = len(data)
        bit = 0x80 if self.client else 0
        if n < 126:
            head += bytes([bit | n])
        elif n < 65536:
            head += bytes([bit | 126]) + struct.pack("!H", n)
        else:
            head += bytes([bit | 127]) + struct.pack("!Q", n)
        if self.client:
            mask = os.urandom(4)
            m = (mask * (n // 4 + 1))[:n]
            body = (int.from_bytes(data, "big") ^ int.from_bytes(m, "big")).to_bytes(n, "big") if n else b""
            out = head + mask + body
        else:
            out = head + bytes(data)
        with self.send_lock:
            if self.closed:
                raise WSClosed("closed")
            try:
                self.sock.sendall(out)
            except OSError as e:       # 시간 넘김 포함. 글이 반만 갔을 수 있어 이 연결은 더 못 쓴다
                self._cut()
                raise WSClosed("send cut %s" % type(e).__name__)

    def _cut(self):
        self.closed = True
        with suppress(OSError):
            self.sock.shutdown(socket.SHUT_RDWR)

    def recv(self):
        """글 한 통(str 또는 bytes). ping 은 알아서 pong, 닫힘은 WSClosed(code).
        글 사이에서 시간이 넘으면 socket.timeout(다시 불러도 됨), 글 가운데에서 넘으면 WSClosed."""
        while True:
            b = self._read(2)
            try:
                got = self._recv(b)
            except socket.timeout:
                self._cut()
                raise WSClosed("cut mid-frame")
            if got is not None:   # None: ping·pong 만 지나감. 다시 글 사이에서 기다린다
                return got

    def _recv(self, b):
        parts, first_op = [], None
        while True:
            b0, b1 = b or self._read(2)
            b = None
            fin, op = b0 & 0x80, b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack("!H", self._read(2))[0]
            elif n == 127:
                n = struct.unpack("!Q", self._read(8))[0]
            if n > MAX_FRAME:
                raise WSClosed("frame too big", code=1009)
            mask = self._read(4) if b1 & 0x80 else None
            data = self._read(n) if n else b""
            if mask:
                m = (mask * (n // 4 + 1))[:n]
                data = (int.from_bytes(data, "big") ^ int.from_bytes(m, "big")).to_bytes(n, "big") if n else b""
            if op == 8:
                code = struct.unpack("!H", data[:2])[0] if len(data) >= 2 else 1005
                with oops.quiet():
                    self.send(data[:2], opcode=8)
                raise WSClosed("closed %d %s" % (code, data[2:].decode("utf-8", "replace")), code=code)
            if op == 9:
                self.send(data, opcode=10)
            if op in (9, 10):
                if first_op is None:
                    return None
                continue
            if op in (1, 2):
                first_op, parts = op, [data]
            elif op == 0:
                parts.append(data)
            if sum(map(len, parts)) > MAX_MESSAGE:   # 조각 수에 한도가 없어 FIN 없는 조각으로 메모리가 찼다(12-17 점검 중간)
                raise WSClosed("message too big", code=1009)
            if fin:
                out = b"".join(parts)
                return out.decode("utf-8", "replace") if first_op == 1 else out

    def close(self, code=1000, reason=""):
        with oops.quiet():
            self.send(struct.pack("!H", code) + reason.encode("utf-8")[:120], opcode=8)
        self.closed = True
        with oops.quiet():
            self.sock.shutdown(socket.SHUT_RDWR)
        with oops.quiet():
            self.sock.close()
