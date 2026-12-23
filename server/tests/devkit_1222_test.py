#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""runtime-1222: Apple 개발자 도구가 없는 Mac 에서도 plop 이 돌고(devkit.py, tools/standin), plop 이 가지고 다니는 파이썬도 python3 과 같은 권한 규칙을 받는다.
python3 tests/devkit_1222_test.py"""
import os, shlex, shutil, subprocess, sys, tempfile, types

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="devkit1222-"))
os.environ["PLOP_DATA"] = T + "/data"
import devkit as D, permissions, sendgate  # noqa: E402

ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


try:
    print("1. 도구가 있는 Mac")
    world, calls = {"rc": 0}, []
    D.sys = types.SimpleNamespace(platform="darwin")
    D.subprocess = types.SimpleNamespace(call=lambda cmd, **k: calls.append(cmd) or world["rc"], DEVNULL=-3, SubprocessError=subprocess.SubprocessError)
    dirs = ["/opt/homebrew/bin", "/usr/bin", "/bin"]
    check("길은 그대로", D.path(dirs) == dirs and D.path(dirs) == dirs, D.path(dirs))
    check("도구가 있는지는 한 번만 묻는다", len(calls) == 1, calls)
    check("AI 에게는 python3 으로, 빈칸이 든 자리는 따옴표로", D.command("/a b/x.py", "open", "/c d", 3) == "python3 '/a b/x.py' open '/c d' 3", D.command("/a b/x.py"))

    print("2. 도구가 없는 Mac")
    world["rc"], D._S["at"] = 2, None
    check("/usr/bin 바로 앞에 대신할 폴더", D.path(dirs) == ["/opt/homebrew/bin", D.STANDIN, "/usr/bin", "/bin"], D.path(dirs))
    check("두 번 끼우지 않는다", D.path(D.path(dirs)).count(D.STANDIN) == 1)
    env = {"PATH": "/usr/bin:/bin"}
    D.mount(env)
    check("서버가 띄우는 것도 같은 길을 본다", env["PATH"] == D.STANDIN + ":/usr/bin:/bin", env)
    check("AI 에게 알려 주는 명령도 plop 의 파이썬", shlex.split(D.command("/x.py")) == [D.STANDIN + "/python3", "/x.py"], D.command("/x.py"))
    check("미리 만든 것이 없는 스위프트 도구는 부르지 않는다", D.swift("plop-none", os.path.join(HERE, "videoshot.swift")) is None)
    HOLD, D.HERE = D.HERE, T
    os.makedirs(T + "/bin")
    shutil.copy2(sys.executable, T + "/bin/plop-videoshot")
    check("미리 만든 것이 있으면 그것", D.swift("plop-videoshot", "/none.swift") == [T + "/bin/plop-videoshot"])
    D.HERE = HOLD

    print("3. 대신 불리는 git·python3")
    app = T + "/plop 자리/app/tools"
    shutil.copytree(D.STANDIN, app + "/standin")
    names = sorted(os.listdir(app + "/standin"))
    names.remove("pass.sh")
    if not os.path.exists("/usr/bin/xcode-select"):   # 진짜 Mac 이면 있는 도구로 넘어가므로 .github/scripts/mac-install.sh 가 본다
        for n in names:
            r = subprocess.run([os.path.join(app, "standin", n), "--version"], capture_output=True, text=True)
            check("%s: 창을 띄우지 않고 까닭을 말한다" % n, r.returncode == 127 and r.stderr.startswith(n + ": 이 Mac 에 Apple 개발자 도구가 없어요"), r)
        exe = T + "/plop 자리/plop.app/Contents/MacOS/plop"
        os.makedirs(os.path.dirname(exe))
        with open(exe, "w") as f:
            f.write("#!/bin/sh\nexec '%s' \"$@\"\n" % sys.executable)
        os.chmod(exe, 0o755)
        r = subprocess.run(["python3", "-c", "import sys; print(sys.argv[1:], sys.stdin.read())", "가 나"], input="다", capture_output=True, text=True,
                           env={"PATH": app + "/standin:/usr/bin:/bin"})
        check("python3 은 plop 의 파이썬으로 돈다", r.stdout == "['가 나'] 다\n", r)
    check("서버가 쓰는 이름은 모두 있다", {"git", "python3", "swift", "swiftc", "xcrun"} <= set(names), names)

    print("4. 권한 규칙")
    mine = "'/Users/a/Library/Application Support/plop/plop.app/Contents/MacOS/plop'"
    for cmd in ("%s -m http.server", "%s -c 'import shutil; shutil.rmtree(\"/Users/a/x\")'", "%s /tmp/a.py", "%s -m json.tool a.json", "sudo %s /tmp/a.py"):
        a, b = (permissions.classify("Bash", {"command": cmd % p}, T) for p in ("python3", mine))
        check("python3 과 같은 갈래: " + cmd % "plop", a[0] == b[0], (a, b))
    os.makedirs(T + "/w")
    with open(T + "/w/mail.py", "w") as f:
        f.write("import subprocess\nsubprocess.run(['osascript', '-e', 'tell application \"Mail\" to send msg'])\n")
    a, b = (sendgate._files("%s mail.py" % p, T + "/w") for p in ("python3", mine))
    check("보내기 문지기도 plop 의 파이썬이 돌릴 파일을 들여다본다", list(a) == list(b) and list(a), (a, b))
finally:
    shutil.rmtree(T, ignore_errors=True)
print("통과 %d" % ok_n)
