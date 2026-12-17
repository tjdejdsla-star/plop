# -*- coding: utf-8 -*-
"""Mac 화면 보기 — 폰 연결(link.py) 위로 이 Mac 을 보고 조종한다.

  폰(브라우저·앱) ── 잠긴 길(같은 Wi-Fi 또는 Tailscale) ── plop ── 이 Mac 의 화면 공유(127.0.0.1:5900)

여기서는 바이트만 옮긴다. 화면 그리기와 Mac 암호 확인은 폰과 Mac 화면 공유가 직접 한다(암호를 보거나 저장하지 않음).
중계로 온 기기에는 열지 않는다("relay": true 로 켠 때만 연다).
짝지은 기기(link.is_link)만 쓸 수 있고, 이 Mac 안의 다른 프로그램이나 터널로 온 요청은 받지 않는다.

  GET  /macview/status            {link, on, user}        짝지은 기기인지, 화면 공유가 켜져 있는지, Mac 사용자 이름(짝지은 기기에만)
  POST /macview/open   {}         {sid}                   화면 공유에 붙는다. 꺼져 있으면 error "sharing-off", 중계로 왔으면 code "need-tailscale"
  GET  /macview/stream?sid=       [길이 4바이트 BE][내용]…  Mac → 폰. 길이 0 은 살아 있다는 표시
  POST /macview/send   {sid,n,d}  폰 → Mac. n 은 0 부터 하나씩(순서가 바뀌어 와도 차례대로 넣음), d 는 base64
  POST /macview/close  {sid}
  GET  /macview/<파일>            보는 화면(web/macview)
  POST /internal/macview/allow {id,on}  그 기기가 화면을 볼 수 있게 할지(이 Mac 안에서만)
  POST /internal/macview/relay {on}     중계로 온 기기에도 열지(이 Mac 안에서만)
  POST /internal/macview/settings Mac 의 화면 공유 설정 창 열기(이 Mac 안에서만)

설정: data/config.json "macview": {"off": true} 면 끈다. "port" 는 시험용.
"""
import base64
import binascii
import getpass
import os
import secrets
import socket
import struct
import subprocess
import threading
import time

import config
import link

WEB = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web", "macview")
MIME = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
        ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".txt": "text/plain; charset=utf-8"}
CSP = ("default-src 'self'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'self'; "
       "img-src 'self' data: blob:; frame-ancestors 'self'; base-uri 'none'; form-action 'none'; object-src 'none'")
MAX_OPEN = 3              # 한꺼번에 보는 수
OPENS_PER_MIN = 12        # 기기마다. 암호를 마구 넣어 보지 못하게(한 번 틀릴 때마다 새로 붙어야 한다)
IDLE = 20                 # 화면이 그대로일 때 이만큼마다 살아 있다는 표시(link 가 120초 조용하면 끊으므로)
WAIT_STREAM = 30          # 붙어 놓고 받으러 오지 않으면 닫음
MAX_AHEAD = 256           # 순서를 기다리며 쌓아 둘 조각 수
SETTINGS = "x-apple.systempreferences:com.apple.Sharing-Settings.extension"

FAR = "밖에서는 Tailscale 로 볼 수 있어요. 폰과 Mac 에서 Tailscale 을 켜고 plop 앱을 완전히 닫았다 다시 열어 주세요. 같은 Wi-Fi 에서는 그냥 열려요."

SESS, LOCK, OPENS = {}, threading.Lock(), {}


class Sess:
    def __init__(self, device, sock):
        self.device, self.sock = device, sock
        self.at, self.streaming = time.time(), False
        self.lock, self.next, self.ahead = threading.Lock(), 0, {}

    def close(self):
        for f in (lambda: self.sock.shutdown(socket.SHUT_RDWR), self.sock.close):
            try:
                f()
            except OSError:
                pass      # 이미 닫힘


def vnc_port():
    return int(config.part("macview").get("port") or 5900)


def sharing_on():
    try:
        socket.create_connection(("127.0.0.1", vnc_port()), timeout=1).close()
        return True
    except OSError:
        return False


def way_ok(h):
    """중계는 켠 때만. 길을 모르면 중계로 본다."""
    return h.headers.get("X-Plop-Via") in ("lan", "tailscale") or config.part("macview").get("relay") is True


def drop(sid):
    with LOCK:
        s = SESS.pop(sid, None)
    if s:
        s.close()


def sweep():
    now = time.time()
    with LOCK:
        old = [k for k, s in SESS.items() if not s.streaming and now - s.at > WAIT_STREAM]
    for k in old:
        drop(k)


