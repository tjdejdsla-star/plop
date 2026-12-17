# -*- coding: utf-8 -*-
"""plop 연결(link) — 로그인 없이 폰과 이 Mac 을 잇는다. Orca·Paseo 와 같은 방식.

  1. 짝짓기: Mac 이 자기 열쇠쌍을 갖고, 공개 열쇠·방 이름·한 번 쓰는 짝 표(10분)를 QR 에 담는다.
     폰이 QR 을 찍으면 폰 열쇠가 이 Mac 의 기기 목록에 들어간다. 계정·가입 없음.
  2. 잠긴 길: 폰과 Mac 은 Noise IK(linkcrypto.py)로 둘만 아는 열쇠를 만든다. 그 위로
     plop 요청(HTTP)을 그대로 실어 나른다. 길은 셋 중 되는 것:
       - 같은 Wi-Fi: 폰이 이 Mac 의 연결 자리(기본 47821, Bonjour _plop._tcp)에 바로
       - 밖: 중계(relay/)에 둘 다 바깥으로 붙어 만남. 중계는 잠긴 상자만 옮김
       - Tailscale: 같은 연결 자리를 Tailscale 주소로(QR 에 저절로 들어감)
  3. 알림: 폰이 준 열쇠로 알림 글을 잠가 중계의 /v1/push/send 로 보낸다. 폰이 풀어서 보여 준다.

연결로 온 요청은 바깥(터널)에서 온 것과 똑같이 다룬다(X-Forwarded-For → /internal 막힘).
대신 Noise 로 기기를 이미 확인했으므로 access_guard 는 is_link() 를 보고 Cloudflare 증표를 묻지 않는다.

자료: data/link/keys.json(600, Mac 열쇠·방 열쇠), data/link/devices.json(600)
설정: data/config.json "link": {"off", "relay", "push_url", "lan", "lan_port"}
약속: docs/PROTOCOL.md
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210

import base64
import hashlib
import functools
import plistlib
import hmac
import http.client
import ipaddress
import json
import os
import re
import socket
import socketserver
import struct
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request

_VENDOR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "vendor")
if os.path.isdir(_VENDOR) and _VENDOR not in sys.path:
    sys.path.append(_VENDOR)          # cryptography 를 plop 폴더 안에만 둔 경우

import linkcrypto as lc
from wsock import WS, WSClosed

VERSION = "1.0"
DEFAULT_RELAY = os.environ.get("PLOP_LINK_RELAY") or "https://relay.sungdong.app"   # plop 공개 중계(잠긴 상자만 옮김). 직접 돌리려면 config link.relay
LAN_PORT = 47821
PAIR_SECONDS = 600
MAX_DEVICES = 20
MAX_REQS = 32
MAX_HS, MAX_HS_IP = 48, 8        # 같은 Wi-Fi 에서 아직 누구인지 모르는 접속을 한꺼번에 받는 수(모두, 주소 하나)
HS_SECONDS = 10                  # 그 안에 열쇠를 대지 못하면 끊는다
EXPIRE_DAYS = 180                # 이만큼 안 쓴 기기는 저절로 끊는다(config link.expire_days, 0 이면 끄기)
CHUNK = 60000                    # Noise 한 통(65535) 안에 머리까지 들어가게
PING_EVERY = 25
DEAD_AFTER = 80
PASS_RES = ("content-type", "cache-control", "content-disposition", "x-hub-api", "content-security-policy",
            "x-content-type-options", "etag", "last-modified", "accept-ranges", "content-range", "location")
PASS_REQ = ("content-type", "accept", "last-event-id", "x-hub-key", "accept-language", "range", "if-none-match")
T_OPEN, T_DATA, T_CLOSE = 1, 2, 3
K_JSON, K_DATA = 1, 2

LOG_KEEP = 500

# 연결로 넘긴 요청에만 붙이는 표시. 켤 때마다 새로 만들고 밖에 내보내지 않는다.
MARK = base64.urlsafe_b64encode(os.urandom(24)).decode().rstrip("=")
LINK = None


def _mac_family(product):
    """A product family only. ComputerName can be an arbitrary nickname."""
    model = re.sub(r"[^a-z0-9]", "", product.lower())
    for prefix, family in (("macbookpro", "book-pro"), ("macbookair", "air"),
                           ("macbook", "book"), ("macmini", "mini"),
                           ("macstudio", "studio"), ("macpro", "pro"), ("imac", "imac")):
        if model.startswith(prefix):
            return family
    return ""


@functools.lru_cache(maxsize=1)
def mac_family():
    if sys.platform != "darwin":
        return ""
    # Apple silicon's hw.model often only contains a number such as Mac18,5.
    # Read just the product node. Older Intel models use the family in hw.model.
    try:
        raw = subprocess.check_output(
            ["/usr/sbin/ioreg", "-a", "-p", "IODeviceTree", "-r", "-n", "product", "-d", "1"],
            timeout=2, stderr=subprocess.DEVNULL)
        for node in plistlib.loads(raw):
            product = node.get("product-name", "")
            if isinstance(product, bytes):
                product = product.decode("utf-8", errors="ignore")
            family = _mac_family(str(product))
            if family:
                return family
    except (OSError, ValueError, TypeError, AttributeError, plistlib.InvalidFileException, subprocess.SubprocessError):
        pass
    try:
        product = subprocess.check_output(["/usr/sbin/sysctl", "-n", "hw.model"],
                                          timeout=1, text=True, stderr=subprocess.DEVNULL)
        return _mac_family(product)
    except (OSError, ValueError, subprocess.SubprocessError):
        return ""


def is_link(headers):
    v = headers.get("X-Plop-Link") if headers is not None else None
    return bool(v) and len(v) == len(MARK) and hmac.compare_digest(v, MARK)


def log(msg):
    sys.stderr.write("[link] %s\n" % msg)


def pack_json(obj) -> bytes:
    return bytes([K_JSON]) + json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode("utf-8")


def pack_data(rid: int, chunk: bytes) -> bytes:
    return bytes([K_DATA]) + struct.pack("!I", rid) + chunk


def device_id(pub: bytes) -> str:
    return lc.b64u(hashlib.sha256(b"plop-device/1" + pub).digest())[:12]


def _write_secret(path, obj):
    os.makedirs(os.path.dirname(path), mode=0o700, exist_ok=True)
    safefile.write_json(path, obj, indent=1, mode=0o600)


def local_addresses():
    """같은 Wi-Fi·Tailscale 에서 닿을 만한 IPv4 주소. 사설망(10/8·172.16/12·192.168/16)과 Tailscale(100.64/10)."""
    out = []
    try:
        text = subprocess.run(["/sbin/ifconfig" if os.path.exists("/sbin/ifconfig") else "ifconfig"], capture_output=True, text=True, timeout=3).stdout
        found = re.findall(r"inet (\d+\.\d+\.\d+\.\d+)", text)
    except Exception:
        found = []
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("192.0.2.1", 9))          # 보내지는 않음. 기본 길의 내 주소만 알아냄
        found.insert(0, s.getsockname()[0])
        s.close()
    except Exception as _oops_e:
        oops.note(_oops_e)
    for ip in found:
        a, b = (int(x) for x in ip.split(".")[:2])
        ok = a == 10 or (a == 172 and 16 <= b <= 31) or (a == 192 and b == 168) or (a == 100 and 64 <= b <= 127)
        if ok and ip not in out:
            out.append(ip)
    return out[:4]


def _kill_orphan_bonjour(port):
    """예전 판이 남긴 주인 없는(부모가 launchd) dns-sd _plop._tcp 알림을 거둔다.
    지금 판은 sh 로 감싸 부모가 늘 살아 있으니, 부모가 1 인 것은 주인이 이미 죽은 것뿐이다."""
    try:
        text = subprocess.run(["/bin/ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True, timeout=3).stdout
    except Exception:
        return 0
    n = 0
    for line in text.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and parts[1] == "1" and parts[2].startswith("/usr/bin/dns-sd -R") \
                and " _plop._tcp local " in parts[2]:
            try:
                os.kill(int(parts[0]), 15)
                n += 1
            except Exception as _oops_e:
                oops.note(_oops_e)
    return n


# ---------------------------------------------------------------- 길(transport)
class RelayPipe:
    """중계에 붙은 Mac 연결 하나 위의 폰 하나(cid)."""

    def __init__(self, ws, cid):
        self.ws, self.cid = ws, cid
        self.via = "relay"

    def send(self, data: bytes):
        self.ws.send(struct.pack("!BI", T_DATA, self.cid) + data)

    def close(self, why=""):
        try:
            self.ws.send(struct.pack("!BI", T_CLOSE, self.cid))
        except Exception as _oops_e:
            oops.note(_oops_e)


class LanPipe:
    def __init__(self, ws, via="lan"):
        self.ws = ws
        self.via = via

    def send(self, data: bytes):
        self.ws.send(data)

    def close(self, why=""):
        self.ws.close(4000, why[:60])


# ---------------------------------------------------------------- 폰 하나와의 잠긴 대화
class Session:
    def __init__(self, link, pipe):
        self.link, self.pipe = link, pipe
        self.state = "hs"
        self.lock = threading.Lock()
        self.tx = self.rx = None
        self.device = None
        self.reqs = {}
        self.opened = time.time()
        self.last = time.time()

    def feed(self, data: bytes):
        self.last = time.time()
        try:
            if self.state == "hs":
                self._handshake(data)
            elif self.state == "open":
                self._on_plain(self.rx.decrypt(b"", data))
        except lc.NoiseError as e:
            log("session %s closed: %s" % (self.pipe.via, e))
            self.close("crypto")
        except Exception as e:
            log("session error %s" % type(e).__name__)
            self.close("error")

    def _handshake(self, data):
        r = lc.Responder(self.link.keys)
        try:
            info = json.loads(r.read1(data).decode("utf-8") or "{}")
        except (ValueError, UnicodeDecodeError):
            info = {}
        if not isinstance(info, dict):
            info = {}
        dev, why = self.link.admit(r.rs, info, self.pipe.via)
        if not dev:
            msg, _, _ = r.write2(json.dumps({"v": 1, "ok": False, "why": why}).encode())
            self.pipe.send(msg)
            self.state = "dead"
            self.pipe.close(why)
            return
        hello = {"v": 1, "ok": True, "device": dev["id"], "mac": self.link.mac_name(), "ver": self.link.version,
                 "via": self.pipe.via, "lan": self.link.lan_hints(), "push": bool(dev.get("push")),
                 "relay": self.link.relay}       # 중계를 옮기면 폰이 이것으로 갱신(다시 짝짓지 않아도 됨)
        if family := mac_family():
            hello["mac_family"] = family
        msg, self.tx, self.rx = r.write2(json.dumps(hello, ensure_ascii=False).encode("utf-8"))
        self.device = dev
        self.state = "open"
        self.pipe.send(msg)
        self.link.session_up(self)

    def send_plain(self, plain: bytes):
        with self.lock:
            if self.state != "open":
                raise WSClosed("session closed")
            self.pipe.send(self.tx.encrypt(b"", plain))

    def send_json(self, obj):
        self.send_plain(pack_json(obj))

    def _on_plain(self, plain: bytes):
        if not plain:
            return
        kind = plain[0]
        if kind == K_DATA and len(plain) >= 5:
            rid = struct.unpack("!I", plain[1:5])[0]
            req = self.reqs.get(rid)
            if req:
                req.add(plain[5:])
            return
        if kind != K_JSON:
            return
        m = json.loads(plain[1:].decode("utf-8"))
        t = m.get("t")
        if t == "req":
            if len(self.reqs) >= MAX_REQS:
                self.send_json({"t": "err", "id": m.get("id"), "msg": "busy"})
                return
            req = Req(self, m)
            if req.need > Req.MAX:   # 잘린 몸으로 보내지 않고 바로 거절
                self.send_json({"t": "err", "id": m.get("id"), "msg": "too big"})
                return
            self.reqs[req.id] = req
            if req.need == 0:
                req.start()
        elif t == "cancel":
            req = self.reqs.pop(m.get("id"), None)
            if req:
                req.cancel()
        elif t == "ping":
            self.send_json({"t": "pong", "at": int(time.time())})
        elif t == "push":
            self.link.set_push(self.device["id"], m)
            self.send_json({"t": "push_ok"})
        elif t == "push_off":
            self.link.set_push(self.device["id"], None)
            self.send_json({"t": "push_ok"})
        elif t == "bye":
            self.close("bye")

    def close(self, why=""):
        if self.state == "closed":
            return
        was_open = self.state == "open"
        self.state = "closed"
        for r in list(self.reqs.values()):
            r.cancel()
        self.reqs.clear()
        try:
            self.pipe.close(why)
        except Exception as _oops_e:
            oops.note(_oops_e)
        if was_open:
            self.link.session_down(self)


class _Stay(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


_NO_REDIRECT = urllib.request.build_opener(_Stay)


def _push_url_ok(url):
    """기기가 알려 준 알림 주소: https 이고 바깥(공인) 호스트만."""
    import ipaddress
    import socket
    import urllib.parse
    u = urllib.parse.urlparse(url)
    if u.scheme != "https" or not u.hostname:
        return False
    try:
        ips = {ai[4][0] for ai in socket.getaddrinfo(u.hostname, u.port or 443)}
    except OSError:
        return False
    for x in ips:
        ip = ipaddress.ip_address(x.split("%")[0])
        ip = getattr(ip, "ipv4_mapped", None) or ip
        if not ip.is_global:
            return False
    return bool(ips)


class Req:
    """잠긴 길로 온 HTTP 요청 하나 → 127.0.0.1 의 plop → 답을 조각으로."""

    MAX = 100 * 1024 * 1024

    def __init__(self, sess, m):
        self.sess = sess
        self.id = int(m.get("id") or 0) & 0xFFFFFFFF
        self.method = str(m.get("m") or "GET").upper()[:10]
        self.path = str(m.get("p") or "/")
        if not self.path.startswith("/") or self.path.startswith("//"):
            self.path = "/"
        self.headers = {str(k).lower(): str(v) for k, v in (m.get("h") or {}).items()}
        self.need = max(0, int(m.get("len") or 0))
        self.parts, self.size = [], 0
        self.conn = None
        self.cancelled = False
        self.started = False

    def add(self, data):
        if self.started:   # 다 받은 뒤 늦게 온 조각: 같은 요청이 두 번 돌던 것(12-17 점검 중간)
            return
        self.size += len(data)
        if self.size <= self.MAX:
            self.parts.append(data)
        if self.size >= self.need:
            self.start()

    def start(self):
        if self.started:
            return
        self.started = True
        threading.Thread(target=self.run, name="link-req", daemon=True).start()

    def cancel(self):
        self.cancelled = True
        c = self.conn
        if c is not None:
            try:
                if c.sock:
                    c.sock.shutdown(socket.SHUT_RDWR)
            except Exception as _oops_e:
                oops.note(_oops_e)

    def send(self, plain):
        if self.cancelled:
            return False
        try:
            self.sess.send_plain(plain)
            return True
        except Exception:
            self.cancelled = True
            return False

    def run(self):
        try:
            if self.need > self.MAX:
                self.send(pack_json({"t": "err", "id": self.id, "msg": "too-big"}))
                return
            port = self.sess.link.port_fn() or 8787
            body = b"".join(self.parts) if self.parts else None
            hdrs = {k: v for k, v in self.headers.items() if k in PASS_REQ}
            hdrs["Host"] = "127.0.0.1:%d" % port
            hdrs["X-Forwarded-For"] = "plop-link"        # 바깥에서 온 요청으로 다룸(/internal 막힘)
            hdrs["X-Plop-Link"] = MARK
            hdrs["X-Plop-Device"] = self.sess.device["id"]
            hdrs["X-Plop-Via"] = self.sess.pipe.via
            long_lived = self.path.split("?")[0].rstrip("/") == "/events"
            self.conn = http.client.HTTPConnection("127.0.0.1", port, timeout=None if long_lived else 120)
            if self.cancelled:
                return
            self.conn.request(self.method, self.path, body=body, headers=hdrs)
            resp = self.conn.getresponse()
            h = {k.lower(): v for k, v in resp.getheaders() if k.lower() in PASS_RES}
            if not self.send(pack_json({"t": "head", "id": self.id, "s": resp.status, "h": h})):
                return
            if self.method != "HEAD":
                read1 = getattr(resp, "read1", None)
                while not self.cancelled:
                    chunk = read1(CHUNK) if read1 else resp.read(CHUNK)
                    if not chunk:
                        break
                    if not self.send(pack_data(self.id, chunk)):
                        return
            self.send(pack_json({"t": "end", "id": self.id}))
        except Exception as e:
            if not self.cancelled:
                self.send(pack_json({"t": "err", "id": self.id, "msg": "plop-unreachable"}))
                log("req error %s %s" % (self.path.split("?")[0][:60], type(e).__name__))
        finally:
            self.sess.reqs.pop(self.id, None)
            try:
                if self.conn:
                    self.conn.close()
            except Exception as _oops_e:
                oops.note(_oops_e)


# ---------------------------------------------------------------- 같은 Wi-Fi 연결 자리
class _LanHandler(socketserver.BaseRequestHandler):
    def handle(self):
        link, ip = self.server.link, self.client_address[0]
        # 공유기 없이 인터넷에 바로 붙은 Mac 도 있다. 이 문은 같은 Wi-Fi 와 Tailscale 만 받고, 밖은 중계로 온다
        if ipaddress.ip_address(ip).is_global:
            return
        link.hs_enter(self.request, ip)
        # 조금씩 흘려 보내며 자리를 차지해도 시간이 되면 끊는다
        late = threading.Timer(HS_SECONDS, _cut_sock, (self.request,))
        late.daemon = True
        late.start()
        known = [False]

        def opened():
            if not known[0]:
                known[0] = True
                late.cancel()
                link.hs_leave(self.request)
        try:
            self._talk(link, ip, opened)
        finally:
            opened()

    def _talk(self, link, ip, opened):
        sock = self.request
        sock.settimeout(HS_SECONDS)
        raw = b""
        try:
            while b"\r\n\r\n" not in raw:
                got = sock.recv(4096)
                if not got:
                    return
                raw += got
                if len(raw) > 16384:
                    return
        except OSError:
            return
        head, rest = raw.split(b"\r\n\r\n", 1)
        lines = head.decode("latin-1").split("\r\n")
        parts = lines[0].split(" ")
        if len(parts) < 2 or parts[0] != "GET" or parts[1].split("?")[0] != "/v1/direct":
            body = b"plop link\n"
            sock.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)
            return
        hdrs = {l.split(":", 1)[0].strip().lower(): l.split(":", 1)[1].strip() for l in lines[1:] if ":" in l}
        try:
            ws = WS.accept(sock, hdrs, rest)
        except (WSClosed, OSError):
            return
        via = "tailscale" if ip.startswith("100.") and 64 <= int(ip.split(".")[1]) <= 127 else "lan"
        sess = Session(link, LanPipe(ws, via))
        quiet = 0
        try:
            while sess.state in ("hs", "open") and not link.stop.is_set():
                if sess.state == "open":
                    opened()
                    sock.settimeout(PING_EVERY)
                try:
                    data = ws.recv()
                    quiet = 0
                except socket.timeout:
                    quiet += PING_EVERY
                    if quiet > DEAD_AFTER or sess.state == "hs":
                        break
                    ws.send(b"", opcode=9)
                    continue
                if isinstance(data, bytes):
                    sess.feed(data)
        except (WSClosed, OSError):
            pass
        finally:
            sess.close("gone")


def _cut_sock(sock):
    try:
        sock.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass      # 이미 닫힘


class _LanServer(socketserver.ThreadingTCPServer):
    daemon_threads = True
    allow_reuse_address = True


# ---------------------------------------------------------------- 연결 전체
class Link:
    def __init__(self, data_dir, port_fn, version="", conf=None):
        self.data_dir = data_dir
        self.port_fn = port_fn
        self.version = version
        self.conf = conf if conf is not None else self._read_conf()
        self.dir = os.path.join(data_dir, "link")
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.relay_stop = threading.Event()   # 691-1211 중계만 끄기
        self._started = False
        self.copy_of = None
        self.keys, self.host_token = self._load_keys()
        self.room = lc.room_of(self.host_token)
        self.relay = (self.conf.get("relay") or DEFAULT_RELAY).rstrip("/")
        self.push_url = (self.conf.get("push_url") or self.relay).rstrip("/")
        self.devices = self._load_devices()
        self.pairing = None
        self.sessions = set()
        self.relay_ws = None
        self.relay_online = False
        self.relay_error = None
        self.relay_thread = None
        self.lan_server = None
        self.lan_port = None
        self.lan_error = None
        self.bonjour = None
        self._hints = None
        self.hs = {}          # 같은 Wi-Fi 에서 열쇠를 기다리는 접속 {소켓: 주소}, 오래된 차례
        self.log_lock = threading.Lock()
        self.log_path = os.path.join(self.dir, "log.jsonl")
        self.events = self._load_log()[-20:]      # 최근 일(화면용). 전체는 log.jsonl

    # ---- 파일
    def _read_conf(self):
        try:
            with open(os.path.join(self.data_dir, "config.json"), encoding="utf-8") as f:
                return (json.load(f).get("link") or {})
        except Exception:
            return {}

    def _load_keys(self):
        path = os.path.join(self.data_dir, "link", "keys.json")
        try:
            with open(path, encoding="utf-8") as f:
                d = json.load(f)
            kp, tok = lc.KeyPair.from_private(lc.unb64u(d["mac"])), lc.unb64u(d["room"])
        except Exception:
            kp = lc.KeyPair.generate()
            tok = os.urandom(32)
            _write_secret(path, {"v": 1, "mac": lc.b64u(kp.private_bytes()), "room": lc.b64u(tok),
                                 "made": int(time.time()), "home": os.path.realpath(self.data_dir)})
            return kp, tok
        # 사본 지킴: 시험용으로 data 폴더째 복사한 plop 이 같은 열쇠로 중계에 붙으면 진짜를 밀어낸다.
        # 열쇠를 처음 만든 자리(home)가 아직 살아 있으면 이 plop 은 사본이니 연결을 켜지 않는다. 옮긴 거면(옛 자리가 없음) 새 자리를 기억한다.
        here, home = os.path.realpath(self.data_dir), d.get("home")
        if home != here:
            if home and os.path.exists(os.path.join(home, "link", "keys.json")):
                self.copy_of = home
            else:
                d["home"] = here
                try:
                    _write_secret(path, d)
                except Exception as _oops_e:
                    oops.note(_oops_e)
        return kp, tok

    def _load_devices(self):
        try:
            with open(os.path.join(self.dir, "devices.json"), encoding="utf-8") as f:
                d = json.load(f)
            return {x["id"]: x for x in d.get("devices", []) if x.get("id") and x.get("pub")}
        except Exception:
            return {}

    def _save_devices(self):
        _write_secret(os.path.join(self.dir, "devices.json"),
                      {"v": 1, "devices": sorted(self.devices.values(), key=lambda x: x.get("added", 0))})

    def _load_log(self):
        try:
            with open(self.log_path, encoding="utf-8") as f:
                return [json.loads(x) for x in f.read().splitlines()[-LOG_KEEP:] if x.strip()]
        except (OSError, ValueError):
            return []

    def note(self, text, name=""):
        """기록 한 줄. 파일에도 남겨 다시 켜도 누가 언제 이었는지 볼 수 있게 한다."""
        ev = {"at": int(time.time()), "text": text}
        if name:
            ev["name"] = str(name)[:60]
        self.events.append(ev)
        del self.events[:-20]
        log(text + (": " + ev["name"] if name else ""))
        try:
            with self.log_lock:
                old = self._load_log()[-(LOG_KEEP - 1):]
                os.makedirs(self.dir, mode=0o700, exist_ok=True)
                tmp = self.log_path + ".tmp"
                with open(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w", encoding="utf-8") as f:
                    f.write("".join(json.dumps(x, ensure_ascii=False) + "\n" for x in old + [ev]))
                os.replace(tmp, self.log_path)
        except OSError as _oops_e:
            oops.note(_oops_e)

    # ---- 모르는 접속이 몰려도 plop 이 느려지지 않게
    def hs_enter(self, sock, ip):
        """꽉 차면 새 접속을 막지 않고 가장 오래 버틴 것을 끊는다. 짝지은 폰은 곧바로 열쇠를 대므로 밀리지 않는다."""
        with self.lock:
            same = [s for s, i in self.hs.items() if i == ip]
            old = same[0] if len(same) >= MAX_HS_IP else next(iter(self.hs)) if len(self.hs) >= MAX_HS else None
            self.hs.pop(old, None)
            self.hs[sock] = ip
        if old:
            _cut_sock(old)

    def hs_leave(self, sock):
        with self.lock:
            self.hs.pop(sock, None)

    # ---- 기기마다 화면 보기
    def screen_ok(self, did):
        with self.lock:
            dev = self.devices.get(did)
            return bool(dev) and dev.get("screen", True) is not False

    def set_screen(self, did, on):
        with self.lock:
            dev = self.devices.get(did)
            if not dev:
                return False
            dev["screen"] = bool(on)
            self._save_devices()
            name = dev.get("name")
        self.note("Mac 화면 보기를 켰어요" if on else "Mac 화면 보기를 껐어요", name)
        return True

    def device_name(self, did):
        with self.lock:
            return (self.devices.get(did) or {}).get("name") or ""

    def _expired(self, dev):
        days = self.conf.get("expire_days", EXPIRE_DAYS)
        return isinstance(days, (int, float)) and days > 0 and time.time() - (dev.get("seen") or 0) > days * 86400

    # ---- 이름·주소
    def mac_name(self):
        n = self.conf.get("name")
        if n:
            return str(n)[:60]
        try:
            out = subprocess.run(["/usr/sbin/scutil" if os.path.exists("/usr/sbin/scutil") else "scutil", "--get", "ComputerName"], capture_output=True, text=True, timeout=3).stdout.strip()
            if out:
                return out[:60]
        except Exception as _oops_e:
            oops.note(_oops_e)
        return (socket.gethostname().split(".")[0] or "Mac")[:60]

    def lan_hints(self):
        if not self.lan_port:
            return []
        if self._hints is None or time.time() - self._hints[0] > 60:
            self._hints = (time.time(), ["%s:%d" % (ip, self.lan_port) for ip in local_addresses()])
        return self._hints[1]

    # ---- 짝짓기
    def start_pairing(self):
        tok = lc.b64u(os.urandom(16))
        with self.lock:
            self.pairing = {"token": tok, "until": time.time() + PAIR_SECONDS}
        return self.public_pairing()

    def qr_text(self, tok):
        from urllib.parse import quote
        q = ["v=1", "k=" + lc.b64u(self.keys.pub), "r=" + self.room, "t=" + tok,
             "u=" + quote(self.relay, safe=":/"), "n=" + quote(self.mac_name(), safe="")]
        if family := mac_family():
            q.append("m=" + family)
        hints = self.lan_hints()
        if hints:
            q.append("l=" + ",".join(hints))
        return "plop://pair#" + "&".join(q)

    def public_pairing(self):
        with self.lock:
            p = self.pairing
        if not p or time.time() > p["until"]:
            return None
        return {"qr": self.qr_text(p["token"]), "expires_in": max(0, int(p["until"] - time.time()))}

    def cancel_pairing(self):
        with self.lock:
            self.pairing = None

    def admit(self, pub, info, via):
        """(device, None) 또는 (None, 까닭). 아는 기기면 들이고, 처음이면 짝 표를 확인한다."""
        did = device_id(pub)
        name = str(info.get("name") or "")[:60]
        with self.lock:
            dev = self.devices.get(did)
            if dev:
                if not hmac.compare_digest(lc.unb64u(dev["pub"]), pub):
                    return None, "unknown-device"
                if self._expired(dev):
                    self.devices.pop(did)
                    self._save_devices()
                    gone = dev.get("name")
                    threading.Thread(target=self.note, args=("오래 안 쓴 기기를 끊었어요", gone), daemon=True).start()
                    return None, "unknown-device"
                dev["seen"] = int(time.time())
                dev["via"] = via
                if name:
                    dev["name"] = name
                return dev, None
            tok = info.get("pair")
            p = self.pairing
            if not isinstance(tok, str) or not p or time.time() > p["until"] or not hmac.compare_digest(tok, p["token"]):
                return None, ("pair-expired" if isinstance(tok, str) else "unknown-device")
            if len(self.devices) >= MAX_DEVICES:
                return None, "too-many-devices"
            self.pairing = None                      # 한 번만 쓴다
            dev = {"id": did, "pub": lc.b64u(pub), "name": name or "phone", "kind": str(info.get("kind") or "")[:20],
                   "app": str(info.get("app") or "")[:20], "lang": str(info.get("lang") or "")[:12],
                   "added": int(time.time()), "seen": int(time.time()), "via": via}
            self.devices[did] = dev
            self._save_devices()
        self.note("새 기기를 연결했어요", dev["name"])
        # 내가 하지 않은 연결이면 바로 알 수 있게, 먼저 이어 둔 기기에 알린다
        others = [d for d, _ in self.push_targets() if d != did]
        if others:
            threading.Thread(target=self._tell_new, args=(dev["name"], others), daemon=True).start()
        return dev, None

    def _tell_new(self, name, others):
        import i18n
        say = lambda s: i18n.out(s, i18n.home_lang())
        self.notify(say("새 기기가 연결됐어요"), name + "\n" + say("모르는 기기면 설정 > Mac > 기기에서 끊어 주세요."),
                    only=others, collapse="link-new")

    def forget(self, did):
        with self.lock:
            dev = self.devices.pop(did, None)
            if dev:
                self._save_devices()
            victims = [s for s in self.sessions if s.device and s.device["id"] == did]
        for s in victims:
            try:
                s.send_json({"t": "bye", "why": "forgotten"})
            except Exception as _oops_e:
                oops.note(_oops_e)
            s.close("forgotten")
        if dev:
            self.note("기기를 끊었어요", dev.get("name"))
        return bool(dev)

    def session_up(self, s):
        with self.lock:
            self.sessions.add(s)

    def session_down(self, s):
        with self.lock:
            self.sessions.discard(s)
            self._save_devices()

    # ---- 알림
    def set_push(self, did, m):
        url = str((m or {}).get("url") or "")[:200] or None
        if url and not _push_url_ok(url):   # 로컬·사설 주소로 알림을 보내게 하던 것(SSRF, 12-17 점검 중간). 이름 풀기는 자물쇠 밖에서
            url = None
        with self.lock:
            dev = self.devices.get(did)
            if not dev:
                return
            if m is None:
                dev.pop("push", None)
            else:
                pid, key = str(m.get("push_id") or ""), str(m.get("key") or "")
                try:
                    ok = len(lc.unb64u(key)) == 32 and re.match(r"^[A-Za-z0-9_-]{22}$", pid)
                except Exception:
                    ok = False
                if not ok:
                    return
                dev["push"] = {"id": pid, "key": key, "url": url}
            self._save_devices()

    def push_targets(self):
        with self.lock:
            return [(d["id"], dict(d["push"])) for d in self.devices.values() if d.get("push") and not self._expired(d)]

    def notify(self, title, body="", *, kind="alert", level="active", thread=None, collapse=None, data=None,
               badge=None, only=None):
        """짝지은 폰마다 잠근 알림을 보낸다. 보낸 수를 돌려준다."""
        sent = 0
        for did, p in self.push_targets():
            if only and did not in only:
                continue
            note = {"title": str(title or "")[:120], "body": str(body or "")[:900]}
            if data:
                note["data"] = data
            plain = json.dumps(note, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            while len(plain) > 2000 and note["body"]:
                note["body"] = note["body"][: len(note["body"]) // 2]
                plain = json.dumps(note, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
            req = {"push_id": p["id"], "c": lc.seal_note(lc.unb64u(p["key"]), plain), "kind": kind, "level": level}
            for k, v in (("thread", thread), ("collapse", collapse), ("badge", badge)):
                if v is not None:
                    req[k] = v
            if p.get("url") and not _push_url_ok(p["url"]):   # 보낼 때 다시: 이름이 그사이 로컬 주소로 바뀌었을 수 있다(보안 검토)
                continue
            d = self._post((p.get("url") or self.push_url) + "/v1/push/send", req)
            if d.get("ok"):
                sent += 1
            elif d.get("gone"):
                self.set_push(did, None)
                self.note("알림 번호가 만료돼 지움(%s)" % did)
        return sent

    def _post(self, url, body, timeout=15):
        req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8"), method="POST",
                                     headers={"Content-Type": "application/json", "User-Agent": "plop-link/" + VERSION})
        try:
            with _NO_REDIRECT.open(req, timeout=timeout) as r:   # 넘겨주기(3xx)로 로컬 주소에 닿지 않게
                return json.loads(r.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            try:
                return json.loads(e.read().decode("utf-8"))
            except Exception:
                return {"ok": False, "error": "http-%d" % e.code}
        except Exception as e:
            return {"ok": False, "error": type(e).__name__}

    # ---- 중계
    def start(self):
        if self.copy_of and not self.conf.get("allow_copy") and os.environ.get("PLOP_LINK_COPY") != "1":
            self.relay_error = "copy"
            self.note("다른 plop 의 키를 복사해 온 사본이라 폰 연결을 켜지 않음")
            return
        if self.conf.get("lan", True) is not False:
            self._start_lan()
        self._started = True
        if self.relay_wanted():   # 691-1211
            self.relay_thread = threading.Thread(target=self._relay_loop, name="link-relay", daemon=True)
            self.relay_thread.start()
        else:
            self.relay_error = "off"

    def relay_wanted(self):
        return self.conf.get("relay") is not False and self.conf.get("relay_on", True) is not False

    def set_relay(self, on):
        """691-1211 밖에서도 연결(중계) 켜기·끄기. 끄면 같은 Wi-Fi 에서만 이어진다. 바로 바뀌고 설정에 남는다."""
        import config
        on = bool(on)
        cur = dict(config.get().get("link") or {})
        cur["relay_on"] = on
        config.save({"link": cur})
        self.conf["relay_on"] = on
        if on:
            self.relay_stop.clear()
            if self.relay_error == "off":
                self.relay_error = None
            alive = self.relay_thread is not None and self.relay_thread.is_alive()
            if self._started and self.conf.get("relay") is not False and not alive:
                self.relay_thread = threading.Thread(target=self._relay_loop, name="link-relay", daemon=True)
                self.relay_thread.start()
        else:
            self.relay_stop.set()
            ws = self.relay_ws
            if ws:
                try:
                    ws.close()
                except Exception as _oops_e:
                    oops.note(_oops_e)
            self.relay_online = False
            self.relay_error = "off"
        self.note("밖에서도 연결(중계)을 %s" % ("켰어요" if on else "껐어요"))
        return self.status()

    def shutdown(self):
        self.stop.set()
        ws = self.relay_ws
        if ws:
            ws.close()
        if self.lan_server:
            self.lan_server.shutdown()
            self.lan_server.server_close()
        if self.bonjour:
            try:
                self.bonjour.stdin.close()      # 감싼 sh 가 읽기 끝을 보고 dns-sd 를 끈다
                self.bonjour.wait(3)
            except Exception as _oops_e:
                oops.note(_oops_e)
        for s in list(self.sessions):
            s.close("shutdown")

    def _relay_loop(self):
        wait = 2
        url = self.relay.replace("https://", "wss://").replace("http://", "ws://") + "/v1/host/" + self.room
        while not self.stop.is_set() and not self.relay_stop.is_set():   # 691-1211
            try:
                ws = WS.connect(url, {"Authorization": "Bearer " + lc.b64u(self.host_token),
                                      "X-Plop-Version": self.version})
            except Exception as e:
                self.relay_online = False
                self.relay_error = ("relay-unreachable" if not isinstance(e, WSClosed) else "relay-refused-%s" % getattr(e, "status", 0)) \
                    + ": " + ("%s %s" % (type(e).__name__, e))[:120]
                if self.relay_error != getattr(self, "_last_err", None):
                    self._last_err = self.relay_error
                    log("relay %s" % self.relay_error)
                self.stop.wait(wait)
                wait = min(wait * 2, 60)
                continue
            self.relay_ws, self.relay_online, self.relay_error = ws, True, None
            wait = 2
            log("relay online %s" % self.relay)
            replaced = False
            try:
                self._serve_relay(ws)
            except WSClosed as e:
                replaced = e.code == 4001
                log("relay closed %s" % e)
            except Exception as e:
                log("relay error %s" % type(e).__name__)
            finally:
                self.relay_online = False
                for s in [s for s in list(self.sessions) if isinstance(s.pipe, RelayPipe) and s.pipe.ws is ws]:
                    s.close("relay-gone")
                ws.close()
                if self.relay_ws is ws:
                    self.relay_ws = None
            if replaced:
                # 같은 열쇠로 다른 곳(사본 plop 등)이 붙었다. 서로 밀어내지 않게 오래 쉰다.
                self.relay_error = "replaced"
                self.note("다른 곳에서 같은 Mac 키로 중계에 붙어서 잠시 물러남")
                self.stop.wait(120)
            else:
                self.stop.wait(1)

    def _serve_relay(self, ws):
        ws.sock.settimeout(PING_EVERY)
        pipes = {}
        heard = time.time()
        while not self.stop.is_set():
            for cid, s in list(pipes.items()):      # 열쇠를 대지 않고 자리만 차지한 접속
                if s.state == "hs" and time.time() - s.opened > HS_SECONDS:
                    del pipes[cid]
                    s.close("slow")
            try:
                raw = ws.recv()
            except socket.timeout:
                if time.time() - heard > DEAD_AFTER:
                    raise WSClosed("no answer")
                ws.send("ping")
                continue
            heard = time.time()
            if isinstance(raw, str) or len(raw) < 5:
                continue
            t, cid = struct.unpack("!BI", raw[:5])
            if t == T_OPEN:
                pipes[cid] = Session(self, RelayPipe(ws, cid))
            elif t == T_DATA:
                s = pipes.get(cid)
                if s:
                    s.feed(raw[5:])
                    if s.state in ("dead", "closed"):
                        pipes.pop(cid, None)
            elif t == T_CLOSE:
                s = pipes.pop(cid, None)
                if s:
                    s.state = s.state if s.state != "open" else "open"
                    s.close("client-gone")
            # 오래된 악수 자리 치우기
            if len(pipes) > 64:
                for k in [k for k, s in pipes.items() if s.state == "hs" and time.time() - s.opened > 30]:
                    pipes.pop(k, None)

    # ---- 같은 Wi-Fi
    def _start_lan(self):
        port = int(self.conf.get("lan_port") or LAN_PORT)
        bind = self.conf.get("lan_bind") or "0.0.0.0"
        for p in (port, 0):
            try:
                srv = _LanServer((bind, p), _LanHandler)
                break
            except OSError as e:
                self.lan_error = "port-busy" if p else type(e).__name__
                srv = None
        if not srv:
            return
        srv.link = self
        self.lan_server = srv
        self.lan_port = srv.server_address[1]
        self.lan_error = None
        threading.Thread(target=srv.serve_forever, name="link-lan", daemon=True).start()
        if self.conf.get("bonjour", True) is not False and os.path.exists("/usr/bin/dns-sd"):
            _kill_orphan_bonjour(self.lan_port)
            try:
                # dns-sd 는 plop 이 죽어도 혼자 남는다(다시 켤 때마다 쌓임). 짧은 sh 로 감싸 plop 쪽 파이프가 닫히면 같이 끈다.
                self.bonjour = subprocess.Popen(
                    ["/bin/sh", "-c", '/usr/bin/dns-sd -R "$@" >/dev/null 2>&1 & p=$!; read _; kill $p', "plop-bonjour",
                     self.mac_name(), "_plop._tcp", "local", str(self.lan_port), "v=1", "r=" + self.room[:10]],
                    stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except Exception:
                self.bonjour = None

    # ---- 화면용
    def status(self):
        with self.lock:
            live = {}
            for s in self.sessions:
                if s.device:
                    live.setdefault(s.device["id"], []).append(s.pipe.via)
            devs = [{"id": d["id"], "name": d.get("name"), "kind": d.get("kind"), "added": d.get("added"),
                     "seen": d.get("seen"), "via": live.get(d["id"]) or [], "push": bool(d.get("push")),
                     "screen": d.get("screen", True) is not False}
                    for d in sorted(self.devices.values(), key=lambda x: x.get("added", 0))]
        return {"ok": True, "v": VERSION, "mac": self.mac_name(), "mac_family": mac_family(), "room": self.room, "relay": self.relay,
                "relay_online": self.relay_online, "relay_error": self.relay_error,
                "relay_on": self.relay_wanted(), "relay_say": RELAY_SAY,   # 691-1211
                "lan": {"on": bool(self.lan_port), "port": self.lan_port, "hints": self.lan_hints(),
                        "bonjour": bool(self.bonjour), "error": self.lan_error},
                "devices": devs, "pairing": self.public_pairing(), "events": self.events[-8:]}


# ---------------------------------------------------------------- server.py 에 붙이기
PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web", "link.html")


RELAY_SAY = "집 밖에서도 폰이 이 Mac 에 닿게 중계를 거쳐요. 중계는 잠긴 상자만 옮기고 안을 못 봐요. 끄면 같은 Wi-Fi 에서만 이어져요."


def install(routes, bad, data_dir, port_fn, version=""):
    """/internal/link* 를 더하고 연결을 켠다. /internal 은 Mac 안에서만 열린다. config link.off 면 아무것도 안 함."""
    global LINK
    lk = Link(data_dir, port_fn, version)
    if lk.conf.get("off") or os.environ.get("PLOP_LINK_OFF") == "1":
        return None
    LINK = lk

    def r_status(h, qs):
        return lk.status()

    def r_pair(h, qs):
        h.body()
        return {"ok": True, "pairing": lk.start_pairing()}

    def r_cancel(h, qs):
        h.body()
        lk.cancel_pairing()
        return {"ok": True}

    def r_forget(h, qs):
        d = h.body()
        if not lk.forget(str(d.get("id") or "")):
            raise bad(404, "그 기기를 찾지 못했어요.")
        return {"ok": True}

    def r_relay(h, qs):   # 691-1211
        d = h.body() or {}
        if not isinstance(d.get("on"), bool):
            raise bad(400, "on 은 true 또는 false 여야 해요.")
        return lk.set_relay(d["on"])

    def r_test(h, qs):
        h.body()
        n = lk.notify("plop", "알림 시험이에요.", collapse="link-test")
        return {"ok": True, "sent": n}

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

    def _me(h):   # linkdev-1211 폰 연결을 거쳐 온 요청이면 그 기기 번호(연결 통로가 붙인 표가 맞을 때만 믿음)
        try:
            if h.headers.get("X-Plop-Link") == MARK:
                return str(h.headers.get("X-Plop-Device") or "")
        except Exception as _oops_e:
            oops.note(_oops_e)
        return ""

    def r_devices(h, qs):   # linkdev-1211 아이폰 설정 > Mac > 기기
        me = _me(h)
        return {"devices": [dict(d, me=bool(me) and d["id"] == me) for d in lk.status()["devices"]]}

    def r_dev_forget(h, qs, did):
        h.body()
        if did and did == _me(h):
            raise bad(400, "지금 쓰는 이 기기는 여기서 끊을 수 없어요. 다른 기기나 Mac 에서 끊어 주세요.")
        if not lk.forget(did):
            raise bad(404, "그 기기를 찾지 못했어요.")
        return {"ok": True, "devices": r_devices(h, qs)["devices"]}

    routes[0:0] = [
        (r"/link/devices", "GET", r_devices),
        (r"/link/devices/([A-Za-z0-9_-]{4,80})/forget", "POST", r_dev_forget),
        (r"/internal/link", "GET", r_status),
        (r"/internal/link/pair", "POST", r_pair),
        (r"/internal/link/cancel", "POST", r_cancel),
        (r"/internal/link/forget", "POST", r_forget),
        (r"/internal/link/test", "POST", r_test),
        (r"/internal/link/relay", "POST", r_relay),
        (r"/internal/link/page", "GET", r_page),
    ]
    # 폰 연결은 늘 켜져 있는 진짜 plop(launchd 가 띄운 것, 부모 1)만 켠다. 시험·사본 plop 이 47821 포트·Bonjour·중계를 잡지 않게.
    # 손으로 띄운 plop 에서 켜려면 PLOP_LINK_ON=1 이나 config link.always.
    if os.getppid() == 1 or os.environ.get("PLOP_LINK_ON") == "1" or lk.conf.get("always"):
        lk.start()
    else:
        lk.relay_error = "not-service"
    return lk


def notify(*a, **kw):
    """다른 조각(notice 등)이 부르는 입구. 연결이 꺼져 있으면 0."""
    return LINK.notify(*a, **kw) if LINK else 0


def has_push():
    return bool(LINK and LINK.push_targets())


def from_note(note, skip=None):
    """channels/apns.py 가 짠 알림(note: type·priority·collapse·payload)을 그대로 잠가서 보낸다.
    조용한 시간·묶음·글 다듬기는 apns.Push.plan 이 이미 했으므로 여기선 옮기기만 한다.
    skip: 이 알림을 받지 않을 기기 번호들(notify1-1211 '이 기기는 내 차례만')."""
    if not LINK:
        return 0
    only = None
    if skip:
        only = [d for d, _ in LINK.push_targets() if d not in skip]
        if not only:
            return 0
    pay = dict(note.get("payload") or {})
    aps = pay.pop("aps", {}) or {}
    alert = aps.get("alert") or {}
    if isinstance(alert, str):
        alert = {"body": alert}
    silent = note.get("type") == "background" or (aps.get("content-available") and not alert)
    for k in ("category", "sound"):   # 12-17 중계 알림도 단추·plop 소리를 쓰게(앱의 알림 서비스 확장이 꺼내 씀)
        if aps.get(k) and not silent:
            pay[k] = aps[k]
    return LINK.notify(alert.get("title") or "", alert.get("body") or "",
                       kind="silent" if silent else "alert",
                       level=aps.get("interruption-level") or ("passive" if note.get("priority") == 5 else "active"),
                       thread=aps.get("thread-id"), collapse=note.get("collapse"),
                       badge=aps.get("badge"), data=pay or None, only=only)
