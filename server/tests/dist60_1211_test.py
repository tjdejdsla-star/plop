"""Homebrew 꾸러미 글·dmg 에 Mac 앱(60·62) 시험. python3 tests/dist60_1211_test.py"""
import os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(HERE, "tools", "release"))
import cask  # noqa: E402
OK, BAD = 0, []
def check(n, c, i=""):
    global OK
    if c: OK += 1
    else: BAD.append(n); print("실패:", n, i)
T = tempfile.mkdtemp()
dmg = os.path.join(T, "plop-9.9.9.dmg")
open(dmg, "wb").write(b"x" * 1000)
p = cask.write(dmg, "9.9.9", T, "me/plop", app=True)
t = open(p, encoding="utf-8").read()
check("판·sha", 'version "9.9.9"' in t and cask.sha256(dmg) in t)
check("받는 곳", 'url "https://github.com/me/plop/releases/download/v#{version}/plop-#{version}.dmg"' in t)
check("앱", 'app "plop.app"' in t)
check("설치·지우기 스크립트", "Resources/install.command" in t and "Resources/uninstall.command" in t and 'launchctl: "app.plop.server"' in t)
t2 = cask.text("1", "a" * 64, "o/plop", app=False)
check("앱 없으면 app 줄 없음", 'app "plop.app"' not in t2)
check("괄호 짝", t.count("{") == t.count("}") and t.strip().endswith("end"))
src = open(os.path.join(HERE, "tools", "release", "build_release.py"), encoding="utf-8").read()
t3 = cask.text("1.17.0", "a" * 64, "o/plop", tag="v1.17.0-preview.6")
check("미리보기 태그면 판을 1.17.0,preview.6 로, 주소는 v1.17.0-preview.6/plop-1.17.0.dmg", 'version "1.17.0,preview.6"' in t3 and "v#{version.csv.first}-#{version.csv.second}/plop-#{version.csv.first}.dmg" in t3)
check("build_release 에 --mac-app", '"--mac-app"' in src and "make_dmg(top, release_ver, sign, mac_app)" in src and "cask.write(dmg, release_ver," in src)
r = subprocess.run([sys.executable, "-m", "py_compile", os.path.join(HERE, "tools", "release", "build_release.py")], capture_output=True)
check("문법", r.returncode == 0, r.stderr)
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
