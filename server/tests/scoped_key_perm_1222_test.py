#!/usr/bin/env python3
"""좁은 키나 맡긴 일로 온 부탁은 권한 단계와 폴더를 고르지 못하고(Super 스레드를 골라도), 앱과 주인 키로 온 부탁은 그대로인지. AI 는 부르지 않는다."""
import http.client, json, os, socket, sqlite3, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = tempfile.mkdtemp()
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    PORT = s.getsockname()[1]
with open(os.path.join(DATA, "shortcut.key"), "w") as f:
    f.write("owner-test-key")
env = dict(os.environ, PLOP_DATA=DATA, PLOP_SERVER_PORT=str(PORT), PLOP_PARALLEL="0", PLOP_MACASK="0")
env.pop("PLOP_INSIDE", None)
srv = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
conn = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)   # 앱처럼 한 연결로 이어 보낸다


def call(path, body, key=None):
    conn.request("POST", path, json.dumps(body), {"Content-Type": "application/json", **({"X-Plop-Key": key} if key else {})})
    r = conn.getresponse()
    return r.status, json.loads(r.read() or b"{}")


def level_of(out):
    """맡겨진 일에 실제로 걸리는 단계."""
    conn.request("GET", "/permissions/of?job=%d" % out["parts"][0]["id"])
    return json.loads(conn.getresponse().read())["level"]


def send(n, key=None, **more):
    return call("/capture", {"text": "보고서 파일 정리해 줘 %s" % n, "mode": "task", **more}, key)


try:
    for _ in range(100):
        try:
            assert call("/worker", {"action": "pause"})[0] == 200
            break
        except OSError:
            conn.close()
            time.sleep(0.2)
    assert call("/permissions", {"level": "basic"})[0] == 200
    key = call("/keys/scoped", {"name": "outer", "scope": ["capture"]})[1]["key"]

    code, out = send("하나", perm="super")
    assert code == 200 and out["perm"]["level"] == "super", out          # 앱에서 고른 단계
    code, out = send("둘", key, perm="super")
    assert code == 200 and out["parts"] and "perm" not in out, out       # 좁은 키: 일은 받고 단계는 버림
    assert send("셋", key, folder="x")[0] == 403
    assert send("여덟", key, mac="x", perm="super")[0] == 403          # 다른 Mac 으로 넘기면 거기서 주인이 고른 단계가 된다
    assert send("아홉", key, site="reuse:1")[0] == 403                 # 다른 일의 작업 자리
    assert send("열", mac="x")[0] == 404                               # 앱은 그대로(그런 Mac 이 없을 뿐)
    with sqlite3.connect(os.path.join(DATA, "plop.db"), timeout=10) as db:   # Super 로 정해 둔 스레드
        thread = db.execute("INSERT INTO threads(project,title,state,created,updated) VALUES(NULL,'시험','open',?,?)", (time.time(),) * 2).lastrowid
    assert call("/permissions", {"thread_level": {"thread": thread, "level": "super"}})[0] == 200
    for n, who, more, want in (("앱", None, {}, "super"), ("키", key, {}, "basic"), ("도구", None, {"capped": True}, "basic"),
                               ("고름", None, {"capped": True, "perm": "super"}, "basic")):
        code, out = send(n, who, thread=thread, **more)
        assert code == 200 and level_of(out) == want, (n, out)   # 앱은 스레드의 단계대로, 나머지는 기본 단계까지만
    code, out = send("넷", perm="auto")
    assert code == 200 and out["perm"]["level"] == "auto", out           # 같은 연결의 다음 요청은 앱 그대로
    code, out = send("다섯", "owner-test-key", perm="read", **{"from": "shortcut"})
    assert code == 200 and out["perm"]["level"] == "read", out
    assert send("여섯", "plp_wrong")[0] == 401
finally:
    srv.terminate()
print("통과  좁은 키는 권한 단계와 폴더를 못 고르고, 앱과 주인 키는 그대로")
