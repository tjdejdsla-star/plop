# -*- coding: utf-8 -*-
"""Apple 개발자 도구가 없는 Mac 에서도 plop 이 그대로 돌게 하는 자리 (runtime-1222).

macOS 는 /usr/bin 에 git·python3·swift 라는 이름만 놓아 두고, 도구가 없을 때 그 이름을 부르면 받기 창을 띄운다.
plop 은 제 파이썬을 가지고 다니므로(plop.app) 처음 까는 사람에게 그 창을 보일 까닭이 없다. 코드 일을 맡길 때만 필요하다.
"""
from __future__ import annotations

import os
import shlex
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
STANDIN = os.path.join(HERE, "tools", "standin")   # 도구가 없을 때 대신 불리는 git·python3 …
RUNTIME = "/plop.app/Contents/MacOS/plop"            # plop 이 가지고 다니는 파이썬 (tools/runtime)
_S = {"at": None, "ok": True}


def have():
    """개발자 도구가 깔려 있나. 깔고 지우는 일은 드물어 10분에 한 번만 다시 본다."""
    if sys.platform != "darwin":
        return True
    now = time.monotonic()
    if _S["at"] is None or now - _S["at"] > 600:
        _S["at"] = now
        try:
            _S["ok"] = subprocess.call(["/usr/bin/xcode-select", "-p"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                       timeout=10) == 0
        except (OSError, subprocess.SubprocessError):
            _S["ok"] = True
    return _S["ok"]


def path(dirs):
    """길(PATH)로 쓸 폴더 목록. 도구가 없으면 /usr/bin 바로 앞에 대신할 폴더를 끼운다(사용자가 따로 깐 git 이 있으면 그것이 먼저)."""
    dirs = [d for d in dirs if d != STANDIN]
    if not have():
        dirs.insert(dirs.index("/usr/bin") if "/usr/bin" in dirs else len(dirs), STANDIN)
    return dirs


def mount(env=None):
    """서버가 켜질 때 한 번: 서버와 서버가 띄우는 프로그램이 모두 같은 길을 보게 한다."""
    env = os.environ if env is None else env
    env["PATH"] = ":".join(path((env.get("PATH") or "/usr/bin:/bin:/usr/sbin:/sbin").split(":")))


def name(program):
    """명령에 적힌 프로그램의 이름. plop 이 가지고 다니는 파이썬도 하는 일은 python3 이라, 권한을 가리는 곳이 같은 이름으로 보게 한다."""
    return "python3" if program.endswith(RUNTIME) else os.path.basename(program)


def command(script, *args):
    """AI 에게 알려 줄 plop 도구 명령 한 줄. 설치 자리에 빈칸(Application Support)이 있어 따옴표를 꼭 붙인다."""
    py = "python3" if have() else os.path.join(STANDIN, "python3")
    return " ".join(shlex.quote(str(a)) for a in (py, script) + args)


def swift(name, source):
    """작은 스위프트 도구를 부르는 말. 나눠 주는 판의 bin/ 에 미리 만든 것이 있으면 그것, 없으면 개발자 도구로 그때 돌린다. 둘 다 안 되면 None."""
    ready = os.path.join(HERE, "bin", name)
    if os.access(ready, os.X_OK):
        return [ready]
    return ["/usr/bin/swift", source] if os.path.isfile(source) and os.path.exists("/usr/bin/swift") and have() else None
