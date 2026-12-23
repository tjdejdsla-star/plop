# -*- coding: utf-8 -*-
"""윈도우판(Rust) plop 을 폰 흉내로 끝에서 끝까지: 폰(linkclient) - 흉내 중계(fake_relay) - 진짜 plop-core.

    python3 link/tests/e2e_pc.py <plop-core 실행 파일> [처음 포트=8870] [--tls] [--sleep] [--keep]     (포트 셋을 쓴다: 서버, 중계, 같은 Wi-Fi)

--tls 진짜 중계처럼 https·wss 로, --sleep PC 가 잠들었다 깨는 것까지(25초 더 걸린다), --keep 자료를 지우지 않는다.

끝난 일 알림까지 보려면 가짜 Claude 의 길을 PLOP_CLAUDE 로 준다(없으면 그 칸은 건너뛴다).
"""
import hashlib
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

from fake_relay import FakeRelay, certificate   # server/ 길도 여기서 잡는다
import linkcrypto as lc
import linkclient as LC
from wsock import WS, WSClosed

os.environ["NO_PROXY"] = os.environ["no_proxy"] = "127.0.0.1,localhost"
BIN = sys.argv[1]
PORT = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2].isdigit() else 8870
RELAY, LAN = PORT + 1, PORT + 2
TLS = "--tls" in sys.argv   # 진짜 중계처럼 https·wss 로
RELAY_URL = ("https://localhost:%d" if TLS else "http://127.0.0.1:%d") % RELAY
results = []


def check(name, cond, extra=""):
    results.append((name, bool(cond)))
    print(("  ok   " if cond else "  FAIL ") + name + (("  " + str(extra)[:400]) if not cond else ""), flush=True)


def until(cond, secs=10.0):
    end = time.time() + secs
    while time.time() < end:
        if cond():
            return True
        time.sleep(0.05)
    return bool(cond())


