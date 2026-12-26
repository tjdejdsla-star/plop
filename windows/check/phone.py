# -*- coding: utf-8 -*-
"""폰 연결 점검이 부리는 흉내: 중계(link/tests/fake_relay.py)와 폰(linkclient.py). 바깥에는 닿지 않는다.

    python3 phone.py <중계 포트>        한 줄에 하나씩 JSON 으로 시키면 JSON 한 줄로 답한다
    {"do": "pair", "name": "내 폰", "qr": "…"}   {"do": "ask", "name": "내 폰", "path": "/state"}   {"do": "back", "name": "내 폰"}   {"do": "shared"}
    {"do": "browse", "name": "내 폰", "port": 8800}   그 폰의 브라우저 자리. 여기로 온 요청을 모두 잠긴 길로 나른다
"""
import http.server
import json
import os
import queue
import sys
import threading

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "link", "tests"))
from fake_relay import FakeRelay
import linkclient as LC
import linkcrypto as lc
from wsock import WSClosed

relay = FakeRelay(int(sys.argv[1]))
phones = {}


def pair(d):
    qr = LC.parse_qr(d["qr"])
    phone = phones[d["name"]] = LC.Client(lc.KeyPair.generate(), qr["k"], qr["r"], qr["u"])
    return {"device": phone.connect(pair=qr["t"], name=d["name"], prefer=("relay",))["device"]}


def ask(d):
    status, _, body = phones[d["name"]].request("GET", d["path"], timeout=5)
    return {"status": status, "size": len(body)}


def back(d):
    """끊긴 폰이 다시 들어와 본다."""
    return {"device": phones[d["name"]].connect(name=d["name"], prefer=("relay",))["device"]}


def browse(d):
    class Page(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def carry(self):
            phone = phones[d["name"]]
            body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
            rid, got = phone.start(self.command, self.path, body, {k: v for k, v in self.headers.items() if k.lower() == "content-type"})
            self.close_connection = True
            try:
                for kind, said in iter(got.get, None):
                    if kind == "head":
                        self.send_response(said["s"])
                        for k, v in said["h"].items():
                            self.send_header(k, v)
                        self.send_header("Connection", "close")
                        self.end_headers()
                    elif kind == "data":
                        self.wfile.write(said)
                        self.wfile.flush()
                    else:
                        break
            except OSError:
                phone.cancel(rid)      # 브라우저가 그만 받는다

        do_GET = do_POST = carry

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", d["port"]), Page)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return {}


DO = {"pair": pair, "ask": ask, "back": back, "browse": browse, "shared": lambda d: {"ids": list(relay.shared)}}

relay.start()
print("{}", flush=True)
for line in sys.stdin:
    d = json.loads(line)
    try:
        out = {"ok": True, **DO[d["do"]](d)}
    except (LC.Refused, WSClosed, OSError, queue.Empty) as e:   # 폰이 닿지 못한 것. 다른 틀림은 그대로 죽어 점검이 멈춘다
        out = {"ok": False, "why": str(e) or type(e).__name__}
    print(json.dumps(out), flush=True)
