#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""reach-1211 시험. python3 tests/reach_1211_test.py"""
import json, os, re, shutil, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="reach-"))
DATA, PORT = T + "/data", _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
GHD = T + "/ghdata"
for d in (DATA, T + "/Work", T + "/home", GHD, T + "/sites"):
    os.makedirs(d)
json.dump({}, open(DATA + "/config.json", "w"))
for name, body in (("claude", '#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE)),
                   ("gh", '#!/bin/sh\nexec "%s" "%s/fake_gh.py" "$@"\n' % (sys.executable, HERE))):
    with open(T + "/" + name, "w") as f:
        f.write(body)
    os.chmod(T + "/" + name, 0o755)
G = dict(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", HOME=T + "/home")
env = dict(os.environ, HOME=T + "/home", HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_WORK_DIR=T + "/Work",
           HUB_PORT=str(PORT), HUB_CLAUDE=T + "/claude", HUB_CODEX=T + "/none", HUB_AGY=T + "/none", HUB_GH=T + "/gh",
           FAKE_GH_DIR=GHD, HUB_SITE_ROOT=T + "/sites", HUB_GITPR_WATCH="0", HUB_DIFFX_WATCH="0", HUB_MODELS_REFRESH="0", HUB_BACKUP_DAILY="0", PLOP_CLAUDE_PROJECTS=T + "/cprojects", PLOP_CODEX_SESSIONS=T + "/csessions",
           HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0", HUB_RAM_GATE="0",
           PLOP_LINK_OFF="1", PYTHONDONTWRITEBYTECODE="1", **{k: v for k, v in G.items() if k != "HOME"})
for k in ("HUB_PARALLEL", "PLOP_INSIDE"):
    env.pop(k, None)
os.environ.update(FAKE_GH_DIR=GHD, HUB_DATA=DATA, HUB_SITE_ROOT=T + "/sites")
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:900]), flush=True)
    if not ok:
        bad.append(name)




def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.3)
    return None


def db(sql, args=()):
    c = sqlite3.connect(DATA + "/hub.db")
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args)]
    finally:
        c.close()


def jl(path, rows):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")



G2 = dict(os.environ, **G)
os.makedirs(T + "/home/.ssh")
open(T + "/home/.ssh/config", "w").write("Host mybox\n  HostName 10.0.0.9\n  User me\nHost *.lab other\nHost *\n  ServerAliveInterval 30\n")
open(T + "/home/.ssh/id_ed25519", "w").write("NOT-A-REAL-KEY")
os.makedirs(T + "/home/code")
# 가짜 ssh: 인자를 적고, -N 이면 잠깐 기다리고, 아니면 마지막 인자를 이 Mac 에서 sh 로 돌린다(원격 흉내)
with open(T + "/ssh", "w") as f:
    f.write('#!/bin/sh\necho "$@" >> "%s/ssh.log"\nfor a in "$@"; do [ "$a" = "-N" ] && exec sleep 60; done\n'
            'for a in "$@"; do last="$a"; done\ncd "%s/home" && HOME="%s/home" exec sh -c "$last"\n' % (T, T, T))
os.chmod(T + "/ssh", 0o755)
env.update(HUB_SSH=T + "/ssh", HUB_SSH_SETTLE="0.5", PATH=T + ":" + os.environ.get("PATH", ""))
os.environ.update(HUB_SSH=T + "/ssh", HOME=T + "/home")

