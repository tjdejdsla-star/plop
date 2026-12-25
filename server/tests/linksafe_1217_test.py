#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""linksafe-1217: 새 기기 알림, 오래 안 쓴 기기 끊기, 기기마다 화면 보기, 기록, 모르는 접속 몰림. python3 tests/linksafe_1217_test.py"""
import json, os, socket, stat, sys, tempfile, time
from _tools import check

PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
tmp = os.path.realpath(tempfile.mkdtemp(prefix="linksafe-"))
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json")
import link  # noqa: E402
import linkcrypto as lc  # noqa: E402

link.HS_SECONDS = 2
CONF = {"relay": False, "lan_port": 0, "lan_bind": "127.0.0.1", "bonjour": False}


def pair(lk, name):
    lk.start_pairing()
    kp = lc.KeyPair.generate()
    dev, why = lk.admit(kp.pub, {"name": name, "pair": lk.pairing["token"]}, "lan")
    check("%s 연결" % name, dev and not why, why)
    return kp, dev["id"]


lk = link.Link(tmp, lambda: 0, conf=dict(CONF))
told = []
lk.notify = lambda *a, **k: told.append((a, k))
a, aid = pair(lk, "첫 폰")
time.sleep(0.2)
check("알릴 다른 기기가 없으면 조용함", not told, told)
lk.set_push(aid, {"push_id": "A" * 22, "key": lc.b64u(os.urandom(32))})
b, bid = pair(lk, "둘째 폰")
phone = b
for _ in range(50):
    if told:
        break
    time.sleep(0.05)
check("새 기기를 먼저 이은 기기에만 알림", len(told) == 1 and told[0][1]["only"] == [aid] and "둘째 폰" in told[0][0][1], told)
check("아는 기기는 다시 알리지 않음", lk.admit(a.pub, {}, "lan")[0] and len(told) == 1)

lk.start_pairing()
near = lk.public_pairing()
check("폰은 10분", near["for"] == "phone" and near["expires_in"] <= 600, near["expires_in"])
lk.start_pairing(far=True)
far = lk.public_pairing()
check("다른 컴퓨터에 붙여 넣을 주소는 하루", far["for"] == "computer" and 86000 < far["expires_in"] <= 86400, far["expires_in"])
word = lk.pairing["token"]
pc, why = lk.admit(lc.KeyPair.generate().pub, {"name": "학교 PC", "pair": word}, "relay")
check("그 주소로 한 번 연결", pc and not why, why)
check("두 번은 안 됨", lk.admit(lc.KeyPair.generate().pub, {"name": "남의 PC", "pair": word}, "relay") == (None, "pair-expired"))
lk.forget(pc["id"])

DAY = 86400
lk.devices[aid]["seen"] = time.time() - 179 * DAY
check("179일은 그대로", lk.admit(a.pub, {}, "lan")[0])
lk.devices[aid]["seen"] = time.time() - 181 * DAY
check("181일이면 알림도 안 감", not lk.push_targets())
check("181일이면 끊김", lk.admit(a.pub, {}, "lan") == (None, "unknown-device") and aid not in lk.devices)
check("파일에서도 빠짐", aid not in open(tmp + "/link/devices.json").read())
lk.conf["expire_days"] = 0
lk.devices[bid]["seen"] = 1
check("expire_days 0 이면 안 끊음", lk.admit(b.pub, {}, "lan")[0])

check("화면 보기는 처음에 켜짐", lk.screen_ok(bid) and lk.status()["devices"][0]["screen"])
lk.set_screen(bid, False)
check("끄면 꺼짐, 다시 켜도 남음", not lk.screen_ok(bid) and not link.Link(tmp, lambda: 0, conf=dict(CONF)).screen_ok(bid))
check("모르는 기기는 화면 안 됨", not lk.screen_ok("nobody") and not lk.set_screen("nobody", True))

time.sleep(0.3)
p = tmp + "/link/log.jsonl"
check("기록 파일은 나만 읽음", stat.S_IMODE(os.stat(p).st_mode) == 0o600)
texts = [e["text"] for e in link.Link(tmp, lambda: 0, conf=dict(CONF)).events]
check("다시 켜도 기록이 남음", "새 기기를 연결했어요" in texts and "오래 안 쓴 기기를 끊었어요" in texts and "Mac 화면 보기를 껐어요" in texts, texts)
link.LOG_KEEP = 5
for i in range(9):
    lk.note("x%d" % i)
check("기록은 정한 줄 수까지만", len(open(p).read().splitlines()) == 5)

lk._start_lan()
try:
    addr = ("127.0.0.1", lk.lan_port)
    held = []
    for _ in range(link.MAX_HS_IP):
        held.append(socket.create_connection(addr))
        time.sleep(0.05)
    extra = socket.create_connection(addr)
    first = held.pop(0)
    first.settimeout(1)
    check("한 주소에서 몰리면 가장 오래된 것을 끊음", first.recv(10) == b"")
    extra.settimeout(1)
    extra.sendall(b"GET / HTTP/1.1\r\n\r\n")
    check("새로 온 것은 받음", extra.recv(12) == b"HTTP/1.1 404")
    t0 = time.time()
    held[0].settimeout(6)
    cut = False
    while time.time() - t0 < 6:          # 조금씩 흘려 보내도
        try:
            held[0].sendall(b"x")
            held[0].settimeout(0.3)
            if held[0].recv(10) == b"":
                cut = True
                break
        except socket.timeout:
            pass
        except OSError:
            cut = True
            break
    check("열쇠 없이 버티면 끊음", cut and time.time() - t0 < 5, time.time() - t0)
    for _ in range(40):
        if not lk.hs:
            break
        time.sleep(0.1)
    check("자리가 모두 돌아옴", not lk.hs, lk.hs)

    class Out(link._LanHandler):         # 부른 쪽 주소만 바꿔 진짜 문을 지나게
        def _talk(self, *a):
            seen.append(self.client_address[0])
    for ip, ok in (("8.8.8.8", False), ("192.168.0.9", True), ("100.73.1.2", True)):
        seen, (a, b) = [], socket.socketpair()
        Out(a, (ip, 5), lk.lan_server)
        check("%s 은 %s" % (ip, "받음" if ok else "안 받음"), bool(seen) == ok and not lk.hs)

    import peers  # noqa: E402
    from wsock import WSClosed  # noqa: E402
    link.PING_EVERY, link.DEAD_AFTER = 0.2, 0.6
    tun = peers.Tunnel({"k": lc.b64u(lk.keys.pub), "lan": ["127.0.0.1:%d" % lk.lan_port]}, phone)
    tun.ws.sock.settimeout(0.1)

    def listens(seconds):
        end = time.time() + seconds
        while time.time() < end:
            try:
                tun.ws.recv()
            except socket.timeout:
                continue
            except (WSClosed, OSError):
                return False
        return True
    check("큰 영상을 받느라 폰이 아무 말이 없어도 살아 있으면 끊지 않음", listens(2.5))
    time.sleep(1.5)
    check("살아 있다는 답도 없으면 끊음", not listens(1))
finally:
    lk.shutdown()
print("모두 통과")
