# -*- coding: utf-8 -*-
"""남에게 줄 plop 꾸러미 만들기 (vault-1210).

python3 tools/release/build_release.py [--out <폴더>] [--zip]
python3 tools/release/build_release.py --app [--notarize]   # 남에게 줄 판: "plop 설치.app" 이 든 plop-<판>.dmg
  - dist60-1211: Mac 앱도 함께 넣으려면 --mac-app <plop.app>(없으면 <out>/mac/plop.app 이 있을 때 그것). Developer ID 로 서명된 앱이어야 공증돼요.
    dmg 에 plop.app·Applications 바로 가기가 함께 들어가고, 끝에 Casks/plop.rb(Homebrew, cask.py)를 만들어요.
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

HUB = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

SKIP_DIRS = {"data", "data-verify", "__pycache__", "tests", "tunnel", "profiles", "launchd", "bin", ".git", "clients", "mine"}
SKIP_FILES = re.compile(r"(^\.git$|\.bak[^/]*$|\.pyc$|\.log$|^\.DS_Store$|^index-.*-보관\.html$|^단축어-열쇠\.|^검증하기\.command$"
                        r"|^build_release\.py$)")
TEXT = re.compile(r"\.(py|md|html|js|mjs|css|json|txt|sh|command|swift|metal|yml|yaml|plist)$")
MACHO = (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe")   # 실행 파일 첫 글자(한 종류, 여러 종류)
HARD = r"@naver\.com|@gmail\.com|sk-ant-[A-Za-z0-9]|AIza[0-9A-Za-z_-]{20}|-----BEGIN [A-Z ]*PRIVATE KEY"


def traces():
    """(걸리는 모양, 그대로 둬도 되는 말). 만드는 사람의 이름 같은 개인 흔적은 mine/traces.json 에 있다(배포판에는 없음)."""
    try:
        with open(os.environ.get("PLOP_TRACES") or os.path.join(HUB, "mine", "traces.json"), encoding="utf-8") as f:
            d = json.load(f)
    except OSError:
        d = {}
    return re.compile("|".join([HARD] + list((d.get("deny") or {}).values()))), list(d.get("ok") or [])


def version():
    m = re.search(r'^VERSION = "([^"]+)"', open(os.path.join(HUB, "server.py"), encoding="utf-8").read(), re.M)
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
        skip = SKIP_DIRS if rel == "." else {"__pycache__", ".git", "node_modules"}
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

README_APP = """plop {ver}

먼저 있어야 하는 것
  - macOS 13 이상, Apple 칩(M1 이후) Mac
{macline}  - Apple '명령어 도구'. 없으면 설치하다가 받기 창이 떠요. '설치'를 누르고 기다리면 이어서 깔려요.
  - Claude Code, Codex, Antigravity(Gemini) 중 하나. 아직 없으면 plop 첫 화면에서 설치하고 로그인할 수 있어요.

설치
  1. 'plop 설치'를 열고 '설치'를 눌러요.
  2. 브라우저에 plop 이 열리면 쓸 AI 를 연결해요.
  3. (선택) Mac 앱을 쓰려면 plop 을 응용 프로그램 폴더로 끌어다 놓아요.
  4. (선택) 아이폰·아이패드는 App Store 에서 plop 을 받아 Mac 에 뜬 QR 코드를 찍어요.

새 판으로 바꾸기·지우기
  'plop 설치'를 다시 열면 '새 판으로 바꾸기'와 '지우기'가 나와요. 새 판으로 바꿔도 설정·기록·맡긴 키는 그대로예요.
  지울 때 설정·기록·맡긴 키도 지울지는 따로 물어봐요. 지운 파일은 휴지통으로 가요.

자리
  - plop: ~/Library/Application Support/plop
  - 결과물: ~/plop/작업실 (plop 을 지워도 남아요)
"""

README_APP_EN = """plop {ver}

What you need
  - An Apple silicon Mac (M1 or later) with macOS 13 or later
{macline}  - Apple's Command Line Tools. If they're missing, a prompt appears during setup. Click Install and setup continues once they're ready.
  - Claude Code, Codex, or Antigravity (Gemini). If you don't have one yet, install it and sign in from plop's first screen.

Install
  1. Open "Install plop" and click Install.
  2. When plop opens in your browser, connect an AI.
  3. Optional: to use the Mac app, drag plop to the Applications folder.
  4. Optional: on iPhone or iPad, get plop from the App Store and scan the QR code on your Mac.

Update or remove
  Open "Install plop" again and choose Update or Remove. Updating keeps your settings, history, and stored keys.
  When you remove plop, you're asked whether to delete settings, history, and keys too. Removed files go to the Trash.

Locations
  - plop: ~/Library/Application Support/plop
  - Your results: ~/plop/작업실 (kept even if you remove plop)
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


