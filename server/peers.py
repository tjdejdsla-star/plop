# -*- coding: utf-8 -*-
"""여러 Mac (대조 709·702, 12-11): 다른 Mac 의 plop 을 이 plop 에 붙여 한 목록으로 보고, 일을 그 Mac 에서 돌린다.

붙는 길은 폰과 똑같은 plop link(QR·Noise IK·같은 Wi-Fi 또는 중계, docs PROTOCOL.md). 이 plop 이 '폰' 자리에 서서
상대 Mac 의 연결 화면 QR 글(plop://pair#…)로 한 번 짝을 짓고, 그다음부터는 상대 Mac 의 기기 목록에 'Mac' 으로 남는다.
상대 Mac 에서 그 기기를 지우면 곧바로 끊긴다. 키는 data/peers/peers.json(600)에만, 상대의 열쇠는 받지 않는다.

GET  /peers                 → {"me", "peers": [{name, online, at, running, me, new, via, error?}]}
POST /peers {"qr"}          → 짝짓기(QR 은 10분·한 번) → {"ok", "peer"}
POST /peers/<이름>/forget   → 이 plop 에서 지우기
GET  /peers/all             → 모든 Mac 한 목록(702): {"items": [{mac, here, id, title, phase, sub}]}
POST /capture {"mac": 이름|"auto"|"here"} → 709: 이름이면 그 Mac 의 plop 으로 넘김, auto 면 이 Mac 이 바쁘고
                              켜진 Mac 이 놀 때만 그쪽(기본은 이 Mac). 답에 mac.
state.macs = [{name, online, running, me}] (붙은 Mac 이 있을 때만)
"""
from __future__ import annotations
from contextlib import suppress

import json
import os
import re
import socket
import struct
import threading
import time
from urllib.parse import parse_qsl, quote

import linkcrypto as lc
import oops
from wsock import WS, WSClosed
import hooks

K_JSON, K_DATA = 1, 2
CHUNK = 60000
EVERY = 30
NAME_RE = re.compile(r"^[^\x00-\x1f/]{1,40}$")
_S = {"store": None, "cache": {}, "worker": None}
_lock = threading.RLock()


def _data():
    return os.environ.get("PLOP_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")


def _path():
    d = os.path.join(_data(), "peers")
    os.makedirs(d, exist_ok=True)
    return os.path.join(d, "peers.json")


@oops.give(dict, OSError, ValueError)
def _load():
    with open(_path(), encoding="utf-8") as f:
        v = json.load(f)
    return v if isinstance(v, dict) else {}


def _save(v):
    p = _path()
    tmp = p + ".tmp"
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        json.dump(v, f, ensure_ascii=False, indent=1)
    os.replace(tmp, p)


def keys():
    with _lock:
        v = _load()
        if not v.get("key"):
            kp = lc.KeyPair.generate()
            v["key"] = lc.b64u(kp.private_bytes())
            v.setdefault("peers", {})
            _save(v)
            return kp
        return lc.KeyPair.from_private(lc.unb64u(v["key"]))


def peers():
    return dict(_load().get("peers") or {})


def my_name():
    with suppress(Exception):
        import link
        if link.LINK:
            return link.LINK.mac_name()
    return socket.gethostname().split(".")[0][:40]


def parse_qr(qr):
    s = str(qr or "").strip()
    if not s.startswith("plop://pair#"):
        raise ValueError("Mac 연결 화면의 QR 글(plop://pair#…)이 아니에요.")
    q = dict(parse_qsl(s.split("#", 1)[1], keep_blank_values=True))
    for k in ("k", "r", "t", "u"):
        if not q.get(k):
            raise ValueError("QR 글이 모자라요.")
    return {"k": q["k"], "room": q["r"], "pair": q["t"], "relay": q["u"].rstrip("/"), "name": (q.get("n") or "Mac")[:40],
            "lan": [h for h in (q.get("l") or "").split(",") if re.fullmatch(r"[0-9A-Za-z.:\[\]-]{3,60}", h)][:6]}


