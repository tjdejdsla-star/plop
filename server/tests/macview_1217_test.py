#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""macview-1217: 폰 연결 위로 Mac 화면. 시험 plop + 가짜 화면 공유(받은 것을 되돌려 주는 소켓). python3 tests/macview_1217_test.py"""
import base64, json, os, socket, struct, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="macview-"))
os.makedirs(tmp + "/data")


def free():
    s = socket.socket(); s.bind(("127.0.0.1", 0)); p = s.getsockname()[1]; s.close()
    return p


PORT, LAN, VNC = free(), free(), free()
json.dump({"link": {"relay": False, "lan_port": LAN, "lan_bind": "127.0.0.1", "bonjour": False}, "macview": {"port": VNC}},
          open(tmp + "/data/config.json", "w"))
os.environ.update(HUB_DATA=tmp + "/data", HUB_CONFIG=tmp + "/data/config.json", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT),
                  PLOP_LINK_ON="1", HUB_PROBE="0", HUB_SIGNALS="0", HUB_ADDONS="0", HUB_RAM_GATE="0", HUB_SELF_RESTART="0", PYTHONDONTWRITEBYTECODE="1")
os.environ.pop("PLOP_LINK_OFF", None)
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import link  # noqa: E402,F401  (vendor 자리를 길에 더함)
import linkcrypto as lc  # noqa: E402
import peers  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:500])
        raise SystemExit(1)
    ok_n += 1


def vnc(srv):
    while True:
        try:
            c, _ = srv.accept()
        except OSError:
            return
        threading.Thread(target=echo, args=(c,), daemon=True).start()


def echo(c):
    try:
        c.sendall(b"RFB 003.889\n")
        while True:
            d = c.recv(65536)
            if not d:
                return
            c.sendall(d)
            if d.endswith(b"QUIT"):
                return
    except OSError:
        pass
    finally:
        c.close()


def local(path, body=None):
    r = urllib.request.Request("http://127.0.0.1:%d%s" % (PORT, path), data=None if body is None else json.dumps(body).encode(),
                               headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(r, timeout=10) as f:
            return f.status, f.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def unframe(raw):
    out = []
    while raw:
        n = struct.unpack("!I", raw[:4])[0]
        out.append(raw[4:4 + n]); raw = raw[4 + n:]
    return b"".join(out)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], cwd=HUB, stdout=subprocess.DEVNULL, stderr=open(tmp + "/err.log", "w"))
