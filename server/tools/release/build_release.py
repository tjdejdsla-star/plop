# -*- coding: utf-8 -*-
"""남에게 줄 plop 꾸러미 만들기 (vault-1210).

python3 tools/release/build_release.py [--out <폴더>] [--zip]
python3 tools/release/build_release.py --app [--notarize]   # 남에게 줄 판: plop.app 하나가 든 plop-<판>.dmg
  - 받는 사람은 plop.app 을 응용 프로그램으로 옮겨 연다. 그 창이 설치부터 처음 설정까지 한다(tools/setup, setup-1222).
  - Mac 앱도 함께 넣으려면 --mac-app <plop.app>(없으면 <out>/mac/plop.app 이 있을 때 그것). Developer ID 로 서명된 앱이어야 공증돼요.
    plop.app 안에 들어가고, 설정이 끝나면 제자리에 놓인다. 끝에 Casks/plop.rb(Homebrew, cask.py)를 만들어요.
  - 서명: Developer ID Application 이 있으면 그것(공증 가능), 없으면 Apple Development(내 Mac 시험용).
  - 공증: xcrun notarytool 의 열쇠고리 이름 plop-notary 로 보내고 받은 표를 dmg 에 붙임(stapler). 끝에 Gatekeeper 검사.

- 지금 plop 폴더에서 개인 자료·기록·백업·시험·이 Mac 전용 파일을 빼고 복사한다(원본은 건드리지 않음).
- 꾸러미 모습: plop-<판>/설치하기.command · 지우기.command · 읽어보기.txt · app/
- 끝에 개인 정보 검사: 메일 주소·키 모양이나 mine/traces.json 에 적은 개인 흔적이 남아 있으면 멈춘다.
"""
import argparse
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys

PLOP = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

SKIP_DIRS = {"data", "data-verify", "__pycache__", "tests", "tunnel", "profiles", "launchd", "bin", ".git", "clients", "mine"}
SKIP_FILES = re.compile(r"(^\.git$|\.bak[^/]*$|\.pyc$|\.log$|^\.DS_Store$|^index-.*-보관\.html$|^단축어-열쇠\.|^검증하기\.command$"
                        r"|^build_release\.py$)")