INFO = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.plop.installer</string>
<key>CFBundleName</key><string>plop 설치</string>
<key>CFBundleDisplayName</key><string>plop 설치</string>
<key>LSHasLocalizedDisplayName</key><true/>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleExecutable</key><string>plop-installer</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{ver}</string>
<key>CFBundleVersion</key><string>{ver}</string>
<key>LSMinimumSystemVersion</key><string>13.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"""

# Finder 에 보이는 설치 앱 이름. 파일 이름은 바꾸지 않는다: 이미 깔린 plop 의 업데이트가 dmg 에서 "plop 설치.app" 을 찾는다(firstuse-1222)
INSTALLER_NAMES = {"en": "Install plop", "ko": "plop 설치"}


def make_app(top, ver, sign):
    """plop 설치.app: Resources 에 install.command·uninstall.command·app(plop), 실행 파일은 launcher.swift."""
    inst = os.path.join(HUB, "tools", "install")
    bundle = os.path.join(top, "plop 설치.app")
    res = os.path.join(bundle, "Contents", "Resources")
    macos = os.path.join(bundle, "Contents", "MacOS")
    os.makedirs(macos)
    shutil.move(os.path.join(top, "app"), os.path.join(res, "app"))
    for f in ("install.command", "uninstall.command"):
        shutil.move(os.path.join(top, {"install.command": "설치하기.command", "uninstall.command": "지우기.command"}[f]), os.path.join(res, f))
    open(os.path.join(bundle, "Contents", "Info.plist"), "w", encoding="utf-8").write(INFO.format(ver=ver))
    for lang, name in INSTALLER_NAMES.items():
        os.makedirs(os.path.join(res, lang + ".lproj"))
        with open(os.path.join(res, lang + ".lproj", "InfoPlist.strings"), "w", encoding="utf-8") as f:
            f.write('"CFBundleDisplayName" = "%s";\n"CFBundleName" = "%s";\n' % (name, name))
    tmp = os.path.join(top, ".build")
    os.makedirs(tmp)
    for arch in ("arm64", "x86_64"):
        run(["/usr/bin/xcrun", "swiftc", "-O", "-suppress-warnings", "-target", arch + "-apple-macos13.0",
             os.path.join(inst, "launcher.swift"), "-o", os.path.join(tmp, "l-" + arch)])
    run(["/usr/bin/lipo", "-create", os.path.join(tmp, "l-arm64"), os.path.join(tmp, "l-x86_64"), "-output", os.path.join(macos, "plop-installer")])
    # 한글 미리 보기 도우미(플롭-840): 설치하는 Mac 에 스위프트가 없어도 되게 미리 만든다. 서명은 아래 Mach-O 모두 서명에서.
    for arch in ("arm64", "x86_64"):
        run(["/usr/bin/xcrun", "swiftc", "-O", "-suppress-warnings", "-target", arch + "-apple-macos13.0",
             os.path.join(HUB, "tools", "hwpview", "main.swift"), "-o", os.path.join(tmp, "h-" + arch)])
    os.makedirs(os.path.join(res, "app", "bin"), exist_ok=True)
    run(["/usr/bin/lipo", "-create", os.path.join(tmp, "h-arm64"), os.path.join(tmp, "h-x86_64"), "-output", os.path.join(res, "app", "bin", "plop-hwpview")])
    # 키 보관소 도우미: 설치 자리용으로 미리 만들어 서명(설치하는 Mac 에 스위프트가 없어도 되고, 판을 바꿔도 같은 도우미)
    run(["/bin/bash", os.path.join(HUB, "tools", "keyhelper", "build.sh"), "--release", os.path.join(res, "app", "bin", "plop-keyhelper"), "--sign", sign])
    shutil.move(tmp, os.path.join(os.path.dirname(top), ".build-%d" % os.getpid()))
    ts = ["--timestamp"] if sign.startswith("Developer ID") else []
    for root, _, files in os.walk(os.path.join(res, "app")):   # 받아 둔 부품 속 실행 파일도 같은 서명이어야 공증을 통과한다
        for p in (os.path.join(root, f) for f in files if f != "plop-keyhelper"):   # 위에서 이미 서명함
            with open(p, "rb") as f:
                if f.read(4) not in MACHO:
                    continue
            run(["/usr/bin/codesign", "--force", "--options", "runtime"] + ts + ["--sign", sign, p])
    run(["/usr/bin/codesign", "--force", "--options", "runtime"] + ts + ["--sign", sign, bundle])
    run(["/usr/bin/codesign", "--verify", "--strict", "--verbose=2", bundle])
    return bundle


def mac_app_line(mac_app, lang="ko"):
    """함께 넣는 Mac 앱이 요구하는 macOS 판을 앱의 Info.plist 에서 읽어 읽어보기 한 줄로. 앱이 없으면 빈 줄."""
    if not mac_app:
        return ""
    try:
        with open(os.path.join(mac_app, "Contents", "Info.plist"), "rb") as f:
            low = plistlib.load(f).get("LSMinimumSystemVersion", "")
    except (OSError, ValueError):
        low = ""
    if not low:
        return ""
    low = low[:-2] if low.endswith(".0") else low
    if lang == "en":
        return "  - The included Mac app needs macOS %s or later. On earlier versions, use plop in your browser.\n" % low
    return "  - 함께 든 plop 앱(Mac)은 macOS %s 이상. 그보다 낮으면 아이폰 앱이나 브라우저로 써요.\n" % low


def make_dmg(top, ver, sign, mac_app=None):
    stage = os.path.join(top, ".dmg")
    os.makedirs(stage)
    if mac_app:   # dist60-1211 Mac 앱 함께
        run(["/usr/bin/ditto", mac_app, os.path.join(stage, "plop.app")])
        os.symlink("/Applications", os.path.join(stage, "Applications"))
    shutil.move(os.path.join(top, "plop 설치.app"), os.path.join(stage, "plop 설치.app"))
    for name, body, lang in (("읽어보기.txt", README_APP, "ko"), ("Read Me.txt", README_APP_EN, "en")):
        with open(os.path.join(stage, name), "w", encoding="utf-8") as f:
            f.write(body.format(ver=ver, macline=mac_app_line(mac_app, lang)))
    dmg = os.path.join(os.path.dirname(top), "plop-%s.dmg" % ver)
    if os.path.exists(dmg):
        shutil.move(dmg, dmg + ".old-%d" % os.getpid())
    run(["/usr/bin/hdiutil", "create", "-volname", "plop " + ver, "-srcfolder", stage, "-format", "UDZO", "-ov", dmg])
    shutil.move(os.path.join(stage, "plop 설치.app"), os.path.join(top, "plop 설치.app"))
    ts = ["--timestamp"] if sign.startswith("Developer ID") else []
    run(["/usr/bin/codesign", "--force"] + ts + ["--sign", sign, dmg])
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
        r = subprocess.run(["/usr/sbin/spctl", "-a", "-t", "exec", "-vv", os.path.join(mnt, "plop 설치.app")], capture_output=True, text=True)
        out["app"] = (r.returncode, (r.stderr or r.stdout).strip())
        r = subprocess.run(["/usr/bin/xcrun", "stapler", "validate", os.path.join(mnt, "plop 설치.app")], capture_output=True, text=True)
        out["app 표"] = (r.returncode, "붙어 있음" if r.returncode == 0 else (r.stderr or r.stdout).strip()[-200:])
    finally:
        subprocess.run(["/usr/bin/hdiutil", "detach", mnt], capture_output=True)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(os.path.dirname(HUB), "plop-release"))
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
    n = copy_tree(HUB, app)
    inst = os.path.join(HUB, "tools", "install")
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
        with open(os.path.join(app, "release.json"), "w", encoding="utf-8") as f:
            json.dump({"repo": repo, "version": release_ver, "team": team}, f, ensure_ascii=False)
    if a.app:
        sign = identity()
        print("서명: %s" % sign)
        bundle = make_app(top, ver, sign)
        if a.notarize:
            if not sign.startswith("Developer ID"):
                raise SystemExit("멈춤: 공증은 Developer ID Application 인증서가 있어야 해요(plop-서명-준비.command).")
            # 앱을 먼저 공증·스테이플해야 dmg 밖으로 꺼내거나 인터넷이 없어도 경고 없이 열림
            z = os.path.join(top, ".app-notarize.zip")
            run(["/usr/bin/ditto", "-c", "-k", "--keepParent", bundle, z])
            print("앱 공증 통과: %s" % notarize(z, staple=bundle))
            shutil.move(z, os.path.join(os.path.dirname(top), ".app-notarize-%d.zip" % os.getpid()))
        mac_app = a.mac_app or os.path.join(os.path.abspath(a.out), "mac", "plop.app")
        mac_app = mac_app if os.path.isdir(mac_app) else None
        if mac_app:
            who = subprocess.run(["/usr/bin/codesign", "-dvv", mac_app], capture_output=True, text=True).stderr
            print("Mac 앱 함께: %s (%s)" % (mac_app, "Developer ID" if "Developer ID Application" in who else "개발용 서명"))
            if a.notarize and "Developer ID Application" not in who:
                raise SystemExit("멈춤: Mac 앱이 Developer ID 로 서명되지 않아 공증할 수 없어요(앱 담당이 Developer ID 로 내보낸 plop.app 을 넣어 주세요).")
            if a.notarize:
                z = os.path.join(top, ".mac-notarize.zip")
                run(["/usr/bin/ditto", "-c", "-k", "--keepParent", mac_app, z])
                print("Mac 앱 공증 통과: %s" % notarize(z, staple=mac_app))
                shutil.move(z, os.path.join(os.path.dirname(top), ".mac-notarize-%d.zip" % os.getpid()))
        dmg = make_dmg(top, release_ver, sign, mac_app)
        print("dmg: %s" % dmg)
        if a.notarize:
            print("dmg 공증 통과: %s" % notarize(dmg))
        try:   # dist60-1211 Homebrew 꾸러미 글
            sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
            import cask
            print("Homebrew: %s" % cask.write(dmg, release_ver, os.path.dirname(dmg), a.cask_repo, app=bool(mac_app)))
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