# ---- 0) 서버 없이
import reach  # noqa: E402
check("ssh 별칭(와일드카드 뺌)", reach.ssh_hosts() == ["mybox", "other"], reach.ssh_hosts())
w = reach.wrap_cmd(["/Users/x/.local/bin/claude", "-p", "it's"], "mybox", "~/code")
check("ssh -t 로 감싸기", w[:2] == [T + "/ssh", "-t"] and w[-2] == "mybox" and w[-1] == "cd ~/code && claude -p 'it'\"'\"'s'", w)
check("원격 폴더 없으면 cd 없음", reach.wrap_cmd(["claude"], "h")[-1] == "claude")
cl = reach._clean(lambda d, strict=True: {})
check("규칙 ssh 칸", cl({"ssh": "me@host.lab", "ssh_dir": "~/w", "remote": True}) == {"ssh": "me@host.lab", "ssh_dir": "~/w", "remote": True})
for bad_v in ({"ssh": "-oProxyCommand=x"}, {"ssh": "a b"}, {"ssh_dir": "~/a;rm"}, {"ssh_dir": "rel"}, {"remote": "yes"}):
    try:
        cl(bad_v)
        check("규칙 거절 %s" % bad_v, False)
    except ValueError:
        check("규칙 거절 %s" % list(bad_v)[0], True)

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    # ---- 1) 원격 설정
    c, d = call("/remote/P")
    check("원격 처음은 꺼짐", c == 200 and d["on"] is False and d["aliases"] == ["mybox", "other"] and "NOT-A-REAL-KEY" not in json.dumps(d), d)
    check("ssh 없이 켜면 400", call("/remote/P", {"on": True})[0] == 400)
    check("이상한 대상 400", call("/remote/P", {"ssh": "-oProxyCommand=x"})[0] == 400)
    c, d = call("/remote/P", {"ssh": "mybox", "dir": "~/code", "on": True, "hide": True})
    check("원격 켜기", c == 200 and d["on"] and d["alias_known"] and d["dir"] == "~/code" and d["hide"], d)

    # ---- 2) 그 프로젝트의 일은 ssh 로
    c0 = sqlite3.connect(DATA + "/hub.db")
    tid = c0.execute("INSERT INTO threads(project, title, state, created, updated) VALUES('P', '원격 줄', 'open', ?, ?)", (time.time(), time.time())).lastrowid
    c0.commit()
    c0.close()
    c, d = call("/capture", {"text": "보고서 정리", "mode": "task", "thread": tid})
    j = (d.get("parts") or [{}])[0].get("id")
    wait_for(lambda: call("/jobs/%d" % j)[1]["job"]["status"] in ("done", "failed"), 90)
    log = open(T + "/ssh.log").read() if os.path.exists(T + "/ssh.log") else ""
    check("일이 ssh -t 로 돌고 끝남", call("/jobs/%d" % j)[1]["job"]["status"] == "done" and "-t" in log and "mybox cd ~/code && claude" in log,
          (call("/jobs/%d" % j)[1]["job"].get("error"), log[-400:]))
    call("/remote/P", {"on": False})
    n = log.count("mybox")
    c, d = call("/capture", {"text": "다시 정리", "mode": "task", "thread": tid})
    j2 = (d.get("parts") or [{}])[0].get("id")
    wait_for(lambda: call("/jobs/%d" % j2)[1]["job"]["status"] in ("done", "failed"), 90)
    check("끄면 이 Mac 에서", open(T + "/ssh.log").read().count("mybox") == n)

    # ---- 3) 포트 잇기
    check("포트 틀리면 400", call("/remote/P/forward", {"port": 80, "on": True})[0] == 400)
    c, d = call("/remote/P/forward", {"port": 18555, "remote_port": 5173, "on": True})
    check("포트 잇기", c == 200 and d["forwards"] == [{"port": 18555, "remote_port": 5173, "alive": True}] and "-L 18555:localhost:5173 mybox" in open(T + "/ssh.log").read(), d)
    check("같은 포트 두 번 409", call("/remote/P/forward", {"port": 18555, "on": True})[0] == 409)
    c, d = call("/remote/P/forward", {"port": 18555, "on": False})
    check("포트 끊기", c == 200 and d["forwards"] == [], d)
    check("대상 없는 프로젝트 400", call("/remote/Q/forward", {"port": 18556, "on": True})[0] == 400)

    # ---- 4) Mac·로그인
    c, d = call("/macs")
    check("Mac 목록", c == 200 and len(d["macs"]) == 1 and d["macs"][0]["me"] and d["pick"] == d["macs"][0]["id"] and "note" in d, d)
    c, d = call("/logins")
    ids = {x["id"]: x["state"] for x in d.get("items") or []}
    check("로그인 상태", c == 200 and {"gh", "claude", "codex", "gemini"} <= set(ids) and any(k.startswith("google_") for k in ids) and ids["claude"] == "ready", d)

    # ---- 5) 바깥 꾸러미
    cenv = dict(os.environ, PLOP_URL=BASE)
    r = subprocess.run([sys.executable, HUB + "/clients/examples/ask.py", "꾸러미 시험"], capture_output=True, text=True, env=cenv, timeout=200)
    check("파이썬 예 1(맡기고 결과)", r.returncode == 0 and "done" in r.stdout, (r.returncode, r.stdout[-300:], r.stderr[-300:]))
    m = re.search(r"(\d+)번", r.stdout)
    r = subprocess.run([sys.executable, HUB + "/clients/examples/follow.py", m.group(1) if m else "1"], capture_output=True, text=True, env=cenv, timeout=120)
    check("파이썬 예 2(따라 보기)", r.returncode == 0 and r.stdout.strip().endswith("--- done") and len(r.stdout.splitlines()) >= 2, (r.stdout[-300:], r.stderr[-300:]))
    sys.path.insert(0, HUB + "/clients")
    import plop  # noqa: E402
    try:
        plop.Plop(BASE).job(999999)
        check("없는 일은 PlopError 404", False)
    except plop.PlopError as e:
        check("없는 일은 PlopError 404", e.status == 404)
    node = shutil.which("node")
    if node:
        r = subprocess.run([node, HUB + "/clients/examples/ask.mjs", "노드 시험"], capture_output=True, text=True, env=cenv, timeout=200)
        check("Node 예 3(맡기고 결과)", r.returncode == 0 and "done" in r.stdout, (r.returncode, r.stdout[-300:], r.stderr[-300:]))
    else:
        print("  (node 없음: 예 3 건너뜀)")
finally:
    srv.terminate()
    srv.wait(10)
print("\n%s  (실패 %d)" % ("모두 통과" if not bad else "실패: " + ", ".join(bad), len(bad)))
sys.exit(1 if bad else 0)