try:
    for _ in range(120):
        try:
            if local("/health")[0] == 200:
                break
        except OSError:
            time.sleep(0.25)
    qr = json.loads(local("/internal/link/pair", {})[1])["pairing"]["qr"]
    q = peers.parse_qr(qr)
    q["lan"] = ["127.0.0.1:%d" % LAN]
    q["relay"] = ""
    kp = lc.KeyPair.generate()
    t = peers.Tunnel(q, kp, pair=q["pair"])

    st = t.json("GET", "/macview/status")
    check("짝지은 기기: link 참, 화면 공유 꺼짐, 사용자 이름", st["link"] and not st["on"] and st["user"], st)
    s, b = local("/macview/status")
    check("Mac 안의 다른 프로그램: link 거짓, 이름 없음", s == 200 and not json.loads(b)["link"] and not json.loads(b)["user"], b)
    check("Mac 안의 다른 프로그램은 못 엶", local("/macview/open", {})[0] == 403)
    s, _, b = t.request("POST", "/macview/open", {})
    check("화면 공유가 꺼져 있으면 까닭을 알림", json.loads(b) == {"ok": False, "error": "sharing-off"}, b)

    ls = socket.create_server(("127.0.0.1", VNC))
    threading.Thread(target=vnc, args=(ls,), daemon=True).start()
    check("켜지면 on", t.json("GET", "/macview/status")["on"])
    sid = t.json("POST", "/macview/open", {})["sid"]
    got = {}
    t2 = peers.Tunnel(q, kp)
    th = threading.Thread(target=lambda: got.update(r=t2.request("GET", "/macview/stream?sid=" + sid)), daemon=True)
    th.start()
    time.sleep(0.5)
    big = os.urandom(20000)
    b64 = lambda x: base64.b64encode(x).decode()
    for n, d in ((1, big), (0, b"first"), (2, b"QUIT")):            # 순서가 바뀌어 와도
        s, _, b = t.request("POST", "/macview/send", {"sid": sid, "n": n, "d": b64(d)})
        check("보내기 %d" % n, s == 200, b)
    th.join(15)
    s, _, raw = got["r"]
    check("차례대로, 빠짐없이 돌아옴", s == 200 and unframe(raw) == b"RFB 003.889\nfirst" + big + b"QUIT", (s, len(raw)))
    check("끝난 화면에는 못 보냄", t.request("POST", "/macview/send", {"sid": sid, "n": 3, "d": ""})[0] == 404)

    sid = t.json("POST", "/macview/open", {})["sid"]
    other = lc.KeyPair.generate()
    q2 = peers.parse_qr(json.loads(local("/internal/link/pair", {})[1])["pairing"]["qr"])
    t3 = peers.Tunnel(dict(q, **{"pair": q2["pair"]}), other, pair=q2["pair"])
    check("다른 기기는 남의 화면에 못 붙음", t3.request("GET", "/macview/stream?sid=" + sid)[0] == 404)
    check("닫기", t.json("POST", "/macview/close", {"sid": sid})["ok"])
    devs = json.loads(local("/internal/link")[1])["devices"]
    me = [d["id"] for d in devs if d["id"] == link.device_id(kp.pub)][0]
    sid = t.json("POST", "/macview/open", {})["sid"]
    check("기기마다 끄기는 Mac 에서만", t.request("POST", "/internal/macview/allow", {"id": me, "on": True})[0] in (403, 404))
    check("화면 보기 끄기", local("/internal/macview/allow", {"id": me, "on": False})[0] == 200)
    check("보던 화면이 닫힘", t.request("GET", "/macview/stream?sid=" + sid)[0] == 404)
    b = t.request("POST", "/macview/open", {})[2]
    check("끈 기기는 못 엶", json.loads(b).get("error") == "not-allowed", b)
    check("다른 기기는 그대로 됨", t3.json("POST", "/macview/open", {})["ok"])
    local("/internal/macview/allow", {"id": me, "on": True})

    # 길: 부른 쪽 길 이름만 바꿔 진짜 판단을 지나게
    import macview
    import config
    class H:
        def __init__(self, via): self.headers = {"X-Plop-Via": via} if via else {}
    check("같은 Wi-Fi 와 Tailscale 만", [macview.way_ok(H(v)) for v in ("lan", "tailscale", "relay", "", "x")] == [True, True, False, False, False])
    check("중계 허용은 Mac 에서만", t.request("POST", "/internal/macview/relay", {"on": True})[0] in (403, 404))
    check("중계 허용 켜기", local("/internal/macview/relay", {"on": True})[0] == 200 and t.json("GET", "/macview/status")["relay"])
    config.reload()
    check("켜면 중계도, 다른 설정은 그대로", macview.way_ok(H("relay")) and config.part("macview")["port"] == VNC)
    sid = t3.json("POST", "/macview/open", {})["sid"]
    check("끄면 열린 화면도 닫힘", local("/internal/macview/relay", {"on": False})[0] == 200 and t3.request("GET", "/macview/stream?sid=" + sid)[0] == 404)
    config.reload()
    check("다시 막힘", not macview.way_ok(H("relay")))
    codes = [json.loads(t.request("POST", "/macview/open", {})[2]).get("error") for _ in range(14)]
    check("한꺼번에 셋까지, 1분에 열두 번까지", "busy" in codes and codes[-1] == "too-many", codes)

    s, h, b = t.request("GET", "/macview/index.html")
    check("보는 화면 파일", s == 200 and b"app.js" in b and "script-src 'self'" in h.get("content-security-policy", ""), (s, h))
    check("폴더 밖 파일은 안 줌", t.request("GET", "/macview/x/../../index.html")[0] == 404)
    print("통과 %d, 실패 0" % ok_n)
finally:
    srv.terminate()
    srv.wait(10)