TEXT = re.compile(r"\.(py|md|html|js|mjs|css|json|txt|sh|command|swift|metal|yml|yaml|plist)$")
MACHO = (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe")   # 실행 파일 첫 글자(한 종류, 여러 종류)
HARD = r"@naver\.com|@gmail\.com|sk-ant-[A-Za-z0-9]|AIza[0-9A-Za-z_-]{20}|-----BEGIN [A-Z ]*PRIVATE KEY"


def traces():
    """(걸리는 모양, 그대로 둬도 되는 말). 만드는 사람의 이름 같은 개인 흔적은 mine/traces.json 에 있다(배포판에는 없음)."""
    try:
        with open(os.environ.get("PLOP_TRACES") or os.path.join(PLOP, "mine", "traces.json"), encoding="utf-8") as f:
            d = json.load(f)
    except OSError:
        d = {}
    return re.compile("|".join([HARD] + list((d.get("deny") or {}).values()))), list(d.get("ok") or [])


def version():
    m = re.search(r'^VERSION = "([^"]+)"', open(os.path.join(PLOP, "server.py"), encoding="utf-8").read(), re.M)
    return m.group(1) if m else "0"


def distribution_version(base, tag):
    """Use the release tag in the updater and disk image, keeping Apple's bundle version numeric."""
    if not tag or tag == "v" + base:
        return base
    if not re.fullmatch(r"v" + re.escape(base) + r"-preview\.\d+", tag):
        raise ValueError("Release tag doesn't match server version: " + tag)
    return tag[1:]


def copy_tree(src, dst):
    n = 0
    for root, dirs, files in os.walk(src):
        rel = os.path.relpath(root, src)
        skip = SKIP_DIRS if rel == "." else {"__pycache__", ".git", "node_modules"} | ({"runtime", "setup"} if rel == "tools" else set())   # 만드는 도구라 받는 사람에게는 필요 없음
        dirs[:] = sorted(d for d in dirs if d not in skip)
        os.makedirs(os.path.join(dst, rel), exist_ok=True)
        for f in sorted(files):
            if SKIP_FILES.search(f):
                continue
            s, d = os.path.join(root, f), os.path.join(dst, rel, f)
            if os.path.islink(s):
                continue
            shutil.copy2(s, d)
            n += 1
    return n


def scan(app):
    hard, (deny, ok) = [], traces()
    for root, _, files in os.walk(app):
        if re.search(r"/(vendor|bundle/plugins)(/|$)", root):   # 남이 만든 부품의 만든 사람 메일은 개인 흔적이 아님
            continue
        for f in files:
            p = os.path.join(root, f)
            if not TEXT.search(f):
                continue
            try:
                t = open(p, encoding="utf-8").read()
            except (UnicodeDecodeError, OSError):
                continue
            for w in ok:
                t = t.replace(w, "")
            third = "/bundle/plugins/" in "/" + os.path.relpath(p, app).replace(os.sep, "/")   # bundle-1210 남이 만든 꾸러미
            for m in deny.finditer(t):
                if third and ("@" in m.group(0) or (m.group(0).startswith("sk-ant-") and not re.match(r"sk-ant-[A-Za-z0-9_-]{40}", t[m.start():m.start() + 60]))):
                    continue   # 만든 이 이메일·키를 알아보는 코드의 앞부분(진짜 키는 40자 넘게 이어짐)
                hard.append("%s: %s" % (os.path.relpath(p, app), m.group(0)[:20]))
    return hard


README = """plop {ver}

설치
  1. '설치하기.command' 를 두 번 눌러 엽니다. 처음이면 Mac 이 확인을 물을 수 있어요(열기를 누르세요).
     Apple '명령어 도구'가 없으면 설치 창이 뜨니, 다 받은 뒤 다시 엽니다.
  2. 열리는 '키 보관소' 화면에서 쓰는 AI 키를 맡깁니다. 키는 Mac 키체인에만 들어가고,
     plop 의 AI 들은 키 값을 보지 못한 채 plop 이 대신 붙여 주는 문으로만 씁니다.
  3. 아이폰 plop 앱으로 이 Mac 을 연결합니다.

먼저 있어야 하는 것
  - macOS 13 이상, Apple 명령어 도구(설치하기가 안내)
  - 쓰고 싶은 AI 도구 하나 이상: Claude Code(claude), Gemini CLI(gemini), Codex(codex) 중 깔린 것을 저절로 찾아요.

자리
  - plop: ~/Library/Application Support/plop (app·data·logs)
  - 결과물: ~/plop/작업실
  - 늘 켜 두기: ~/Library/LaunchAgents/app.plop.server.plist

지우기
  '지우기.command' 를 엽니다. 휴지통으로 옮기고, 설정·기록·맡긴 키를 지울지는 물어봐요.
"""

def run(cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode != 0:
        raise SystemExit("멈춤: %s\n%s" % (" ".join(cmd[:3]), (r.stderr or r.stdout)[-1500:]))
    return r.stdout + r.stderr


def identity():
    out = subprocess.run(["/usr/bin/security", "find-identity", "-v", "-p", "codesigning"], capture_output=True, text=True).stdout
    for want in ("Developer ID Application", "Apple Development"):
        m = re.search(r'"(%s:[^"]+)"' % want, out)
        if m:
            return m.group(1)
    return "-"


def setup_info(ver):
    """받는 사람이 여는 plop.app 의 Info.plist"""
    return {"CFBundleIdentifier": "app.plop.setup", "CFBundleName": "plop", "CFBundleDisplayName": "plop", "CFBundleExecutable": "plop",
            "CFBundlePackageType": "APPL", "CFBundleInfoDictionaryVersion": "6.0", "CFBundleIconFile": "AppIcon",
            "CFBundleShortVersionString": ver, "CFBundleVersion": ver, "CFBundleDevelopmentRegion": "en", "CFBundleLocalizations": ["en", "ko"],
            "CFBundleSupportedPlatforms": ["MacOSX"], "LSMinimumSystemVersion": "13.0", "NSHighResolutionCapable": True,
            "LSApplicationCategoryType": "public.app-category.productivity",
            "NSMicrophoneUsageDescription": "plop turns what you say into text.",
            "NSAppTransportSecurity": {"NSAllowsLocalNetworking": True, "NSExceptionDomains": {"127.0.0.1": {"NSExceptionAllowsInsecureHTTPLoads": True}}}}


# 스위프트로 쓴 작은 도구들. 받는 Mac 에 개발자 도구가 없어도 되게 미리 만들어 app/bin 에 넣는다 (docview.py, devkit.swift)
BIN = {"plop-hwpview": ("tools", "hwpview", "main.swift"), "plop-videoshot": ("videoshot.swift",), "plop-gifshot": ("gifshot.swift",), "plop-listen": ("listen.swift",),
       "plop-clip": ("tools", "capture", "clip.swift"), "plop-look": ("tools", "places", "look.swift")}


def swiftc(out, *sources):
    """Apple 칩과 인텔에서 모두 도는 실행 파일 하나."""
    for arch in ("arm64", "x86_64"):
        run(["/usr/bin/xcrun", "swiftc", "-O", "-suppress-warnings", "-target", arch + "-apple-macos13.0", *sources, "-o", out + "-" + arch])
    run(["/usr/bin/lipo", "-create", out + "-arm64", out + "-x86_64", "-output", out])
    for arch in ("arm64", "x86_64"):
        os.remove(out + "-" + arch)


def make_app(top, ver, sign, mac_app=None):
    """받는 사람이 여는 plop.app: 창은 tools/setup 의 스위프트, 그 안(Resources)에 install.command·uninstall.command·app(plop)·
    plop.app(서버를 돌리는 묶음)·mac/plop.app(plop 의 Mac 앱, 있을 때만)."""
    setup = os.path.join(PLOP, "tools", "setup")
    bundle = os.path.join(top, "plop.app")
    res = os.path.join(bundle, "Contents", "Resources")
    macos = os.path.join(bundle, "Contents", "MacOS")
    os.makedirs(macos)
    shutil.move(os.path.join(top, "app"), os.path.join(res, "app"))
    for f in ("install.command", "uninstall.command"):
        shutil.move(os.path.join(top, {"install.command": "설치하기.command", "uninstall.command": "지우기.command"}[f]), os.path.join(res, f))
    with open(os.path.join(bundle, "Contents", "Info.plist"), "wb") as f:
        plistlib.dump(setup_info(ver), f)
    os.makedirs(os.path.join(res, "ko.lproj"))
    with open(os.path.join(res, "ko.lproj", "InfoPlist.strings"), "w", encoding="utf-8") as f:
        f.write('"NSMicrophoneUsageDescription" = "말한 것을 글로 적어요.";\n')
    shutil.copy2(os.path.join(PLOP, "tools", "runtime", "AppIcon.icns"), res)
    swiftc(os.path.join(macos, "plop"), *sorted(os.path.join(setup, f) for f in os.listdir(setup) if f.endswith(".swift")))
    os.makedirs(os.path.join(res, "app", "bin"), exist_ok=True)
    for name, source in BIN.items():
        swiftc(os.path.join(res, "app", "bin", name), os.path.join(PLOP, *source))   # 서명은 아래 Mach-O 모두 서명에서
    # 서버를 돌리는 묶음(tools/runtime)과, 그 묶음만 부를 수 있는 키 보관소 도우미
    print(run([sys.executable, os.path.join(PLOP, "tools", "runtime", "build.py"), res, "--sign", sign]).strip())
    run(["/bin/bash", os.path.join(PLOP, "tools", "keyhelper", "build.sh"), "--release", os.path.join(res, "app", "bin", "plop-keyhelper"),
         "--runtime", os.path.join(res, "plop.app"), "--sign", sign])
    if mac_app:
        os.makedirs(os.path.join(res, "mac"))
        run(["/usr/bin/ditto", mac_app, os.path.join(res, "mac", "plop.app")])
    ts = ["--timestamp"] if sign.startswith("Developer ID") else []
    for root, _, files in os.walk(os.path.join(res, "app")):   # 받아 둔 부품 속 실행 파일도 같은 서명이어야 공증을 통과한다
        for p in (os.path.join(root, f) for f in files if f != "plop-keyhelper"):   # 위에서 이미 서명함
            with open(p, "rb") as f:
                if f.read(4) not in MACHO:
                    continue
            run(["/usr/bin/codesign", "--force", "--options", "runtime"] + ts + ["--sign", sign, p])
    may = os.path.join(top, ".may.plist")
    with open(may, "wb") as f:
        plistlib.dump({"com.apple.security.device.audio-input": True}, f)
    run(["/usr/bin/codesign", "--force", "--options", "runtime", "--entitlements", may] + ts + ["--sign", sign, bundle])
    os.remove(may)
    run(["/usr/bin/codesign", "--verify", "--strict", "--verbose=2", bundle])
    return bundle


def make_dmg(bundle, ver, sign):
    dmg = os.path.join(os.path.dirname(os.path.dirname(bundle)), "plop-%s.dmg" % ver)
    python = os.path.join(bundle, "Contents", "Resources", "plop.app", "Contents", "MacOS", "plop")   # 만드는 Mac 의 파이썬이 오래됐어도 되게 방금 만든 것으로
    run([python, "-I", os.path.join(PLOP, "tools", "setup", "dmg.py"), bundle, dmg])
    run(["/usr/bin/codesign", "--force"] + (["--timestamp"] if sign.startswith("Developer ID") else []) + ["--sign", sign, dmg])
    return dmg


def notarize(dmg, staple=None):
    """dmg(또는 앱 zip)를 공증에 보내고 기다린 뒤 staple(기본은 보낸 파일 자신)에 표를 붙인다."""
    out = subprocess.run(["/usr/bin/xcrun", "notarytool", "submit", dmg, "--keychain-profile", "plop-notary", "--wait",
                          "--output-format", "json"], capture_output=True, text=True)
    try:
        d = json.loads(out.stdout)
    except ValueError:
        raise SystemExit("멈춤: 공증에 보내지 못했어요\n" + (out.stderr or out.stdout)[-800:])
    if d.get("status") != "Accepted":
        log = subprocess.run(["/usr/bin/xcrun", "notarytool", "log", d.get("id", ""), "--keychain-profile", "plop-notary"],
                             capture_output=True, text=True).stdout
        raise SystemExit("멈춤: 공증 결과 %s\n%s" % (d.get("status"), log[-2000:]))
    run(["/usr/bin/xcrun", "stapler", "staple", staple or dmg])
    return d.get("id")


def gatekeeper(dmg):
    """받은 사람 Mac 처럼(인터넷에서 받은 표시를 붙여) Gatekeeper 가 여는지 본다."""
    out = {}
    r = subprocess.run(["/usr/sbin/spctl", "-a", "-t", "open", "--context", "context:primary-signature", "-vv", dmg], capture_output=True, text=True)
    out["dmg"] = (r.returncode, (r.stderr or r.stdout).strip())
    mnt = tempfile_dir = os.path.join("/tmp", "plop-dmg-%d" % os.getpid())
    run(["/usr/bin/hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", mnt, dmg])
    try:
        app = os.path.join(mnt, "plop.app")
        run(["/usr/bin/codesign", "--verify", "--strict", "--deep", app])   # 디스크에 옮겨 담은 뒤에도 서명이 온전한가. 깨졌으면 받는 사람에게 "손상된 앱"으로 뜬다
        r = subprocess.run(["/usr/sbin/spctl", "-a", "-t", "exec", "-vv", app], capture_output=True, text=True)
        out["app"] = (r.returncode, (r.stderr or r.stdout).strip())
        r = subprocess.run(["/usr/bin/xcrun", "stapler", "validate", app], capture_output=True, text=True)
        out["app 표"] = (r.returncode, "붙어 있음" if r.returncode == 0 else (r.stderr or r.stdout).strip()[-200:])
    finally:
        subprocess.run(["/usr/bin/hdiutil", "detach", mnt], capture_output=True)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(PLOP), "plop-release"))
    ap.add_argument("--zip", action="store_true")
    ap.add_argument("--app", action="store_true")
    ap.add_argument("--notarize", action="store_true")
    ap.add_argument("--mac-app")
    ap.add_argument("--cask-repo")
    a = ap.parse_args()
    ver = version()
    release_ver = distribution_version(ver, os.environ.get("PLOP_RELEASE_TAG"))
    top = os.path.join(os.path.abspath(a.out), "plop-" + ver)
    if os.path.exists(top):
        shutil.move(top, top + ".old-%d" % os.getpid())   # 지우지 않고 옆으로
    app = os.path.join(top, "app")
    run([sys.executable, os.path.join(PLOP, "page.py")])   # 화면 한 장은 저장소에 없다. 담기 전에 조각에서 짓는다
    n = copy_tree(PLOP, app)
    inst = os.path.join(PLOP, "tools", "install")
    shutil.copy2(os.path.join(inst, "install.command"), os.path.join(top, "설치하기.command"))
    shutil.copy2(os.path.join(inst, "uninstall.command"), os.path.join(top, "지우기.command"))
    for f in ("설치하기.command", "지우기.command"):
        os.chmod(os.path.join(top, f), 0o755)
    open(os.path.join(top, "읽어보기.txt"), "w", encoding="utf-8").write(README.format(ver=ver))
    hard = scan(top)
    print("꾸러미: %s (파일 %d개)" % (top, n))
    if hard:
        print("멈춤: 개인 정보로 보이는 것이 남았어요")
        for h in hard[:30]:
            print("  " + h)
        return 2
    repo = a.cask_repo or os.environ.get("PLOP_RELEASE_REPO")
    if repo:   # 937-1211 받은 판의 새 판 받기(selfupdate.py)가 볼 곳. 개인 정보 검사 뒤에 쓴다(저장소 이름은 일부러 남김)
        team = ""
        if a.app:
            import re as _re
            m = _re.search(r"\(([A-Z0-9]{10})\)", identity())
            team = m.group(1) if m else ""
        made = {"repo": repo, "version": release_ver, "team": team}
        try:   # 새 판으로 바꿀 때 보여 줄 달라진 것 몇 줄: {"판": {"ko": [줄], "en": [줄]}}
            with open(os.path.join(PLOP, "tools", "release", "news.json"), encoding="utf-8") as f:
                made["news"] = json.load(f)[ver]
        except (OSError, KeyError):
            pass
        with open(os.path.join(app, "release.json"), "w", encoding="utf-8") as f:
            json.dump(made, f, ensure_ascii=False)
    if a.app:
        sign = identity()
        print("서명: %s" % sign)
        mac_app = a.mac_app or os.path.join(os.path.abspath(a.out), "mac", "plop.app")
        mac_app = mac_app if os.path.isdir(mac_app) else None

        def notarized(app, name):
            """앱을 먼저 공증하고 표를 붙여야 dmg 밖으로 꺼내거나 인터넷이 없어도 경고 없이 열린다."""
            z = os.path.join(top, ".%s-notarize.zip" % name)
            run(["/usr/bin/ditto", "-c", "-k", "--keepParent", app, z])
            print("%s 공증 통과: %s" % (name, notarize(z, staple=app)))
            shutil.move(z, os.path.join(os.path.dirname(top), ".%s-notarize-%d.zip" % (name, os.getpid())))

        if a.notarize and not sign.startswith("Developer ID"):
            raise SystemExit("멈춤: 공증은 Developer ID Application 인증서가 있어야 해요(plop-서명-준비.command).")
        if mac_app:   # plop.app 안에 넣기 전에 표를 붙여 둔다. 설정이 끝나면 이 앱만 꺼내 제자리에 놓는다
            who = subprocess.run(["/usr/bin/codesign", "-dvv", mac_app], capture_output=True, text=True).stderr
            print("Mac 앱 함께: %s (%s)" % (mac_app, "Developer ID" if "Developer ID Application" in who else "개발용 서명"))
            if a.notarize and "Developer ID Application" not in who:
                raise SystemExit("멈춤: Mac 앱이 Developer ID 로 서명되지 않아 공증할 수 없어요(앱 담당이 Developer ID 로 내보낸 plop.app 을 넣어 주세요).")
            if a.notarize:
                notarized(mac_app, "mac")
        bundle = make_app(top, ver, sign, mac_app)
        if a.notarize:
            notarized(bundle, "app")
        dmg = make_dmg(bundle, release_ver, sign)
        print("dmg: %s" % dmg)
        if a.notarize:
            print("dmg 공증 통과: %s" % notarize(dmg))
        try:   # dist60-1211 Homebrew 꾸러미 글
            sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
            import cask
            print("Homebrew: %s" % cask.write(dmg, release_ver, os.path.dirname(dmg), a.cask_repo))
        except Exception as e:
            print("Homebrew 글을 못 만들었어요: %s" % type(e).__name__)
        for k, (rc, msg) in gatekeeper(dmg).items():
            print("Gatekeeper %s: %s %s" % (k, "통과" if rc == 0 else "거절", msg.replace("\n", " / ")[:300]))
        return 0
    if a.zip:
        z = top + ".zip"
        subprocess.run(["/usr/bin/ditto", "-c", "-k", "--keepParent", top, z], check=True)
        print("압축: %s" % z)
    return 0


if __name__ == "__main__":
    sys.exit(main())
