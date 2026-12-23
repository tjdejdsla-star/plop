# -*- coding: utf-8 -*-
"""폰 연결 점검이 부리는 흉내: 중계(link/tests/fake_relay.py)와 폰(linkclient.py). 바깥에는 닿지 않는다.

    python3 phone.py <중계 포트>        한 줄에 하나씩 JSON 으로 시키면 JSON 한 줄로 답한다
    {"do": "pair", "name": "내 폰", "qr": "…"}   {"do": "ask", "name": "내 폰", "path": "/state"}   {"do": "back", "name": "내 폰"}   {"do": "shared"}
"""
import json
import os
import queue
import sys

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


DO = {"pair": pair, "ask": ask, "back": back, "shared": lambda d: {"ids": list(relay.shared)}}

relay.start()
print("{}", flush=True)
for line in sys.stdin:
    d = json.loads(line)
    try:
        out = {"ok": True, **DO[d["do"]](d)}
    except (LC.Refused, WSClosed, OSError, queue.Empty) as e:   # 폰이 닿지 못한 것. 다른 틀림은 그대로 죽어 점검이 멈춘다
        out = {"ok": False, "why": str(e) or type(e).__name__}
    print(json.dumps(out), flush=True)
