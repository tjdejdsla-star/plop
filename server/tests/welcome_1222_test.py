#!/usr/bin/env python3
"""welcome-1222 처음 만나는 화면(/welcome/)과 plop 지우기(POST /remove). 받아서 깐 모양의 사본 서버로 본다. 지우기 스크립트는 흉내라 아무것도 지우지 않는다."""
import glob, json, os, shutil, subprocess, sys, tempfile, time, urllib.error, urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(HERE, "tests"))
from _kit import free_port  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="welcome-"))
APP, DATA, SAID = T + "/plop/app", T + "/plop/data", T + "/removed"
for d in (APP + "/tools/install", DATA, T + "/home", T + "/Work"):
    os.makedirs(d)
for f in glob.glob(HERE + "/*.py"):   # 파이썬은 놓인 자리로 제 폴더를 안다. 나머지 폴더는 이어만 둔다
    shutil.copy2(f, APP)
for name in os.listdir(HERE):
    if not os.path.exists(APP + "/" + name) and name not in ("data", "tests", "__pycache__"):
        os.symlink(HERE + "/" + name, APP + "/" + name)
with open(APP + "/detect.py", "a") as f:   # 시험하는 Mac 에 깔린 로컬 AI 는 없는 것으로 본다
    f.write("\nSEARCH, APPS = (), {}\n")
with open(APP + "/release.json", "w") as f:
    json.dump({"version": "1.17.0", "repo": "me/plop", "team": ""}, f)
with open(APP + "/tools/install/uninstall.command", "w") as f:
    f.write('env | grep ^PLOP_DEL_ | sort > "%s.part"; mv "%s.part" "%s"\n' % (SAID, SAID, SAID))
with open(DATA + "/config.json", "w") as f:
    f.write("{}")

with open(T + "/no-ai", "w") as f:   # 깔려 있지만 로그인하지 않은 AI
    f.write("#!/bin/sh\necho '{\"loggedIn\": false}'\nexit 1\n")
os.chmod(T + "/no-ai", 0o755)
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:600]))
    if not ok:
        bad.append(name)


port = free_port()
ORIGIN = "http://127.0.0.1:%d" % port
env = dict(os.environ, HOME=T + "/home", PATH="/usr/bin:/bin:/usr/sbin:/sbin", PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_SERVER_PORT=str(port),
           PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_MEMO="0", PLOP_AWAKE="0", PLOP_UPDATE_LOOP="0", PYTHONDONTWRITEBYTECODE="1",
           PLOP_CLAUDE=T + "/no-ai", PLOP_CODEX=T + "/no-ai", PLOP_AGY=T + "/no-ai")
srv = subprocess.Popen([sys.executable, APP + "/server.py"], env=env, stdout=subprocess.DEVNULL, stderr=open(T + "/srv.err", "w"))
OWN = {"Origin": ORIGIN, "X-Plop-Settings": "direct", "Sec-Fetch-Site": "same-origin"}


class Stay(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def call(path, body=None, **head):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(ORIGIN + path, data=data, headers=dict({"Content-Type": "application/json"} if data else {}, **{k.replace("_", "-"): v for k, v in head.items()}))
    try:
        with urllib.request.build_opener(Stay).open(req, timeout=20) as r:
            return r.status, r.headers, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read().decode()


try:
    for _ in range(120):
        try:
            call("/health")
            break
        except OSError:
            time.sleep(0.25)

    print("1. 처음 만나는 화면")
    c, h, _ = call("/welcome")
    check("/welcome 은 /welcome/ 으로", c == 302 and h["Location"] == "/welcome/", (c, dict(h)))
    c, h, page = call("/welcome/")
    check("화면이 열린다", c == 200 and h["Content-Type"].startswith("text/html") and "welcome.js" in page, (c, page[:200]))
    csp = h["Content-Security-Policy"] or ""
    check("바깥 것을 부르지도, 남의 화면에 담기지도 않는다", "default-src 'none'" in csp and "frame-ancestors 'none'" in csp and "http" not in csp, csp)
    kinds = {"welcome.css": "text/css", "welcome.js": "text/javascript", "qr.js": "text/javascript", "scene.js": "text/javascript", "scene.css": "text/css", "live.js": "text/javascript"}
    got = {n: call("/welcome/" + n) for n in kinds}
    check("딸린 파일 여섯", all(got[n][0] == 200 and got[n][1]["Content-Type"].startswith(k) for n, k in kinds.items()), {n: g[0] for n, g in got.items()})
    check("다른 이름은 없다", call("/welcome/server.py")[0] == 404 and call("/welcome/..")[0] == 404)

    print("2. AI 가 없다는 말은 한 번 찾아본 뒤에만")
    seen = []
    for _ in range(80):
        fr = json.loads(call("/state")[2]).get("firstrun") or {}
        at = json.loads(call("/engines")[2])["connect"]["at"]
        seen.append((bool(at), bool(fr.get("no_ai"))))
        if at:
            break
        time.sleep(0.25)
    fr = json.loads(call("/state")[2])["firstrun"]
    check("찾아보기 앞에는 말하지 않는다", not any(no for at, no in seen if not at), seen)
    check("찾아보고 없으면 말한다", seen[-1][0] and fr.get("no_ai") is True and fr["show"] is True, (seen[-3:], fr))

    print("3. 지우기는 이 Mac 의 화면에서만")
    check("받아서 깐 plop 은 지울 수 있다고 알린다", json.loads(call("/update")[2]).get("remove") is True)
    keep = {"keep": True}
    check("화면 표시가 없으면 거절", call("/remove", keep)[0] == 403)
    check("다른 사이트에서 온 것도 거절", call("/remove", keep, **dict(OWN, Origin="http://evil.example"))[0] == 403)
    check("다른 기기에서 온 것도 거절", call("/remove", keep, **dict(OWN, X_Forwarded_For="plop-link"))[0] == 403)
    check("자료를 남길지 말하지 않으면 거절", call("/remove", {}, **OWN)[0] == 400 and call("/remove", {"keep": "yes"}, **OWN)[0] == 400)
    time.sleep(1.4)
    check("거절한 것은 아무것도 돌리지 않는다", not os.path.exists(SAID))
    c, _, out = call("/remove", keep, **OWN)
    check("눌린 화면에 답이 먼저 간다", c == 200 and json.loads(out) == {"ok": True, "started": "remove"} and not os.path.exists(SAID), (c, out))
    for _ in range(60):
        if os.path.exists(SAID):
            break
        time.sleep(0.1)
    said = open(SAID).read().split() if os.path.exists(SAID) else None
    check("자료와 키를 남기고 지운다", said == ["PLOP_DEL_DATA=0", "PLOP_DEL_KEYS=0"], said)
    os.remove(APP + "/release.json")
    c, _, out = call("/remove", keep, **OWN)
    check("원본에서 바로 도는 plop 은 지우지 않는다", c == 409 and json.loads(call("/update")[2])["remove"] is False, (c, out))
finally:
    srv.terminate()
    srv.wait(20)

print("\n%d 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