class Tunnel:
    """상대 Mac 의 plop 으로 가는 잠긴 길 하나(요청을 차례로)."""

    def __init__(self, peer, kp, pair=None, timeout=6):
        self.ws, self.via, self.rid = None, None, 0
        urls = [("lan", "ws://%s/v1/direct" % h) for h in peer.get("lan") or []]
        if peer.get("relay") and peer.get("room"):
            urls.append(("relay", peer["relay"].replace("https://", "wss://").replace("http://", "ws://") + "/v1/client/" + peer["room"]))
        last = None
        for via, url in urls:
            try:
                self.ws = WS.connect(url, timeout=timeout)
                self.via = via
                break
            except Exception as e:
                last = e
        if not self.ws:
            raise ConnectionError("닿지 않아요" + (" (%s)" % type(last).__name__ if last else ""))
        self.ws.sock.settimeout(30)
        ini = lc.Initiator(kp, lc.unb64u(peer["k"]))
        hello = {"v": 1, "name": my_name(), "kind": "mac", "app": "plop"}
        if pair:
            hello["pair"] = pair
        self.ws.send(ini.write1(json.dumps(hello, ensure_ascii=False).encode("utf-8")))
        msg = self._recv()
        payload, self.tx, self.rx = ini.read2(msg)
        self.hello = json.loads(payload.decode("utf-8") or "{}")
        if not self.hello.get("ok"):
            self.close()
            raise PermissionError(str(self.hello.get("why") or "refused"))

    def _recv(self):
        while True:
            m = self.ws.recv()
            if isinstance(m, bytes):
                return m

    def request(self, method, path, body=None, headers=None):
        self.rid += 1
        rid = self.rid
        data = json.dumps(body, ensure_ascii=False).encode("utf-8") if isinstance(body, (dict, list)) else (body or b"")
        h = dict(headers or {})
        if isinstance(body, (dict, list)):
            h["Content-Type"] = "application/json"
        req = {"t": "req", "id": rid, "m": method, "p": path, "h": h, "len": len(data)}
        self.ws.send(self.tx.encrypt(b"", bytes([K_JSON]) + json.dumps(req).encode("utf-8")))
        for i in range(0, len(data), CHUNK):
            self.ws.send(self.tx.encrypt(b"", bytes([K_DATA]) + struct.pack("!I", rid) + data[i:i + CHUNK]))
        status, rh, parts = 0, {}, []
        while True:
            plain = self.rx.decrypt(b"", self._recv())
            if not plain:
                continue
            if plain[0] == K_DATA and struct.unpack("!I", plain[1:5])[0] == rid:
                parts.append(plain[5:])
                continue
            if plain[0] != K_JSON:
                continue
            m = json.loads(plain[1:].decode("utf-8"))
            if m.get("id") != rid:
                continue
            if m.get("t") == "head":
                status, rh = int(m.get("s") or 0), m.get("h") or {}
            elif m.get("t") == "end":
                return status, rh, b"".join(parts)
            elif m.get("t") == "err":
                raise ConnectionError(str(m.get("msg") or "err"))

    def json(self, method, path, body=None):
        s, _, b = self.request(method, path, body)
        try:
            out = json.loads(b.decode("utf-8") or "{}")
        except ValueError:
            out = {}
        if s >= 400:
            raise RuntimeError(str(out.get("error") or out.get("msg") or s))
        return out

    def close(self):
        with suppress(Exception):
            self.ws.close()


def pair(qr, kp=None):
    q = parse_qr(qr)
    kp = kp or keys()
    t = Tunnel(q, kp, pair=q["pair"])
    try:
        name = str(t.hello.get("mac") or q["name"])[:40]
        rec = {"k": q["k"], "room": q["room"], "relay": str(t.hello.get("relay") or q["relay"]).rstrip("/"),
               "lan": [x for x in (t.hello.get("lan") or q["lan"]) if isinstance(x, str)][:6] or q["lan"],
               "device": t.hello.get("device"), "added": int(time.time())}
    finally:
        t.close()
    with _lock:
        v = _load()
        v.setdefault("peers", {})[name] = rec
        _save(v)
    poll_one(name, rec)
    return dict(rec, name=name)


def forget(name):
    with _lock:
        v = _load()
        if name not in (v.get("peers") or {}):
            return False
        v["peers"].pop(name)
        _save(v)
    _S["cache"].pop(name, None)
    return True


def open_tunnel(name):
    rec = peers().get(name)
    if not rec:
        raise KeyError(name)
    return Tunnel(rec, keys())


def poll_one(name, rec=None):
    rec = rec or peers().get(name)
    if not rec:
        return None
    c = {"name": name, "at": time.time(), "online": False}
    try:
        t = Tunnel(rec, keys())
        try:
            h = t.json("GET", "/health")
            ib = t.json("GET", "/inbox")
            c.update(online=True, via=t.via, worker=h.get("worker"), version=h.get("version"),
                     running=1 if h.get("worker") == "busy" else 0, me=len(ib.get("me") or []), new=len(ib.get("new") or []),
                     items=[dict(x, phase=p) for p in ("me", "new") for x in (ib.get(p) or [])][:40])
        finally:
            t.close()
    except PermissionError as e:
        c["error"] = "이 Mac 의 연결 목록에서 지워졌어요" if "unknown" in str(e) else str(e)
    except Exception as e:
        c["error"] = "닿지 않아요"
        c["why"] = type(e).__name__
    _S["cache"][name] = c
    return c