def call(method, path, body=None):
    """이 PC 의 화면이 부르는 것처럼."""
    data = None if body is None else json.dumps(body).encode()
    rq = urllib.request.Request("http://127.0.0.1:%d%s" % (PORT, path), data=data, method=method, headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(rq, timeout=20) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def status():
    return call("GET", "/internal/link")[1]


def refused(client, **kw):
    try:
        client.connect(**kw)
        return "들어옴"
    except LC.Refused as e:
        return e.why
    except ConnectionError as e:
        return "못 닿음: %s" % e


def lan_open():
    try:
        socket.create_connection(("127.0.0.1", LAN), timeout=1).close()
        return True
    except OSError:
        return False


class Server:
    def __init__(self, box):
        self.box = box
        os.makedirs(os.path.join(box, "data"), exist_ok=True)
        self.config = {"lang": "ko", "link": {"relay": RELAY_URL, "lan_port": LAN, "bonjour": False, "name": "시험 PC"}}
        self.write()

    def write(self):
        with open(os.path.join(self.box, "data", "config.json"), "w", encoding="utf-8") as f:
            json.dump(self.config, f, ensure_ascii=False)

    def start(self):
        env = dict(os.environ, PLOP_DATA=os.path.join(self.box, "data"), PLOP_SERVER_PORT=str(PORT), HOME=self.box, PLOP_SIGNALS="0")
        self.log = open(os.path.join(self.box, "out.txt"), "ab")
        self.proc = subprocess.Popen([BIN], env=env, stdout=self.log, stderr=self.log)
        assert until(lambda: self.up(), 20), "서버가 켜지지 않음"

    def up(self):
        try:
            return call("GET", "/health")[0] == 200
        except OSError:
            return False

    def stop(self):
        self.proc.terminate()
        self.proc.wait(10)
        self.log.close()


def new_client(qr, me=None, lan=()):
    return LC.Client(me or lc.KeyPair.generate(), qr["k"], qr["r"], qr["u"], lan=lan)


def before_pairing(relay):
    s = status()
    check("짝지은 폰이 없으면 중계에 붙지 않음", not relay.dials and not s["relay_online"], relay.dials)
    check("짝지은 폰이 없으면 문도 열지 않음", not lan_open() and s["lan"]["port"] is None)
    check("그래도 잘못된 것처럼 보이지 않음", s["ok"] and s["relay_error"] is None and s["lan"]["on"] and s["lan"]["error"] is None, s)


def pairing(relay):
    code, d = call("POST", "/internal/link/pair", {})
    qr = LC.parse_qr(d["pairing"]["qr"])
    s = status()
    check("QR 에 열쇠·방·중계·이름", code == 200 and len(qr["k"]) == 32 and qr["r"] == s["room"] and qr["u"] == RELAY_URL and qr["n"] == "시험 PC", d)
    check("표는 10분", 590 <= d["pairing"]["expires_in"] <= 600 and s["pairing"]["qr"] == d["pairing"]["qr"])
    check("표가 있으면 중계에 붙음", until(lambda: status()["relay_online"]), status())
    h = relay.dials[-1]["headers"]
    check("중계에 판과 이름을 알림", h.get("x-plop-version") and h.get("user-agent") == "plop-link", h)
    check("틀린 표는 거절", refused(new_client(qr), pair="AAAAAAAAAAAAAAAAAAAAAA", prefer=("relay",)) == "pair-expired")
    check("표 없이 온 모르는 폰은 거절", refused(new_client(qr), prefer=("relay",)) == "unknown-device")
    fake = dict(qr, k=lc.KeyPair.generate().pub)
    check("다른 PC 열쇠로는 악수가 안 됨", refused(new_client(fake), pair=qr["t"], prefer=("relay",), timeout=3).startswith("못 닿음"))
    me = lc.KeyPair.generate()
    phone = new_client(qr, me)
    hello = phone.connect(pair=qr["t"], prefer=("relay",))
    check("중계로 짝짓기", hello.get("ok") and hello["mac"] == "시험 PC" and hello["via"] == "relay" and hello["relay"] == RELAY_URL and hello["push"] is False, hello)
    check("기기 번호가 규약과 같음", hello["device"] == lc.b64u(hashlib.sha256(b"plop-device/1" + me.pub).digest())[:12])
    s = status()
    check("화면에 새 폰과 길이 보임", [(d["name"], d["via"], d["push"]) for d in s["devices"]] == [("test phone", ["relay"], False)] and s["pairing"] is None, s["devices"])
    check("쓴 표는 두 번 못 씀", refused(new_client(qr), pair=qr["t"], prefer=("relay",)) == "pair-expired")
    return qr, me, phone, hello


def requests(phone):
    s, h, b = phone.request("GET", "/state")
    check("상태 받기", s == 200 and h.get("content-type", "").startswith("application/json") and isinstance(json.loads(b), dict), (s, h))
    check("앱이 보는 머리글(새 이름과 옛 이름)", h.get("x-plop-api") == "1" and h.get("x-h" + "ub-api") == "1", h)
    s, h, page = phone.request("GET", "/")
    call("POST", "/firstrun", {})   # 처음 안내를 마쳐야 이 PC 에서도 같은 화면이 열린다
    with urllib.request.urlopen("http://127.0.0.1:%d/" % PORT, timeout=20) as r:
        import gzip
        here = gzip.decompress(r.read()) if r.headers.get("Content-Encoding") == "gzip" else r.read()
    check("큰 화면 파일이 여러 조각으로 그대로", s == 200 and page == here and len(page) > 120000, (s, len(page), len(here)))
    s, h, b = phone.request("HEAD", "/")
    check("HEAD 는 몸이 없음", s == 200 and b == b"")
    for path, want in (("/internal/link", 403), ("/%2Finternal/link/pair", 403), ("/v1/messages", 401)):
        s, _, b = phone.request("GET", path)
        check("폰에 닫힌 주소 " + path, s == want and json.loads(b)["ok"] is False, (s, b))
    s, _, b = phone.request("GET", "/nope")
    check("없는 주소는 404", s == 404)
    big = json.dumps({"id": "x" * 400000}).encode()
    s, _, b = phone.request("POST", "/link/devices/none/forget", big)
    check("조각으로 온 큰 몸이 하나로 모임", s == 404 and "찾지 못했어요" in b.decode(), (s, b[:200]))
    phone.send_json({"t": "ping"})
    ev = phone.events.get(timeout=5)
    check("ping 에 pong", ev["t"] == "pong" and abs(ev["at"] - time.time()) < 5, ev)
    phone.send_json({"t": "req", "id": 900, "m": "POST", "p": "/capture", "h": {}, "len": 101 * 1024 * 1024})
    ev = phone.events.get(timeout=5)
    check("너무 큰 몸은 바로 거절", ev == {"t": "err", "id": 900, "msg": "too big"}, ev)


def stream(phone):
    rid, q = phone.start("GET", "/events")
    kind, head = q.get(timeout=10)
    check("흐름의 머리", kind == "head" and head["h"]["content-type"].startswith("text/event-stream"), head)
    kind, first = q.get(timeout=10)
    check("흐름의 첫 상태", kind == "data" and first.startswith(b"event:"), first[:80])
    phone.request("POST", "/link/devices/none/forget", {})
    s, _, _ = phone.request("GET", "/health")
    check("흐름을 보면서 다른 요청도 됨", s == 200)
    phone.cancel(rid)
    many = [phone.start("GET", "/events")[0] for _ in range(32)]
    time.sleep(0.5)
    _, q = phone.start("GET", "/health")
    kind, d = q.get(timeout=5)
    check("한꺼번에 32개까지", kind == "err" and d["msg"] == "busy", (kind, d))
    for rid in many:
        phone.cancel(rid)
    time.sleep(0.3)
    check("그만두면 자리가 남", phone.request("GET", "/health")[0] == 200)


def two_ways(relay, qr, me):
    near = new_client(qr, me, lan=["127.0.0.1:%d" % LAN])
    hello = near.connect()
    check("같은 Wi-Fi 로 바로", near.via == "lan" and hello["via"] == "lan" and hello["lan"] == status()["lan"]["hints"], hello)
    t = time.time()
    n = sum(len(near.request("GET", "/")[2]) for _ in range(10))
    check("같은 Wi-Fi 로 큰 화면 열 번", n > 1200000, n)
    print("       %.1f MB / %.2f초" % (n / 1e6, time.time() - t))
    check("한 폰이 두 길로", sorted(status()["devices"][0]["via"]) == ["lan", "relay"], status()["devices"])
    raw = near.tx.encrypt(b"", bytes([1]) + b'{"t":"ping"}')
    near.ws.send(raw)
    near.ws.send(raw)
    seen = []
    check("되풀이한 글이면 끊음", until(lambda: seen.append(near.events.get(timeout=5)) or seen[-1]["t"] == "closed"), seen)
    check("다른 주소로 두드리면 404", knock("/other") == b"HTTP/1.1 404")
    idle = [socket.create_connection(("127.0.0.1", LAN), timeout=5) for _ in range(9)]
    idle[0].settimeout(5)
    try:
        cut = idle[0].recv(1) == b""
    except OSError:
        cut = True
    again = new_client(qr, me, lan=["127.0.0.1:%d" % LAN])
    check("모르는 접속이 몰려도 오래된 것부터 끊고 폰은 들어옴", cut and again.connect(prefer=("lan",))["ok"])
    again.close()
    for s in idle:
        s.close()


def knock(path):
    """HTTP 로 두드려 첫 줄만 본다."""
    with socket.create_connection(("127.0.0.1", LAN), timeout=5) as s:
        s.sendall(("GET %s HTTP/1.1\r\nHost: x\r\n\r\n" % path).encode())
        return s.recv(12)


def reconnect(relay, qr, me, phone):
    was = len(relay.dials)
    relay.cut_host()
    check("중계 줄이 끊기면 폰도 앎", until(lambda: any(e["t"] == "closed" for e in drain(phone))))
    check("스스로 다시 붙음", until(lambda: len(relay.dials) > was and status()["relay_online"], 10), len(relay.dials))
    phone = new_client(qr, me)
    check("표 없이 다시 이어짐", phone.connect(prefer=("relay",))["ok"] and phone.request("GET", "/health")[0] == 200)
    relay.stop()
    check("중계가 사라지면 까닭을 적음", until(lambda: (status()["relay_error"] or "").startswith("relay-unreachable"), 10), status()["relay_error"])
    near = new_client(qr, me, lan=["127.0.0.1:%d" % LAN])
    check("중계가 없어도 같은 Wi-Fi 는 됨", near.connect()["ok"] and near.via == "lan")
    near.close()
    relay.start()
    check("중계가 돌아오면 다시 붙음", until(lambda: status()["relay_online"], 20), status()["relay_error"])
    phone = new_client(qr, me)
    phone.connect(prefer=("relay",))
    return phone


def drain(phone):
    out = []
    while not phone.events.empty():
        out.append(phone.events.get())
    return out


def switch(relay, qr, me, phone):
    code, s = call("POST", "/internal/link/relay", {"on": False})
    check("중계 끄기", code == 200 and s["relay_on"] is False and until(lambda: not relay.hosts) and status()["relay_error"] == "off", s)
    check("꺼 두면 다시 붙지 않음", not until(lambda: relay.hosts, 2.5))
    near = new_client(qr, me, lan=["127.0.0.1:%d" % LAN])
    check("꺼도 같은 Wi-Fi 는 됨", near.connect()["ok"])
    near.close()
    check("on 이 참·거짓이 아니면 거절", call("POST", "/internal/link/relay", {"on": 1})[0] == 400)
    code, s = call("POST", "/internal/link/relay", {"on": True})
    check("중계 켜기", s["relay_on"] and until(lambda: status()["relay_online"]))
    phone = new_client(qr, me)
    phone.connect(prefer=("relay",))
    return phone


def notes(relay, phone, hello):
    key, pid = os.urandom(32), relay.register()
    phone.send_json({"t": "push", "push_id": pid, "key": lc.b64u(key)})
    check("알림 받을 자리 등록", phone.events.get(timeout=5) == {"t": "push_ok"} and status()["devices"][0]["push"])
    relay.notes.clear()
    code, d = call("POST", "/internal/link/test", {})
    got = relay.notes[-1] if relay.notes else {}
    check("알림 시험", d == {"ok": True, "sent": 1} and got.get("collapse") == "link-test" and got.get("kind") == "alert", (d, got))
    check("중계에는 잠긴 글만", "알림 시험" not in json.dumps(got, ensure_ascii=False))
    check("그 폰은 열어 봄", json.loads(lc.open_note(key, got["c"])) == {"title": "plop", "body": "알림 시험이에요."})
    phone.send_json({"t": "push", "push_id": "short", "key": "x"})
    phone.events.get(timeout=5)
    check("꼴이 틀린 등록은 앞의 것을 지우지 않음", status()["devices"][0]["push"])
    files = open(os.path.join(BOX, "data", "link", "devices.json"), encoding="utf-8").read()
    check("알림 열쇠는 자료 폴더 목록에 없음", lc.b64u(key) not in files and pid not in files)
    return key, pid


def opened(relay, key):
    """마지막으로 보낸 알림을 그 폰의 열쇠로 연 것."""
    return json.loads(lc.open_note(key, relay.notes[-1]["c"])) if relay.notes else {}


def choices(relay, phone, key):
    """폰이 설정 화면에서 부르는 것들."""
    def ask(method, path, body=None):
        s, _, b = phone.request(method, path, body if body is not None else b"")
        return s, json.loads(b)
    s, d = ask("GET", "/state")
    n = d["notice"]
    check("상태에 알림 고르기와 읽음", n["span"] == "23:00-07:00" and n["push"]["on"] and n["push"]["say"] == "켜짐 · 새 연결 1대" and d["notif_seen"]["unread"] == [], n)
    s, n = ask("POST", "/notify/settings", {"quiet": "", "done": "always"})
    check("알림 고르기 바꾸기", s == 200 and (n["span"], n["quiet"], n["done"]) == ("", False, "always"), n)
    s, d = ask("POST", "/notify/settings", {"done": "loud"})
    check("없는 값은 까닭과 함께 거절", s == 400 and "always" in d["error"], d)
    s, n = ask("POST", "/notify/mute", {"project": "여행", "on": True})
    check("프로젝트를 조용히", n["mute"]["projects"] == ["여행"] and ask("POST", "/notify/mute", {"project": "여행", "on": False})[1]["mute"]["projects"] == [])
    relay.notes.clear()
    s, d = ask("POST", "/push/test", {})
    note = opened(relay, key)
    check("폰에서 시험 알림", d == {"ok": True, "sent": 1} and note.get("title") == "시험 알림이에요" and note["data"] == {"level": 2, "nid": "test", "open": "set", "sound": "plop-n2.caf"}, (d, note))
    s, d = ask("POST", "/push/register", {"token": "ab" * 32, "env": "production"})
    check("앱의 기기 번호를 받음", s == 200 and d["push"]["on"] and ask("POST", "/push/register", {"token": "xyz"})[0] == 400)
    check("잠금 화면 진행 표시는 안 된다고 답함", ask("POST", "/push/live", {"token": "ab" * 32, "activity": "a"}) == (200, {"ok": False}))
    s, d = ask("POST", "/notif/seen", {"at": "2026-01-01 10:00", "asks": [3]})
    check("읽음", d["ok"] and d["at"] == "2026-01-01 10:00:00" and d["asks"] == [3] and d["changed"], d)
    s, d = ask("POST", "/notif/unseen", {"key": "msg:7"})
    check("다시 안 읽음으로", d["unread"] == ["msg:7"] and ask("GET", "/state")[1]["notif_seen"]["unread"] == ["msg:7"], d)
    s, d = ask("POST", "/presence", {"device": "폰", "visible": True, "thread": 4, "app": "iphone"})
    check("보고 있음", d == {"ok": True, "watching": True} and ask("GET", "/presence")[1]["threads"] == [4])
    ask("POST", "/presence", {"device": "폰", "visible": False})
    s, d = ask("GET", "/push/log?days=1")
    check("보낸 알림 기록", s == 200 and [r["kind"] for r in d["recent"]] == ["test"] and list(d["days"].values()) == [{"test": {"sent": 1, "skip": 0}}], d)


def big_file(phone):
    """백업(zip)처럼 디스크에서 바로 나가는 큰 파일과 그 일부."""
    with sqlite3.connect(os.path.join(BOX, "data", "plop.db"), timeout=10) as db:
        db.execute("CREATE TABLE IF NOT EXISTS e2e_filler(b BLOB)")
        db.execute("INSERT INTO e2e_filler VALUES(?)", (os.urandom(3000000),))
    s, _, b = phone.request("POST", "/backup", {}, timeout=60)
    name = json.loads(phone.request("GET", "/backup")[2])["items"][0]["name"] if s == 200 else ""
    t = time.time()
    s, h, whole = phone.request("GET", "/backup/" + name, timeout=60)
    took = time.time() - t
    check("큰 파일이 그대로", s == 200 and len(whole) > 3000000 and whole[:2] == b"PK" and h.get("accept-ranges") == "bytes", (s, len(whole), h))
    print("       중계로 %.1f MB / %.2f초" % (len(whole) / 1e6, took))
    s, h, part = phone.request("GET", "/backup/" + name, headers={"Range": "bytes=1000000-1099999"})
    check("파일의 일부만", s == 206 and part == whole[1000000:1100000] and h["content-range"] == "bytes 1000000-1099999/%d" % len(whole), (s, h))


def sleep_and_wake(server, relay, qr, me):
    """PC 가 잠든 것처럼 프로그램을 멈춰 둔다. 자는 동안 끊긴 줄은 아무도 알려 주지 않으므로 깨자마자 스스로 새로 이어야 한다."""
    before = len(relay.dials)
    server.proc.send_signal(signal.SIGSTOP)
    time.sleep(25)
    woke = time.time()
    server.proc.send_signal(signal.SIGCONT)
    check("깨어나면 바로 중계에 다시 붙음", until(lambda: len(relay.dials) > before and status()["relay_online"], 8), (len(relay.dials) - before, status()))
    print("       깨고 나서 %.1f초" % (time.time() - woke))
    phone = new_client(qr, me)
    check("깨어난 PC 에 폰이 이어짐", phone.connect(prefer=("relay",))["ok"] and phone.request("GET", "/state")[0] == 200)
    phone.close()


def finished_job(server, relay, key):
    """일 하나를 줄에 넣고 켜면 가짜 Claude 가 끝내고, 그 알림이 폰으로 간다."""
    if not os.environ.get("PLOP_CLAUDE"):
        print("  건너뜀 끝난 일 알림 (PLOP_CLAUDE 없음)")
        return
    server.stop()
    with sqlite3.connect(os.path.join(BOX, "data", "plop.db"), timeout=10) as db:
        plan = json.dumps([{"t": "쓰기", "s": "w"}])
        job = db.execute("INSERT INTO jobs(pos,raw,title,cat,body,step,status,plan,created) VALUES(1,'글 쓰기','글 쓰기','작업실','글을 쓴다',1,'queued',?,?)", (plan, time.time())).lastrowid
    relay.notes.clear()
    server.start()
    came = until(lambda: relay.notes, 40)
    note = opened(relay, key)
    check("끝난 일이 폰으로", came and note["title"] == "끝났어요" and note["body"].startswith("글 쓰기") and note["data"]["jobID"] == job and note["data"]["category"] == "HUB_DONE", (note, call("GET", "/jobs/%d" % job)))
    check("앱 그림의 숫자는 내 차례 수", came and relay.notes[-1].get("badge") == call("GET", "/state")[1]["inbox"]["count"], relay.notes)
    relay.notes.clear()
    call("POST", "/jobs/%d/seen" % job, {})
    check("PC 에서 보면 폰의 알림도 지움", until(lambda: relay.notes) and relay.notes[-1]["kind"] == "silent" and opened(relay, key)["data"] == {"clear": ["done-%d" % job]}, relay.notes)
    until(lambda: status()["relay_online"])


def second_phone(relay, qr, me, key):
    _, d = call("POST", "/internal/link/pair", {})
    qr2 = LC.parse_qr(d["pairing"]["qr"])
    relay.notes.clear()
    you = lc.KeyPair.generate()
    other = new_client(qr2, you, lan=qr2["l"])
    hello = other.connect(pair=qr2["t"], name="둘째 폰")
    check("둘째 폰도 짝짓기", hello["ok"] and len(status()["devices"]) == 2)
    check("새 기기를 앞의 폰에 알림", until(lambda: relay.notes) and "둘째 폰" in json.loads(lc.open_note(key, relay.notes[-1]["c"]))["body"])
    s, _, b = other.request("GET", "/link/devices")
    mine = {d["name"]: d["me"] for d in json.loads(b)["devices"]}
    check("기기 목록에서 제 것을 앎", mine == {"test phone": False, "둘째 폰": True}, mine)
    s, _, b = other.request("POST", "/link/devices/%s/forget" % hello["device"], {})
    check("제 기기는 스스로 못 끊음", s == 400 and "이 기기는" in json.loads(b)["error"], b)
    return other, you, qr2


def forget(relay, qr, me, phone, hello, other):
    s, _, b = other.request("POST", "/link/devices/%s/forget" % hello["device"], {})
    check("다른 폰에서 끊기", s == 200 and [d["name"] for d in json.loads(b)["devices"]] == ["둘째 폰"], b)
    seen = []
    check("끊긴 폰에 까닭을 알리고 닫음", until(lambda: seen.extend(drain(phone)) or [e["t"] for e in seen][-2:] == ["bye", "closed"]) and seen[-2]["why"] == "forgotten", seen)
    check("지운 기기는 다시 못 들어옴", refused(new_client(qr, me), prefer=("relay",)) == "unknown-device")
    check("모르는 번호를 끊으면 404", call("POST", "/internal/link/forget", {"id": "nobody"})[0] == 404)


def restart(server, relay, qr, me, other, you):
    server.stop()
    check("끄면 중계에서도 빠짐", until(lambda: not relay.hosts))
    server.start()
    check("다시 켜면 짝지은 폰이 있어 바로 붙음", until(lambda: status()["relay_online"]))
    back = new_client(qr, you)
    check("다시 켜도 같은 열쇠로 이어짐", back.connect(prefer=("relay",))["ok"])
    back.close()
    dup = WS.connect(RELAY_URL.replace("http", "ws") + "/v1/host/" + qr["r"], {"Authorization": relay.dials[-1]["headers"]["authorization"]})
    check("같은 열쇠가 다른 데서 붙으면 물러남", until(lambda: status()["relay_error"] == "replaced"), status()["relay_error"])
    dup.close()
    last = status()["devices"][0]["id"]
    check("마지막 폰을 끊으면", call("POST", "/internal/link/forget", {"id": last})[0] == 200 and status()["devices"] == [])
    check("문이 닫힘", until(lambda: not lan_open()))


def main():
    global BOX
    BOX = tempfile.mkdtemp(prefix="plop-pc-e2e-")
    os.environ["SSL_CERT_FILE"] = os.path.join(BOX, "ca.pem") if TLS else ""
    relay, server = FakeRelay(RELAY, tls=certificate(BOX) if TLS else None), Server(BOX)
    relay.start()
    server.start()
    try:
        before_pairing(relay)
        qr, me, phone, hello = pairing(relay)
        requests(phone)
        stream(phone)
        two_ways(relay, qr, me)
        phone = reconnect(relay, qr, me, phone)
        phone = switch(relay, qr, me, phone)
        key, _ = notes(relay, phone, hello)
        choices(relay, phone, key)
        big_file(phone)
        if "--sleep" in sys.argv:
            sleep_and_wake(server, relay, qr, me)
        finished_job(server, relay, key)
        phone = new_client(qr, me)
        phone.connect(prefer=("relay",))
        other, you, qr2 = second_phone(relay, qr, me, key)
        forget(relay, qr, me, phone, hello, other)
        restart(server, relay, qr, me, other, you)
    finally:
        server.stop()
        if "--keep" in sys.argv:
            print("자료:", BOX)
        else:
            shutil.rmtree(BOX, ignore_errors=True)
    bad = [n for n, ok in results if not ok]
    print("\n%d/%d 통과" % (len(results) - len(bad), len(results)))
    for n in bad:
        print("  안 됨: " + n)
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
