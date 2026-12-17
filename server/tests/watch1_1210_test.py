#!/usr/bin/env python3
"""watch1-1210·polish4-1210 시험: 꺼짐 지켜보기를 바깥 신호 하나로(같은 대상 한 번, 항목마다 알리기만|맡길지 묻기),
몸통을 안 읽는 주소가 다음 요청을 깨뜨리지 않음, 바깥 신호 글은 줄마다 나누지 않음.
python3 tests/watch1_1210_test.py"""
import http.client, json, os, socket, subprocess, sys, tempfile, time
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HUB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="watch1-")
DATA = os.path.join(TMP, "data")
os.makedirs(DATA)
CFG = {"controls": [{"id": "lamp", "label": "시험 등", "check": {"command": ["test", "-f", TMP + "/lamp"]}},
                    {"id": "web2", "label": "웹 서비스", "check": {"http": "http://127.0.0.1:9/x"}}],
       "signals": {"server": {"targets": [{"id": "web", "label": "웹", "url": "http://127.0.0.1:9/x"}]}},
       "engines": {}, "roles": {}}
json.dump(CFG, open(os.path.join(DATA, "config.json"), "w"))
os.environ.update(HUB_DATA=DATA, HUB_CONFIG=os.path.join(DATA, "config.json"), HUB_SIGNALS="0", HUB_LOCKWATCH="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
bad = 0


def check(name, cond, extra=None):
    global bad
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or extra is None else "  %r" % (extra,)), flush=True)
    bad += 0 if cond else 1


print("1. 지켜볼 것 한 목록")
import store as store_mod, signals, controls
st = store_mod.Store(os.path.join(DATA, "hub.db"))
signals.ensure(st)
signals._S["store"] = st
st.set("watch_controls", ["lamp", "web2"])
items = signals.server_items(st, ok=lambda u: False)
ids = [x["id"] for x in items]
check("주소 하나 + 서비스 항목 하나(같은 주소인 web2 는 주소 쪽에 합침)", ids == ["web", "ctl:lamp"], ids)
check("합친 주소 항목은 서비스 이름을 함께 안다", items[0].get("control") == "web2", items[0])
check("기본: 주소는 묻기, 서비스 항목은 알리기만", items[0]["do"] == "ask" and items[1]["do"] == "notify", [x["do"] for x in items])

print("2. 꺼지면 항목의 뜻대로 한 번씩")
fired = []
signals.fire = lambda store, source, key, title, ask, task, **kw: fired.append((key, title))
resolved = []
signals.resolve = lambda store, key, text, who=None: resolved.append(key)
c = signals.conf(st)[0]["server"]
for _ in range(3):
    signals.tick_server(st, c, ok=lambda u: False)
msgs = [m for m in st.msg_list(50) if m.get("nid") == "srv-lamp"]
check("서비스 항목(알리기만)은 알림 한 줄만, 세 번 봐도 한 번", len(msgs) == 1 and "꺼졌어요" in msgs[0]["text"], msgs)
check("주소(묻기)는 맡길지 묻는 신호 한 번", len(fired) == 1 and "웹" in fired[0][1], fired)
check("서비스 화면에도 꺼진 때가 보인다", (controls._watch.get("lamp") or {}).get("down"), controls._watch)
open(TMP + "/lamp", "w").close()
signals.tick_server(st, c, ok=lambda u: True)
msgs = [m for m in st.msg_list(50) if m.get("nid") == "srv-lamp"]
check("다시 켜지면 같은 알림 이름으로 '다시 켜졌어요'", any("다시 켜졌어요" in m["text"] for m in msgs), msgs)
check("주소 쪽 신호는 저절로 내려간다", len(resolved) == 1, resolved)
check("서비스 화면 꺼짐 표시도 풀린다", not (controls._watch.get("lamp") or {}).get("down"))

print("3. 항목마다 고르기")
check("서비스 항목을 맡길지 묻기로", signals.set_server_item(st, "ctl:lamp", "ask") == "ask")
check("모르는 값은 거절", signals.set_server_item(st, "ctl:lamp", "run") is None and signals.set_server_item(st, "nope", "ask") is None)
os.remove(TMP + "/lamp")
fired.clear()
for _ in range(2):
    signals.tick_server(st, c, ok=lambda u: True)
check("묻기로 바꾼 서비스 항목은 맡길지 묻는 신호로", len(fired) == 1 and "시험 등" in fired[0][1], fired)
lst = signals.listing(st)
check("GET /signals 에 지켜보는 것과 고른 뜻", any(x["id"] == "ctl:lamp" and x["do"] == "ask" and x["down"] for x in lst.get("servers") or []), lst.get("servers"))

print("4. 서버: 몸통을 안 읽는 주소 뒤에도 같은 연결이 깨지지 않음")
s = socket.socket()
s.bind(("127.0.0.1", 0))
PORT = s.getsockname()[1]
s.close()
D2 = os.path.join(TMP, "srv")
os.makedirs(D2)
json.dump({"engines": {}, "roles": {}}, open(os.path.join(D2, "config.json"), "w"))
s2 = store_mod.Store(os.path.join(D2, "hub.db"))
import dispatch
dispatch.ensure(s2) if hasattr(dispatch, "ensure") else None
TID = dispatch.new_thread(s2, "시험 줄")
TID = TID["id"] if isinstance(TID, dict) else int(TID)
s2.db.close()
env = dict(os.environ, HUB_DATA=D2, HUB_CONFIG=os.path.join(D2, "config.json"), HUB_WORK_DIR=os.path.join(TMP, "work"), HUB_PORT=str(PORT))
p = subprocess.Popen([sys.executable, "-B", os.path.join(HUB, "server.py")], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
try:
    p.stdout.readline()
    c1 = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    c1.request("POST", "/threads/%d/seen" % TID, body=b"{}", headers={"Content-Type": "application/json"})
    r1 = c1.getresponse()
    r1.read()
    c1.request("GET", "/health")
    r2 = c1.getresponse()
    body = r2.read()
    check("다음 요청이 501 로 깨지지 않는다(%d → %d)" % (r1.status, r2.status), r1.status == 200 and r2.status == 200 and b"version" in body)
    c3 = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    c3.request("POST", "/threads/999999/seen", body=b"{}", headers={"Content-Type": "application/json"})
    r3 = c3.getresponse()
    r3.read()
    check("실패 답은 연결을 닫는다고 알린다(Connection: close)", r3.status == 404 and (r3.getheader("Connection") or "").lower() == "close")
    c1.request("POST", "/threads/%d/seen" % TID, body=b'{"a": "' + b"x" * 5000 + b'"}', headers={"Content-Type": "application/json"})
    c1.getresponse().read()
    c1.request("GET", "/health")
    check("긴 몸통이어도 그대로", c1.getresponse().status == 200)
finally:
    p.terminate()
    p.wait(10)

print("5. 바깥 신호 글은 줄마다 나누지 않음")
src = open(os.path.join(HUB, "worker.py"), encoding="utf-8").read()
check("기계가 보낸 신호(src signal)는 나누기를 건너뛴다", 'pieces = [text] if src == "signal" else rules.split(text)' in src)

print("\n모두 통과" if not bad else "\n실패 %d개" % bad)
sys.exit(1 if bad else 0)