def poll_all():
    for name, rec in peers().items():
        poll_one(name, rec)
    st = _S["store"]
    if st:
        with suppress(Exception):
            st.changed()


def listing():
    out = []
    for name in peers():
        c = _S["cache"].get(name) or {"name": name, "online": False}
        out.append({k: c.get(k) for k in ("name", "online", "at", "running", "me", "new", "via", "error", "version") if k in c})
    return {"me": my_name(), "peers": out}


def everything(store):
    """702 모든 Mac 한 목록: 이 Mac 의 내 차례·새 결과 + 붙은 Mac 들의 것, Mac 이름과 함께."""
    items = []
    with oops.quiet():
        import flow
        ib = flow.inbox(store, full=False)
        for p in ("me", "new"):
            for x in ib.get(p) or []:
                items.append({"mac": my_name(), "here": True, "id": x.get("id"), "title": x.get("title"), "phase": p, "sub": x.get("sub")})
    for name in peers():
        c = _S["cache"].get(name) or {}
        for x in c.get("items") or []:
            items.append({"mac": name, "here": False, "id": x.get("id"), "title": x.get("title"), "phase": x.get("phase"), "sub": x.get("sub")})
    items.sort(key=lambda x: (x["phase"] != "me",))
    return {"items": items, "macs": [my_name()] + list(peers())}


def pick(mac, worker=None):
    """709: 넘길 Mac 이름 또는 None(이 Mac)."""
    m = str(mac or "").strip()
    if not m or m in ("here", my_name()):
        return None
    ps = peers()
    if m == "auto":
        w = worker or _S["worker"]
        busy = len(getattr(w, "active", None) or {}) if w else 0
        if busy < 2:
            return None
        idle = [n for n in ps if (_S["cache"].get(n) or {}).get("online") and not (_S["cache"].get(n) or {}).get("running")]
        return idle[0] if idle else None
    if m not in ps:
        raise KeyError(m)
    return m


def forward_capture(d, worker=None):
    """POST /capture 에 mac 이 있으면: 넘길 곳이면 그 Mac 의 답(+mac), 이 Mac 이면 None."""
    name = pick(d.get("mac"), worker)
    if not name:
        return None
    body = {k: v for k, v in d.items() if k != "mac"}
    if any(isinstance(f, dict) and f.get("up") for f in body.get("files") or []):
        import anyfile
        import server
        body["files"] = anyfile.inline(body["files"], server.Bad)
    t = open_tunnel(name)
    try:
        out = t.json("POST", "/capture", body)
    finally:
        t.close()
    out["mac"] = name
    threading.Thread(target=poll_one, args=(name,), daemon=True).start()
    return out


def state_plus(out, *a, **k):
    ps = peers()
    if not ps or not isinstance(out, dict):
        return None
    out["macs"] = [{"name": n, "online": bool((_S["cache"].get(n) or {}).get("online")),
                    "running": (_S["cache"].get(n) or {}).get("running") or 0, "me": (_S["cache"].get(n) or {}).get("me") or 0}
                   for n in ps]
    return None


def install(srv):
    Bad = srv.Bad
    store = srv.STORE
    _S["store"], _S["worker"] = store, srv.WORKER

    def r_list(h, qs):
        return listing()

    def r_pair(h, qs):
        d = h.body() or {}
        try:
            return {"ok": True, "peer": pair(d.get("qr"))}
        except ValueError as e:
            raise Bad(400, str(e))
        except PermissionError as e:
            raise Bad(403, "그 Mac 이 받지 않았어요(%s). QR 은 10분 안에 한 번만 쓸 수 있어요." % e)
        except Exception as e:
            raise Bad(502, "그 Mac 에 닿지 않아요(%s)." % type(e).__name__)

    def r_forget(h, qs, name):
        h.body()
        from urllib.parse import unquote
        if not forget(unquote(name)):
            raise Bad(404, "그런 Mac 이 없어요.")
        return dict(listing(), ok=True)

    def r_all(h, qs):
        return everything(store)

    srv.ROUTES += [(r"/peers", "GET", r_list), (r"/peers", "POST", r_pair),
                   (r"/peers/([^/]+)/forget", "POST", r_forget), (r"/peers/all", "GET", r_all)]
    hooks.post(store, "state", state_plus, by="peers")
    if os.environ.get("PLOP_PEERS_LOOP") != "0":
        def loop():
            while True:
                with oops.quiet():
                    if peers():
                        poll_all()
                time.sleep(EVERY)
        threading.Thread(target=loop, daemon=True, name="peers").start()
    return True
