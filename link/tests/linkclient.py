# -*- coding: utf-8 -*-
"""plop 연결 손님(폰 역할) — 시험과 다른 언어 구현의 본보기. 아이폰·웹·Windows 도 이 흐름을 그대로 따른다.

    qr = parse_qr("plop://pair#v=1&k=..&r=..&t=..&u=..&n=..&l=..")
    me = linkcrypto.KeyPair.generate()                  # 폰 열쇠. 한 번 만들고 보관(아이폰은 열쇠고리)
    c = Client(me, qr["k"], qr["r"], qr["u"], lan=qr["l"])
    c.connect(pair=qr["t"])                             # 처음 한 번만 pair. 그 뒤엔 c.connect()
    status, headers, body = c.request("GET", "/state")
"""
from __future__ import annotations

import json
import queue
import socket
import struct
import threading
from urllib.parse import unquote

import linkcrypto as lc
from wsock import WS, WSClosed

K_JSON, K_DATA = 1, 2
CHUNK = 60000


def parse_qr(text: str) -> dict:
    if not text.startswith("plop://pair#"):
        raise ValueError("not a plop pairing code")
    kv = dict(p.split("=", 1) for p in text.split("#", 1)[1].split("&") if "=" in p)
    if kv.get("v") != "1":
        raise ValueError("unsupported version")
    return {"k": lc.unb64u(kv["k"]), "r": kv["r"], "t": kv.get("t"), "u": unquote(kv.get("u", "")),
            "n": unquote(kv.get("n", "")), "l": [x for x in kv.get("l", "").split(",") if x]}


class Refused(Exception):
    def __init__(self, why):
        super().__init__(why)
        self.why = why


class Client:
    def __init__(self, me: lc.KeyPair, mac_pub: bytes, room: str, relay: str, lan=()):
        self.me, self.mac_pub, self.room, self.relay, self.lan = me, mac_pub, room, relay.rstrip("/"), list(lan)
        self.ws = None
        self.tx = self.rx = None
        self.lock = threading.Lock()
        self.next_id = 1
        self.waiting = {}       # id -> queue
        self.hello = None
        self.via = None
        self.events = queue.Queue()

    # ---- 잇기: 같은 Wi-Fi 먼저, 안 되면 중계
    def connect(self, pair=None, name="test phone", prefer=("lan", "relay"), timeout=5):
        last = None
        for how in prefer:
            targets = ["ws://%s/v1/direct" % h for h in self.lan] if how == "lan" else \
                [self.relay.replace("https://", "wss://").replace("http://", "ws://") + "/v1/client/" + self.room]
            for url in targets:
                try:
                    self._open(url, pair, name, timeout)
                    self.via = how
                    return self.hello
                except Refused:
                    raise
                except Exception as e:
                    last = e
        raise ConnectionError("could not reach the Mac: %s" % last)

    def _open(self, url, pair, name, timeout):
        ws = WS.connect(url, timeout=timeout)
        ini = lc.Initiator(self.me, self.mac_pub)
        info = {"v": 1, "name": name, "kind": "test", "app": "linkclient", "lang": "ko"}
        if pair:
            info["pair"] = pair
        ws.send(ini.write1(json.dumps(info).encode()))
        ws.sock.settimeout(timeout)
        while True:
            m = ws.recv()
            if isinstance(m, bytes):
                break
        payload, self.tx, self.rx = ini.read2(m)
        hello = json.loads(payload)
        if not hello.get("ok"):
            ws.close()
            raise Refused(hello.get("why") or "refused")
        ws.sock.settimeout(None)
        self.ws, self.hello = ws, hello
        threading.Thread(target=self._reader, daemon=True).start()

    def close(self):
        if self.ws:
            self.ws.close()

    def _send(self, plain):
        with self.lock:
            self.ws.send(self.tx.encrypt(b"", plain))

    def send_json(self, obj):
        self._send(bytes([K_JSON]) + json.dumps(obj).encode())

    def _reader(self):
        try:
            while True:
                m = self.ws.recv()
                if not isinstance(m, bytes):
                    continue
                p = self.rx.decrypt(b"", m)
                if p[0] == K_DATA:
                    rid = struct.unpack("!I", p[1:5])[0]
                    q = self.waiting.get(rid)
                    if q:
                        q.put(("data", p[5:]))
                    continue
                d = json.loads(p[1:])
                q = self.waiting.get(d.get("id"))
                if q:
                    q.put((d["t"], d))
                else:
                    self.events.put(d)
        except (WSClosed, OSError, lc.NoiseError) as e:
            for q in list(self.waiting.values()):
                q.put(("err", {"msg": "closed"}))
            self.events.put({"t": "closed", "why": str(e)})

    def start(self, method, path, body=b"", headers=None):
        with self.lock:
            rid = self.next_id
            self.next_id += 1
        q = queue.Queue()
        self.waiting[rid] = q
        h = dict(headers or {})
        if body and "Content-Type" not in h:
            h["Content-Type"] = "application/json"
        self.send_json({"t": "req", "id": rid, "m": method, "p": path, "h": h, "len": len(body)})
        for i in range(0, len(body), CHUNK):
            self._send(bytes([K_DATA]) + struct.pack("!I", rid) + body[i:i + CHUNK])
        return rid, q

    def request(self, method, path, body=b"", headers=None, timeout=30):
        if isinstance(body, (dict, list)):
            body = json.dumps(body).encode()
        rid, q = self.start(method, path, body, headers)
        status, hdrs, parts = None, {}, []
        try:
            while True:
                kind, d = q.get(timeout=timeout)
                if kind == "head":
                    status, hdrs = d["s"], d["h"]
                elif kind == "data":
                    parts.append(d)
                elif kind == "end":
                    return status, hdrs, b"".join(parts)
                elif kind == "err":
                    raise ConnectionError(d.get("msg"))
        finally:
            self.waiting.pop(rid, None)

    def cancel(self, rid):
        self.send_json({"t": "cancel", "id": rid})
        self.waiting.pop(rid, None)
