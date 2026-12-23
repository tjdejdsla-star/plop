#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""firstuse-1222: 새 판을 깔 때 Mac 앱도 함께 바꾸기·되돌리기(tools/install/mac_app.py).
임시 폴더의 가짜 앱만 쓴다. 서명·앱 끄기·복사는 흉내.  python3 tests/macapp_1222_test.py"""
import json, os, plistlib, shutil, sys, tempfile, types
from _tools import check

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "tools", "install"))
sys.dont_write_bytecode = True
import mac_app as M  # noqa: E402


T = os.path.realpath(tempfile.mkdtemp(prefix="macapp1222-"))
APPS, DMG, KEEP = T + "/Applications", T + "/dmg", T + "/data/updates"
os.environ["PLOP_APPS"] = APPS
calls = []
world = {"running": 0, "quits": True, "team": "TEAM1", "lang": ""}


def app(d, ver, ident=M.BUNDLE, low=None):
    p = os.path.join(d, "plop.app")
    shutil.rmtree(p, ignore_errors=True)
    os.makedirs(p + "/Contents")
    pl = {"CFBundleIdentifier": ident, "CFBundleVersion": ver, "CFBundleDevelopmentRegion": "ko"}
    if low:
        pl["LSMinimumSystemVersion"] = low
    with open(p + "/Contents/Info.plist", "wb") as f:
        plistlib.dump(pl, f)
    return p


def fake_run(cmd, **kw):
    calls.append(cmd)
    if cmd[0].endswith("ditto"):
        shutil.copytree(cmd[1], cmd[2])
    if cmd[0].endswith("defaults"):
        return types.SimpleNamespace(returncode=0 if world["lang"] else 1, stdout=world["lang"], stderr="")
    if cmd[0].endswith("osascript"):
        if cmd[-1] == "quit" and world["quits"]:
            n, world["running"] = world["running"], 0
            return types.SimpleNamespace(returncode=0, stdout="%d\n" % n, stderr="")
        return types.SimpleNamespace(returncode=0, stdout="%d\n" % world["running"], stderr="")
    if "-dv" in cmd:
        return types.SimpleNamespace(returncode=0, stdout="", stderr="Identifier=x\nTeamIdentifier=%s\n" % world["team"])
    return types.SimpleNamespace(returncode=0, stdout="", stderr="")


M.subprocess = types.SimpleNamespace(run=fake_run)
M.WAIT = 1
ver = lambda p=APPS: M.info(p + "/plop.app").get("CFBundleVersion")
rec = lambda: M.load(KEEP)
left = lambda: [f for f in os.listdir(APPS) if f.startswith(".plop-")]


def go(*more):
    calls.clear()
    code = M.main(["--src", DMG + "/plop.app", "--keep", KEEP, "--team", "TEAM1"] + list(more))
    check("나가는 값은 늘 0", code == 0, code)


os.makedirs(APPS)
app(DMG, "202612221000")
go()
check("앱을 안 쓰는 사람에게 새로 깔지 않음", os.listdir(APPS) == [] and not rec(), os.listdir(APPS))

app(APPS, "202612211436", ident="com.other.plop")
go()
check("이름만 같은 다른 앱은 그대로", ver() == "202612211436" and not rec(), rec())

app(APPS, "1")
go()
check("직접 지은 앱은 공개 판으로 덮지 않음", ver() == "1" and rec()["state"] == "skipped", (ver(), rec()))
os.remove(KEEP + "/mac-app.json")

app(APPS, "202612221000")
go()
check("같은 판이면 그대로", not rec() and not any(c[0].endswith("ditto") for c in calls), rec())
app(APPS, "202612230900")
go()
check("더 새 앱을 옛 앱으로 덮지 않음", ver() == "202612230900" and not rec(), rec())

app(APPS, "202612211436")
world["team"] = "OTHER"
go()
check("다른 팀이 서명한 앱은 안 받음", ver() == "202612211436" and rec()["state"] == "skipped", rec())
world["team"] = "TEAM1"
M.main(["--src", DMG + "/plop.app", "--keep", KEEP, "--team", ""])
check("확인할 팀을 모르면 안 받음", ver() == "202612211436" and rec()["state"] == "skipped", rec())

world.update(running=1, quits=False)
go()
check("앱이 안 꺼지면 건너뜀", ver() == "202612211436" and "다음에" in rec()["why"], rec())
check("임시 앱을 남기지 않음", left() == [], left())
check("억지로 끄지 않음", not any("kill" in " ".join(map(str, c)) for c in calls), calls)

real_mac_ver = M.platform.mac_ver
M.platform.mac_ver = lambda: ("15.6", ("", "", ""), "arm64")
app(DMG, "202612221000", low="26.0")
world.update(running=0, quits=True)
go()
check("macOS 가 낮으면 건너뜀", ver() == "202612211436" and "26.0" in rec()["why"], rec())
M.platform.mac_ver = real_mac_ver

real_rename, n = os.rename, [0]


def bad_rename(a, b):
    n[0] += 1
    if n[0] == 2:
        raise PermissionError("Operation not permitted")
    return real_rename(a, b)


os.rename = bad_rename
world["running"] = 1
go()
os.rename = real_rename
check("바꾸다 막히면 옛 앱이 제자리로", ver() == "202612211436" and left() == [] and rec()["state"] == "skipped", (ver(), left(), rec()))
check("켜져 있던 앱은 막혔어도 다시 켬", calls[-1][0].endswith("open"), calls[-1])

world["running"] = 1
go()
check("새 앱으로 바뀜", ver() == "202612221000" and rec()["state"] == "updated" and left() == [], (ver(), rec(), left()))
check("옛 앱 하나를 남김", ver(KEEP + "/mac-app") == "202612211436", os.listdir(KEEP))
check("켜져 있던 앱은 다시 켬", calls[-1][0].endswith("open") and calls[-1][-1] == APPS + "/plop.app", calls[-1])

at = rec()["at"]
M.main(["--restore", "--keep", KEEP, "--since", str(int(at) + 60)])
check("앱을 바꾸기 뒤에 만든 앞 판으로 되돌릴 때는 앱을 그대로", ver() == "202612221000", ver())
world["running"] = 0
calls.clear()
M.main(["--restore", "--keep", KEEP, "--since", str(int(at) - 60)])
check("앞 판으로 되돌리면 앱도 함께", ver() == "202612211436" and rec()["state"] == "restored", (ver(), rec()))
check("꺼져 있던 앱은 켜지 않음", not any(c[0].endswith("open") for c in calls), calls)
M.main(["--restore", "--keep", KEEP, "--since", "0"])
check("두 번 되돌려도 그대로", ver() == "202612211436", ver())

go()
check("다시 새 판으로", ver() == "202612221000" and ver(KEEP + "/mac-app") == "202612211436", (ver(), rec()))
app(DMG, "202612240000")
world["team"] = "OTHER"
go()
check("건너뛰어도 되돌릴 기록은 지킴", rec()["state"] == "updated" and "서명" in rec()["last_skip"], rec())

# names-1222: 묶음 이름이 바뀐 새 앱으로도 바뀌고 되돌아온다
world["team"] = "TEAM1"
app(DMG, "202612250000", ident="app.plop.mac")
go()
check("묶음 이름이 바뀐 새 앱으로 바뀜", ver() == "202612250000" and M.info(APPS + "/plop.app")["CFBundleIdentifier"] == "app.plop.mac", (ver(), rec()))
M.main(["--restore", "--keep", KEEP, "--since", "0"])
check("앞 판으로 되돌리면 앞 묶음 이름의 앱이 돌아옴", ver() == "202612221000" and M.info(APPS + "/plop.app")["CFBundleIdentifier"] == M.BUNDLE, (ver(), rec()))
check("켜져 있는지 볼 때 두 이름을 다 봄", all(b in M.JXA for b in M.BUNDLES), M.JXA)

# setup-1222: 받은 plop.app(처음 깔기 창)이 앱 자리에 그대로 있을 때
NEW = T + "/new"
app(DMG, "202612260000", low="26.0")
setup = app(NEW, "1.19.0", ident=M.SETUP)
app(APPS, "1.18.0", ident=M.SETUP)
M.platform.mac_ver = lambda: ("26.1", ("", "", ""), "arm64")
go("--setup", APPS + "/plop.app")
check("지금 설치를 돌리고 있는 앱은 건드리지 않음", ver() == "1.18.0", ver())
go("--setup", setup)
check("Mac 앱이 도는 macOS 면 Mac 앱으로 바뀜", ver() == "202612260000", (ver(), rec()))
app(APPS, "1.18.0", ident=M.SETUP)
world["lang"] = '(\n    "en-US",\n    ko\n)\n'
go("--setup", setup)
check("Mac 앱에 아직 없는 말을 쓰면 새 판의 plop.app 으로", ver() == "1.19.0", (ver(), rec()))
os.makedirs(DMG + "/plop.app/Contents/Resources/en.lproj")
go("--setup", setup)
check("Mac 앱에 그 말이 생기면 Mac 앱으로", ver() == "202612260000", (ver(), rec()))
world["lang"] = ""
app(APPS, "1.18.0", ident=M.SETUP)
M.platform.mac_ver = lambda: ("15.6", ("", "", ""), "arm64")
go("--setup", setup)
check("돌지 않는 macOS 면 새 판의 plop.app 으로", ver() == "1.19.0", (ver(), rec()))
go("--setup", setup)
check("같은 판이면 그대로", not any(c[0].endswith("ditto") for c in calls), calls)
app(APPS, "1.18.0", ident=M.SETUP)
shutil.rmtree(DMG + "/plop.app")
M.platform.mac_ver = lambda: ("26.1", ("", "", ""), "arm64")
go("--setup", setup)
check("Mac 앱이 안 든 판이면 새 판의 plop.app 으로", ver() == "1.19.0", (ver(), rec()))
M.platform.mac_ver = real_mac_ver

# 설치하기·되돌리기에 이어져 있는지
sh = open(os.path.join(HERE, "tools", "install", "install.command"), encoding="utf-8").read()
check("설치하기는 서버가 켜진 뒤에 앱을 바꿈", sh.index("/health") < sh.index("mac_app.py") and "|| true" in sh[sh.index("mac_app.py"):sh.index("mac_app.py") + 200])
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_UPDATE_LOOP="0", PLOP_UPDATE_NET="0")
import selfupdate as su  # noqa: E402
open(KEEP + "/app-1.17.0.tgz", "w").close()
got = []
su.undo(popen=lambda a, **k: got.append(a))
body = open(got[0][1], encoding="utf-8").read()
check("되돌리기는 앱을 먼저, 그다음 서버", 0 < body.index("--restore") < body.index("tar xzf"), body)
print("통과 %d개" % check.n)
