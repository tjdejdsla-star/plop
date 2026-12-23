#!/usr/bin/env python3
"""먼저 깔린 plop 의 옛 이름을 계속 알아듣는가 (names-1222): 환경 변수·자료 파일·열쇠 머리글·고치기 사본·백업.
앞 판이 만든 자료 폴더와 등록 파일의 값 그대로 서버를 켜 본다. AI 는 부르지 않는다.
python3 tests/oldnames_test.py"""
import http.client, json, os, sqlite3, subprocess, sys, tempfile, time, zipfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import _kit
import oldnames as O

OLD = O.OLD_ENV            # 먼저 깔린 plop 의 등록 파일이 쓰는 앞머리
N = 0


def check(name, ok, more=""):
    global N
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  %s" % (more,)), flush=True)
    if not ok:
        raise SystemExit(1)
    N += 1


print("1. 이름 옮겨 읽기")
e = O.env({OLD + "DATA": "/a", OLD + "PORT": "8787", "PATH": "/bin"})
check("환경 변수: 옛 이름만 있으면 새 이름으로도 읽힌다", e[O.ENV + "DATA"] == "/a" and e[OLD + "DATA"] == "/a", e)
check("서버 포트: 맡긴 일에 주는 PLOP_PORT 와 섞이지 않는다", O.ENV == OLD or (e[O.ENV + "SERVER_PORT"] == "8787" and "PLOP_PORT" not in e), e)
e = O.env({OLD + "DATA": "/a", O.ENV + "DATA": "/b"})
check("둘 다 있으면 새 이름이 먼저", O.ENV == OLD or e[O.ENV + "DATA"] == "/b", e)
T = tempfile.mkdtemp(prefix="plop-oldnames-")
check("자료 파일: 처음 깔면 새 이름", O.db(T) == os.path.join(T, O.DB))
open(os.path.join(T, O.OLD_DB), "w").close()
check("자료 파일: 쓰던 것이 있으면 그 파일", O.db(T) == os.path.join(T, O.OLD_DB))
open(os.path.join(T, O.DB), "w").close()
check("자료 파일: 둘 다 있으면 새 이름", O.db(T) == os.path.join(T, O.DB))
h = {O.OLD_KEY: "k"}
O.headers(h)
check("열쇠 머리글", h[O.KEY] == "k")
B = os.path.join(T, "7")
os.makedirs(os.path.join(B, O.OLD_BOX))
check("하던 고치기 일의 사본은 그 폴더 그대로", O.box(B) == O.OLD_BOX)
check("새 고치기 일은 새 이름", O.box(os.path.join(T, "8")) == O.BOX)

print("2. 지키는 규칙이 두 이름을 모두 본다")
import permissions as P
for f in O.DBS:
    check("기록 파일 %s 을 바깥으로 보내거나 읽는 명령을 비밀로 본다" % f,
          bool(P.SECRET.search("cat ~/x/" + f)) and bool(P.SECRET_FILE.search("cp data/%s /tmp" % f)))
import link, account
check("원격 연결이 옛 앱의 머리글을 넘긴다", O.OLD_KEY.lower() in link.PASS_REQ and O.API[1].lower() in link.PASS_RES and O.API[1].lower() in account.PASS_RES)

print("3. 앞 판의 자료와 등록 값으로 켜기")
D = os.path.join(T, "data")
os.makedirs(D)
import store
st = store.Store(os.path.join(D, O.OLD_DB))       # 앞 판이 남긴 자료 파일
st.add_talk("me", "앞 판에서 한 말")
del st
open(os.path.join(D, "shortcut.key"), "w").write("s3cret")
port = _kit.free_port()
env = {k: v for k, v in os.environ.items() if not k.startswith((O.ENV, OLD)) or k.endswith(("CLAUDE", "CODEX", "AGY", "GH", "SIGNALS"))}
env.update({OLD + "DATA": D, OLD + "PORT": str(port), OLD + "PARALLEL": "0", OLD + "RAM_GATE": "0", OLD + "MACASK": "0", "HOME": T, "PYTHONDONTWRITEBYTECODE": "1"})
env.pop("PLOP_INSIDE", None)
srv = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def call(method, path, body=None, head=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    try:
        c.request(method, path, None if body is None else json.dumps(body), {"Content-Type": "application/json", **(head or {})})
        r = c.getresponse()
        return r.status, dict(r.getheaders()), json.loads(r.read() or b"{}")
    finally:
        c.close()


try:
    for _ in range(150):
        try:
            code, head, out = call("GET", "/state")
            break
        except OSError:
            time.sleep(0.2)
    check("옛 포트 이름으로 켜진다", code == 200)
    check("앞 판의 대화가 그대로 있다", any("앞 판에서 한 말" in (t.get("text") or "") for t in out["talk"]), out.get("talk"))
    check("새 자료 파일을 따로 만들지 않는다", O.DB == O.OLD_DB or not os.path.exists(os.path.join(D, O.DB)), os.listdir(D))
    check("먼저 나간 앱이 보는 머리글도 붙는다", all(head.get(x) == "1" for x in O.API), head)
    check("옛 열쇠 머리글: 틀리면 거절", call("POST", "/capture", {"text": ""}, {O.OLD_KEY: "nope"})[0] == 401)
    check("옛 열쇠 머리글: 맞으면 지나간다", call("POST", "/capture", {"text": ""}, {O.OLD_KEY: "s3cret"})[0] != 401)
finally:
    srv.terminate()
    srv.wait(10)

print("4. 백업")
r = subprocess.run([sys.executable, os.path.join(HERE, "backup.py"), "--why", "시험"], cwd=HERE, env=env, capture_output=True, text=True)
box = os.path.join(D, "backups")
z = [f for f in os.listdir(box) if f.endswith(".zip")] if os.path.isdir(box) else []
check("설치 앱이 부르는 백업이 쓰던 자료 파일을 담는다", z and O.OLD_DB in zipfile.ZipFile(os.path.join(box, z[0])).namelist(), r.stdout + r.stderr)
print("모두 통과 %d" % N)