def install(srv):
    if config.part("macview").get("off"):
        return
    Bad = srv.Bad

    def device(h):
        if not link.is_link(h.headers):
            raise Bad(403, "폰 연결로 이은 기기에서만 볼 수 있어요.")
        return h.headers.get("X-Plop-Device") or ""

    def mine(h, sid):
        s = SESS.get(str(sid or ""))
        if not s or s.device != device(h) or not way_ok(h):
            raise Bad(404, "끝난 화면이에요.")
        return s

    def r_status(h, qs):
        on = link.is_link(h.headers)
        return {"ok": True, "link": on, "on": sharing_on(), "user": getpass.getuser() if on else "",
                "relay": config.part("macview").get("relay") is True}

    def r_open(h, qs):
        dev = device(h)
        h.body()
        if not link.LINK.screen_ok(dev):
            return {"ok": False, "error": "not-allowed"}
        if not way_ok(h):
            return {"ok": False, "error": FAR, "code": "need-tailscale"}
        sweep()
        now = time.time()
        with LOCK:
            OPENS[dev] = [t for t in OPENS.get(dev, []) if now - t < 60] + [now]
            many, full = len(OPENS[dev]) > OPENS_PER_MIN, len(SESS) >= MAX_OPEN
        if many:
            return {"ok": False, "error": "too-many"}
        if full:
            return {"ok": False, "error": "busy"}
        try:
            sock = socket.create_connection(("127.0.0.1", vnc_port()), timeout=3)
        except OSError:
            return {"ok": False, "error": "sharing-off"}
        sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        sock.settimeout(IDLE)
        sid = secrets.token_urlsafe(18)
        with LOCK:
            SESS[sid] = Sess(dev, sock)
        if not link.LINK.screen_ok(dev):      # 붙는 사이에 껐으면(끄기는 먼저 적고 나서 열린 화면을 닫는다)
            drop(sid)
            return {"ok": False, "error": "not-allowed"}
        return {"ok": True, "sid": sid}

    def r_stream(h, qs):
        sid = (qs.get("sid") or [""])[0]
        s = mine(h, sid)
        with LOCK:
            if s.streaming:
                raise Bad(409, "이미 받고 있어요.")
            s.streaming = True
        link.LINK.note("Mac 화면을 열었어요", link.LINK.device_name(s.device))
        try:
            h.send_response(200)
            h.send_header("Content-Type", "application/octet-stream")
            h.send_header("Cache-Control", "no-store")
            h.send_header("Connection", "close")
            h.end_headers()
            h.close_connection = True
            while True:
                try:
                    data = s.sock.recv(65536)
                except socket.timeout:
                    h.wfile.write(b"\0\0\0\0")
                    h.wfile.flush()
                    continue
                if not data:
                    break
                h.wfile.write(struct.pack("!I", len(data)) + data)
                h.wfile.flush()
        except OSError:
            pass          # 폰이 닫았거나 화면 공유가 끊음
        finally:
            drop(sid)

    def r_send(h, qs):
        d = h.body()
        s = mine(h, d.get("sid"))
        try:
            n, data = int(d.get("n")), base64.b64decode(str(d.get("d") or ""), validate=True)
        except (TypeError, ValueError, binascii.Error):
            raise Bad(400, "모양이 맞지 않아요.")
        with s.lock:
            if n < s.next or n - s.next > MAX_AHEAD:
                raise Bad(409, "차례가 맞지 않아요.")
            s.ahead[n] = data
            try:
                while s.next in s.ahead:
                    s.sock.sendall(s.ahead.pop(s.next))
                    s.next += 1
            except OSError:
                drop(d["sid"])
                raise Bad(404, "끝난 화면이에요.")
        return {"ok": True}

    def r_close(h, qs):
        sid = h.body().get("sid")
        if str(sid or "") in SESS:      # 이미 끝난 것을 닫아 달라는 말은 그대로 받는다
            mine(h, sid)
            drop(sid)
        return {"ok": True}

    def r_file(h, qs, name):
        p = os.path.realpath(os.path.join(WEB, name))
        ext = os.path.splitext(p)[1]
        if not p.startswith(os.path.realpath(WEB) + os.sep) or ext not in MIME or not os.path.isfile(p):
            raise Bad(404, "그런 파일은 없어요.")
        with open(p, "rb") as f:
            data = f.read()
        h.send_response(200)
        h.send_header("Content-Type", MIME[ext])
        h.send_header("Content-Length", str(len(data)))
        h.send_header("Cache-Control", "public, max-age=31536000, immutable" if name.startswith("nv") else "no-cache")
        h.send_header("Content-Security-Policy", CSP)
        h.send_header("X-Content-Type-Options", "nosniff")
        h.end_headers()
        if h.command != "HEAD":
            h.wfile.write(data)

    def r_allow(h, qs):
        d = h.body()
        did, on = str(d.get("id") or ""), d.get("on")
        if not isinstance(on, bool):
            raise Bad(400, "on 은 true 또는 false 여야 해요.")
        if not link.LINK or not link.LINK.set_screen(did, on):
            raise Bad(404, "그 기기를 찾지 못했어요.")
        if not on:
            for k in [k for k, s in list(SESS.items()) if s.device == did]:
                drop(k)      # 보고 있던 화면도 바로 닫는다
        return {"ok": True}

    def r_relay(h, qs):
        on = h.body().get("on")
        if not isinstance(on, bool):
            raise Bad(400, "on 은 true 또는 false 여야 해요.")
        config.save({"macview": dict(config.part("macview"), relay=on)})
        if not on:
            for k in list(SESS):
                drop(k)          # 중계로 보던 화면이 남지 않게 모두 닫는다
        return {"ok": True}

    def r_settings(h, qs):
        h.body()
        subprocess.run(["/usr/bin/open", SETTINGS], timeout=10, check=False)
        return {"ok": True}

    srv.ROUTES.extend([
        (r"/macview/status", "GET", r_status), (r"/macview/open", "POST", r_open),
        (r"/macview/stream", "GET", r_stream), (r"/macview/send", "POST", r_send),
        (r"/macview/close", "POST", r_close),
        (r"/macview/([A-Za-z0-9_][A-Za-z0-9_./-]*)", "GET", r_file),
        (r"/internal/macview/settings", "POST", r_settings),
        (r"/internal/macview/allow", "POST", r_allow),
        (r"/internal/macview/relay", "POST", r_relay),
    ])
