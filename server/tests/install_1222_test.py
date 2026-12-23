#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""runtime-1222: 설치하기(tools/install/install.command)를 끝까지 돌려 본다. 처음 깔기, 올리기, 바꾸다 멈췄을 때 앞 판으로 되돌리기.

launchctl·rsync·plutil 같은 Mac 도구는 임시 폴더의 흉내라 어디서나 돌고, 이 Mac 의 plop 은 건드리지 않는다.
진짜 Mac 에서 진짜 설치 파일로 해 보는 것은 .github/scripts/mac-install.sh.   python3 tests/install_1222_test.py"""
import glob, json, os, plistlib, re, shutil, signal, subprocess, sys, tempfile, time, urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import oldnames  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="install1222-"))
BIN, HOME, STATE = T + "/bin", T + "/home", T + "/launchd"
ROOT, AGENTS = HOME + "/Library/Application Support/plop", HOME + "/Library/LaunchAgents"
APP, RUN, DATA, PLIST = ROOT + "/app", ROOT + "/plop.app/Contents/MacOS/plop", ROOT + "/data", AGENTS + "/app.plop.server.plist"
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[-2500:])
        raise SystemExit(1)
    ok_n += 1


# ------------------------------------------------------------ 흉내 낸 Mac 도구 하나(이름마다 다르게 군다)
MAC = r'''
import json, os, plistlib, re, shutil, signal, subprocess, sys, time
name, a, STATE = os.path.basename(sys.argv[0]), sys.argv[1:], os.environ["FAKE_STATE"]


def alive(pid):
    try:
        os.kill(pid, 0)
        with open("/proc/%d/stat" % pid) as f:
            return f.read().rsplit(")", 1)[1].split()[0] != "Z"
    except FileNotFoundError:
        return sys.platform == "darwin"
    except OSError:
        return False


if name == "launchctl":
    label = a[-1].rsplit("/", 1)[-1] if a[0] != "bootstrap" else ""
    p = os.path.join(STATE, label)
    if a[0] == "bootstrap":
        with open(a[2], "rb") as f:
            pl = plistlib.load(f)
        p = os.path.join(STATE, pl["Label"])
        if os.path.exists(p):
            sys.exit("Bootstrap failed: 5: Input/output error")
        with open(pl["StandardOutPath"], "a") as log:
            c = subprocess.Popen(pl["ProgramArguments"], env=dict(pl["EnvironmentVariables"], HOME=os.environ["HOME"]), cwd=pl["WorkingDirectory"],
                                 stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
        with open(p, "w") as f:
            f.write(str(c.pid))
    elif not os.path.exists(p):
        sys.exit(113)
    elif a[0] == "bootout":
        pid = int(open(p).read())
        if alive(pid):
            os.kill(pid, signal.SIGTERM)
            while alive(pid):
                time.sleep(0.02)
        os.remove(p)
    elif a[0] == "print":
        print("state = running" if alive(int(open(p).read())) else "state = not running\nlast exit code = 1")
elif name == "rsync":
    src, dst = a[-2], a[-1]
    if os.environ.get("FAKE_FULL"):
        sys.exit("rsync: write failed on \"%s\": No space left on device (28)" % dst)
    skip = [a[i + 1] for i, x in enumerate(a) if x == "--exclude"]
    def ignore(d, names):
        rel = "/" + os.path.relpath(d, src).replace(".", "", 1).strip("/")
        return [n for n in names if any(s.strip("/") == (os.path.join(rel, n) if s[0] == "/" else n).strip("/") for s in skip)]
    shutil.copytree(src, dst, ignore=ignore, dirs_exist_ok=True, symlinks=True)
elif name == "plutil":
    with open(a[-1], "rb") as f:
        raw = f.read()
    v = json.loads(raw) if raw[:1] == b"{" else plistlib.loads(raw)
    for k in a[a.index("-extract") + 1].split("."):
        v = v[k]
    print(v)
elif name == "xcode-select":
    sys.exit(2)
'''
os.makedirs(BIN), os.makedirs(STATE), os.makedirs(AGENTS)
FAKES = ("launchctl", "rsync", "plutil", "codesign", "osascript", "open", "defaults", "xcrun", "xcode-select")
for name in FAKES:
    with open(BIN + "/" + name, "w") as f:
        f.write("#!%s -I\n" % sys.executable + MAC)
    os.chmod(BIN + "/" + name, 0o755)
swap = lambda text: re.sub(r"/(?:usr/)?s?bin/(%s)\b" % "|".join(FAKES), lambda m: BIN + "/" + m.group(1), text)

SERVER = r'''VERSION = "%s"
import http.server, json, os, sys, time
if os.path.exists(__file__ + ".crash"):
    sys.exit("켜지다 멈춤")
while os.path.exists(__file__ + ".hang"):
    time.sleep(0.05)
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = json.dumps({"version": VERSION, "pid": os.getpid(), "python": sys.argv[0]}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass
s = http.server.HTTPServer(("127.0.0.1", 0), H)
data = os.environ.get("PLOP_DATA") or os.environ["%s"]
with open(os.path.join(data, "port.tmp"), "w") as f: f.write(str(s.server_port))
os.replace(os.path.join(data, "port.tmp"), os.path.join(data, "port"))
s.serve_forever()
'''


def release(ver, runtime="1", trouble=""):
    """나눠 주는 판 하나: 설치하기, 서버(흉내), 서버를 돌릴 plop.app(흉내)."""
    d = T + "/plop-" + ver
    os.makedirs(d + "/app/tools/keyhelper")
    for f in glob.glob(HERE + "/*.py"):
        shutil.copy2(f, d + "/app")
    shutil.copytree(HERE + "/tools/install", d + "/app/tools/install")
    with open(d + "/app/server.py", "w", encoding="utf-8") as f:
        f.write(SERVER % (ver, oldnames.OLD_ENV + "DATA"))
    if trouble:
        open(d + "/app/server.py." + trouble, "w").close()
    with open(d + "/app/release.json", "w") as f:
        json.dump({"version": ver, "repo": "me/plop", "team": ""}, f)
    os.makedirs(d + "/app/bundle/x/data"), os.makedirs(d + "/app/data")
    open(d + "/app/bundle/x/data/keep.txt", "w").close()
    open(d + "/app/data/no.txt", "w").close()
    with open(d + "/app/tools/keyhelper/build.sh", "w") as f:
        f.write("exit 0\n")
    exe = d + "/plop.app/Contents/MacOS/plop"
    os.makedirs(os.path.dirname(exe))
    with open(exe, "w") as f:
        f.write("#!/bin/sh\n# %s\nexec '%s' \"$@\"\n" % (runtime, sys.executable))
    os.chmod(exe, 0o755)
    with open(HERE + "/tools/install/install.command", encoding="utf-8") as f, open(d + "/install.command", "w", encoding="utf-8") as g:
        g.write(swap(f.read()))
    return d


ENV = {"HOME": HOME, "PATH": os.environ["PATH"], "FAKE_STATE": STATE, "PLOP_LANG": "ko", "PLOP_NO_OPEN": "1", "PLOP_PROGRESS": "1",
       "PLOP_APPS": T + "/Applications", "TMPDIR": T}


def install(d, **env):
    r = subprocess.run(["/bin/bash", d + "/install.command"], env=dict(ENV, **env), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
    left = [n for n in (".new", ".old") if os.path.exists(ROOT + "/" + n)]
    check("  임시로 갖춘 자리를 남기지 않는다", not left, (left, r.stdout))
    return r.returncode, r.stdout, [ln[6:] for ln in r.stdout.splitlines() if ln.startswith("@plop ")]


def health(sec=10):
    end = time.time() + sec
    while time.time() < end:
        try:
            with open(DATA + "/port") as f:
                return json.load(urllib.request.urlopen("http://127.0.0.1:%s/health" % f.read().strip(), timeout=5))
        except (OSError, ValueError):
            time.sleep(0.05)
    return {}


def plist():
    with open(PLIST, "rb") as f:
        return plistlib.load(f)


def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


try:
    print("1. 처음 깔기")
    one = release("1.0.0", trouble="crash")
    rc, out, steps = install(one)
    check("켜지지 않으면 멈추고 까닭을 말한다", rc == 1 and steps[-1] == "fail start" and "plop 이 켜지지 않았어요" in out and "켜지다 멈춤" in out, out)
    check("등록도, 켜지지 않는 파일도 남기지 않는다", not os.path.exists(PLIST) and not os.listdir(STATE), os.listdir(AGENTS))
    os.remove(one + "/app/server.py.crash")
    rc, out, steps = install(one)
    check("다시 열면 처음처럼 깔린다", rc == 0 and "plop 을 설치할게요" in out and "새 판" not in out, out)
    check("창이 읽을 줄: 단계와 포트", steps == ["step files", "step start", "step app", "done " + read(DATA + "/port")], steps)
    check("켜졌다", health()["version"] == "1.0.0", health())
    p = plist()
    check("plop.app 이 서버를 돌린다", p["ProgramArguments"] == [RUN, "-s", APP + "/server.py"], p)
    if oldnames.ENV != oldnames.OLD_ENV:   # 옛 이름을 그대로 쓰는 원본에서는 볼 것이 없다
        check("새로 깐 자리에는 옛 이름이 없다", not [k for k in p["EnvironmentVariables"] if k.startswith(oldnames.OLD_ENV)], p)
    check("자료 폴더만 빼고, 이름이 같은 속 폴더는 담는다", os.path.exists(APP + "/bundle/x/data/keep.txt") and not os.path.exists(APP + "/data/no.txt"))
    check("설정이 생겼다", os.path.exists(DATA + "/config.json"))
    check("사용자에게 하는 말에 폴더 자리가 없다", HOME not in "\n".join(ln for ln in out.splitlines() if ln[:1] != "@"), out)

    print("2. 올리기")
    import sqlite3
    with sqlite3.connect(DATA + "/plop.db") as c:
        c.execute("create table memo(t)")
        c.execute("insert into memo values('적어 둔 것')")
    os.makedirs(APP + "/data")   # 앞 판이 제 폴더 안에 자료를 두던 때의 자리
    open(APP + "/data/mine.txt", "w").close()
    was, ran = read(PLIST), os.stat(RUN).st_ino
    rc, out, steps = install(release("1.1.0"))
    check("새 판이 켜졌다", rc == 0 and "새 판으로 바꿀게요" in out and health()["version"] == "1.1.0", out)
    check("끄기 전에 새 파일을 먼저 갖추고, 끈 뒤 백업한다", steps[:3] == ["step files", "step backup", "step start"] and glob.glob(DATA + "/backups/*.zip"), steps)
    check("같은 plop.app 은 그대로 둔다(켜 둔 권한도)", os.stat(RUN).st_ino == ran and read(PLIST) == was)
    check("폴더 안 자료가 따라온다", os.path.exists(APP + "/data/mine.txt"))
    check("앞 판의 코드 묶음이 없으면 등록 파일도 남기지 않는다", not glob.glob(DATA + "/updates/server-*"))

    print("3. 바꾸다 멈추면 앞 판으로")
    pid, was, ran = health()["pid"], read(PLIST), read(RUN)
    bad = release("1.2.0", runtime="2", trouble="crash")
    rc, out, steps = install(bad, FAKE_FULL="1")
    check("저장 공간이 모자라면 쓰던 plop 을 끄지도 않는다", rc == 1 and steps == ["step files", "fail space"] and health()["pid"] == pid, out)
    rc, out, steps = install(bad)
    check("새 판이 안 켜지면 앞 판이 다시 켜진다", rc == 1 and steps[-1] == "fail start" and "쓰던 plop 으로 되돌렸어요" in out and health()["version"] == "1.1.0", out)
    check("등록 파일도, 돌리던 plop.app 도 앞 판의 것", read(PLIST) == was and read(RUN) == ran and os.path.exists(APP + "/data/mine.txt"))
    os.rename(bad + "/app/server.py.crash", bad + "/app/server.py.hang")
    c = subprocess.Popen(["/bin/bash", bad + "/install.command"], env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    end = time.time() + 30
    while time.time() < end and not (os.path.exists(APP + "/server.py.hang") and os.path.exists(STATE + "/app.plop.server") and os.path.exists(ROOT + "/.old/server.plist")):
        time.sleep(0.05)
    time.sleep(0.5)
    c.send_signal(signal.SIGTERM)
    check("켜지기를 기다리다 창을 닫아도 앞 판이 다시 켜진다", c.wait(30) == 143 and health()["version"] == "1.1.0" and read(PLIST) == was and not os.path.exists(ROOT + "/.old"))
    os.makedirs(ROOT + "/.old")   # 바꾸는 사이에 Mac 이 꺼졌던 자리
    subprocess.run([BIN + "/launchctl", "bootout", "gui/0/app.plop.server"], env=ENV, check=True)
    os.rename(APP, ROOT + "/.old/app")
    rc, out, steps = install(bad, FAKE_FULL="1")
    check("바꾸다 Mac 이 꺼졌으면 앞 판부터 제자리로", rc == 1 and "1.1.0" in read(APP + "/server.py")[:20] and os.path.exists(APP + "/data/mine.txt"), out)
    os.remove(bad + "/app/server.py.hang")
    rc, out, steps = install(bad)
    check("그 뒤 다시 하면 새 판으로", rc == 0 and health()["version"] == "1.2.0" and "# 2" in read(RUN), out)

    print("4. Apple 파이썬으로 돌던 판에서 올리고, 되돌리기")
    subprocess.run([BIN + "/launchctl", "bootout", "gui/0/app.plop.server"], env=ENV, check=True)
    shutil.rmtree(ROOT + "/plop.app")
    old = plist()
    old["ProgramArguments"][0] = sys.executable
    del old["AssociatedBundleIdentifiers"]
    old["EnvironmentVariables"] = {oldnames.OLD_ENV + "DATA": DATA, "PATH": os.environ["PATH"]}
    with open(PLIST, "wb") as f:
        plistlib.dump(old, f)
    subprocess.run([BIN + "/launchctl", "bootstrap", "gui/0", PLIST], env=ENV, check=True)
    check("앞 판이 돈다", health()["version"] == "1.2.0")
    was = read(PLIST)
    os.makedirs(DATA + "/updates", exist_ok=True)
    subprocess.run(["tar", "czf", DATA + "/updates/app-1.2.0.tgz", "-C", ROOT, "app"], check=True)   # selfupdate.apply 가 남기는 것
    rc, out, steps = install(release("1.3.0", runtime="3"))
    p = plist()
    check("plop.app 으로 갈아탄다", rc == 0 and p["ProgramArguments"][0] == RUN and health()["version"] == "1.3.0", out)
    check("앞 판이 읽던 이름도 남는다", p["EnvironmentVariables"].get(oldnames.OLD_ENV + "DATA") == DATA, p)
    check("되돌릴 때 쓸 앞 판의 등록 파일을 남긴다", read(DATA + "/updates/server-1.2.0.plist") == was)
    got = subprocess.run([sys.executable, "-c", "import selfupdate; selfupdate.undo(popen=lambda argv, **k: print(argv[1]))"], cwd=APP,
                         env=dict(ENV, PLOP_DATA=DATA), capture_output=True, text=True)
    script = got.stdout.strip()
    subprocess.run(["/bin/bash", "-c", swap(read(script)).replace("/usr/bin/tar", "tar")], env=ENV, check=True)
    check("앞 판으로 되돌리면 앞 판을 돌리던 것으로 켠다", health()["version"] == "1.2.0" and read(PLIST) == was, got.stderr)
finally:
    subprocess.run([BIN + "/launchctl", "bootout", "gui/0/app.plop.server"], env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    os.environ.get("KEEP_T") or shutil.rmtree(T, ignore_errors=True)
print("통과 %d" % ok_n)
