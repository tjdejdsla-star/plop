# -*- coding: utf-8 -*-
"""받는 사람이 여는 plop-<판>.dmg 를 만든다. Apple 칩 Mac 에서 돌린다(Rust 와 Xcode 26 이상).

python3 mac/build.py parts <폴더>                 # 실행 파일들을 두 칩 모두에서 돌게 짓는다. 오래 걸린다
python3 mac/build.py pack <폴더> --out <나올 폴더> [--mac-app <plop.app>] [--notarize]   # 묶고 서명하고 dmg 로

디스크 이미지에는 plop.app 하나가 보인다. 그 창(setup/)이 깔기부터 처음 설정까지 하고, 그 안(Resources)에 든 것은 이렇다.
  plop.app              본체(windows/core). install.command 가 ~/Library/Application Support/plop 에 넣고 늘 켜 둔다
  install.command, uninstall.command
  app/release.json      판 번호, 달라진 것, 다음 판을 서명할 팀       app/web  처음 여는 창이 보일 화면
  mac/plop.app          plop 의 Mac 앱(있을 때). 설정이 끝나면 제자리에 놓인다

서명은 열쇠고리의 Developer ID Application 으로, 없으면 임시 서명으로 한다(시험용. 다른 Mac 에서는 열리지 않는다).
공증은 xcrun notarytool 의 열쇠고리 이름 plop-notary 로 보낸다.
"""
import argparse
import json
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import cask  # noqa: E402
import dmg as disk  # noqa: E402

LEAST = "13.0"   # 돌 수 있는 가장 낮은 macOS
ARCH = {"arm64": "aarch64-apple-darwin", "x86_64": "x86_64-apple-darwin"}
RUST = {"plop": ("windows", "plop-core"), "plop-cli": ("windows", "plop-core"), "plop-hwp": ("windows/hwp", "plop-hwp")}
NAMED = {"plop": "plop-core"}   # 짓는 이름이 다른 것
SWIFT = {"plop-listen": "windows/listen", "plop-places": "windows/places", "setup": "mac/setup"}

# 시스템이 허용을 물을 때 plop 이 덧붙이는 까닭 (한국어, 영어). plop 이 띄운 AI 가 연 파일도 macOS 는 plop 이 연 것으로 본다
FILES = [("DesktopFolder", "데스크탑의", "on your Desktop"), ("DocumentsFolder", "문서 폴더의", "in Documents"),
         ("DownloadsFolder", "다운로드 폴더의", "in Downloads"), ("RemovableVolumes", "외장 디스크의", "on external disks"),
         ("NetworkVolumes", "네트워크 폴더의", "on network volumes"), ("FileProviderDomain", "클라우드 폴더의", "in cloud folders")]
WHY = {"NS%sUsageDescription" % k: ("맡긴 일을 하려고 %s 파일을 읽고 고쳐요." % ko, "plop reads and edits files %s for the work you hand off." % en)
       for k, ko, en in FILES}
WHY.update({
    "NSAppleEventsUsageDescription": ("맡긴 일을 하려고 캘린더나 메일 같은 앱을 대신 다뤄요.", "plop works in apps like Calendar and Mail for the work you hand off."),
    "NSCalendarsUsageDescription": ("맡긴 일을 하려고 캘린더를 읽고 고쳐요.", "plop reads and edits your calendars for the work you hand off."),
    "NSRemindersUsageDescription": ("맡긴 일을 하려고 미리 알림을 읽고 고쳐요.", "plop reads and edits your reminders for the work you hand off."),
    "NSContactsUsageDescription": ("맡긴 일을 하려고 연락처를 찾아봐요.", "plop looks up contacts for the work you hand off."),
    "NSPhotoLibraryUsageDescription": ("맡긴 일을 하려고 사진을 찾아봐요.", "plop looks up photos for the work you hand off."),
    "NSLocalNetworkUsageDescription": ("같은 Wi-Fi 에 있는 iPhone 과 바로 이어요.", "plop connects directly to your iPhone on the same Wi-Fi."),
})
for one in ("Calendars", "Reminders"):
    WHY["NS%sFullAccessUsageDescription" % one] = WHY["NS%sUsageDescription" % one]
MIC = {"NSMicrophoneUsageDescription": ("말한 것을 글로 적어요.", "plop turns what you say into text.")}
MAY_ASK = ["automation.apple-events", "personal-information.calendars", "personal-information.addressbook", "personal-information.photos-library"]


def run(*cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode:
        raise SystemExit("멈춤: %s\n%s" % (" ".join(cmd[:4]), (r.stderr or r.stdout)[-3000:]))
    return r.stdout + r.stderr


def release():
    with open(os.path.join(HERE, "release.json"), encoding="utf-8") as f:
        d = json.load(f)
    d["version"] = os.environ.get("PLOP_VERSION") or d["version"]
    return d


# ---------------------------------------------------------------- 짓기
def universal(out, made):
    run("/usr/bin/lipo", "-create", *made, "-output", out)
    os.chmod(out, 0o755)


def rust(to, version, only):
    env = dict(os.environ, PLOP_VERSION=version, MACOSX_DEPLOYMENT_TARGET=LEAST)
    target = os.path.abspath(os.environ.get("CARGO_TARGET_DIR") or os.path.join(REPO, "windows", "target"))
    made = {}
    for arch, triple in ARCH.items():
        for home in sorted({RUST[n][0] for n in only}):
            names = [n for n in only if RUST[n][0] == home]
            bins = [x for n in names for x in ("--bin", NAMED.get(n, n))]
            at = os.path.join(target, os.path.basename(home))
            subprocess.run(["cargo", "build", "--release", "--locked", "--target", triple, "--target-dir", at, "-p", RUST[names[0]][1], *bins],
                           cwd=os.path.join(REPO, home), env=env, check=True)
            for n in names:
                made.setdefault(n, []).append(os.path.join(at, triple, "release", NAMED.get(n, n)))
    for name, files in made.items():
        universal(os.path.join(to, name), files)


def swift(to):
    with tempfile.TemporaryDirectory() as tmp:
        for name, folder in SWIFT.items():
            at = os.path.join(REPO, folder)
            sources = sorted(os.path.join(at, f) for f in os.listdir(at) if f.endswith(".swift"))
            made = [os.path.join(tmp, name + "-" + arch) for arch in ARCH]
            for arch, out in zip(ARCH, made):
                run("/usr/bin/xcrun", "swiftc", "-O", "-suppress-warnings", "-target", "%s-apple-macos%s" % (arch, LEAST), *sources, "-o", out)
            universal(os.path.join(to, name), made)


def parts(to, only):
    os.makedirs(to, exist_ok=True)
    rust(to, release()["version"], only or list(RUST))
    if only:
        return
    swift(to)
    said = os.path.join(to, "LICENSES.txt")
    run("node", os.path.join(REPO, ".github", "scripts", "licenses.mjs"), "mac", said, cwd=REPO)
    with open(said, "a", encoding="utf-8") as f, open(os.path.join(REPO, "windows", "hwp", "NOTICE.txt"), encoding="utf-8") as more:
        f.write("\n" + more.read())


# ---------------------------------------------------------------- 묶기
def bundle(app, program, bid, version, why, **more):
    """plop.app 하나의 꼴. 이름과 까닭은 두 말로."""
    res = os.path.join(app, "Contents", "Resources")
    os.makedirs(os.path.join(res, "ko.lproj"))
    os.makedirs(os.path.join(app, "Contents", "MacOS"))
    shutil.copy2(program, os.path.join(app, "Contents", "MacOS", "plop"))
    shutil.copy2(os.path.join(HERE, "AppIcon.icns"), res)
    number = version.split("-")[0]   # Apple 의 판 번호에는 숫자만
    info = {"CFBundleIdentifier": bid, "CFBundleName": "plop", "CFBundleDisplayName": "plop", "CFBundleExecutable": "plop",
            "CFBundlePackageType": "APPL", "CFBundleInfoDictionaryVersion": "6.0", "CFBundleIconFile": "AppIcon",
            "CFBundleShortVersionString": number, "CFBundleVersion": number, "CFBundleDevelopmentRegion": "en", "CFBundleLocalizations": ["en", "ko"],
            "CFBundleSupportedPlatforms": ["MacOSX"], "LSMinimumSystemVersion": LEAST, **more, **{k: en for k, (_, en) in why.items()}}
    with open(os.path.join(app, "Contents", "Info.plist"), "wb") as f:
        plistlib.dump(info, f)
    with open(os.path.join(res, "ko.lproj", "InfoPlist.strings"), "w", encoding="utf-8") as f:
        f.writelines('"%s" = "%s";\n' % (k, ko) for k, (ko, _) in why.items())
    return res


def core(app, made, version):
    res = bundle(app, os.path.join(made, "plop"), "app.plop.server", version, WHY, LSUIElement=True, NSBonjourServices=["_plop._tcp"])
    programs = os.path.join(app, "Contents", "MacOS")
    os.mkdir(os.path.join(programs, "bin"))
    shutil.copy2(os.path.join(made, "plop-cli"), os.path.join(programs, "bin", "plop"))   # 터미널에서 부르는 plop
    for name in ("plop-hwp", "plop-listen", "plop-places"):
        shutil.copy2(os.path.join(made, name), programs)
    shutil.copy2(os.path.join(made, "LICENSES.txt"), res)


def setup(app, made, about, mac_app):
    local = {"NSAllowsLocalNetworking": True, "NSExceptionDomains": {"127.0.0.1": {"NSExceptionAllowsInsecureHTTPLoads": True}}}
    res = bundle(app, os.path.join(made, "setup"), "app.plop.setup", about["version"], MIC, NSHighResolutionCapable=True,
                 LSApplicationCategoryType="public.app-category.productivity", NSAppTransportSecurity=local)
    for name in ("install.command", "uninstall.command"):
        shutil.copy2(os.path.join(HERE, name), res)
    web, shown = os.path.join(REPO, "server", "web"), os.path.join(res, "app", "web")
    for name in ("welcome", "fonts", "sounds"):   # setup/Page.swift 가 건네는 것
        shutil.copytree(os.path.join(web, name), os.path.join(shown, name))
    os.mkdir(os.path.join(shown, "desktop"))
    shutil.copy2(os.path.join(web, "desktop", "live.js"), os.path.join(shown, "desktop"))
    with open(os.path.join(res, "app", "release.json"), "w", encoding="utf-8") as f:
        json.dump(about, f, ensure_ascii=False, indent=1)
    if mac_app:
        os.mkdir(os.path.join(res, "mac"))
        run("/usr/bin/ditto", mac_app, os.path.join(res, "mac", "plop.app"))
    core(os.path.join(res, "plop.app"), made, about["version"])


# ---------------------------------------------------------------- 서명과 공증
def identity():
    m = re.search(r'"(Developer ID Application:[^"]+\(([A-Z0-9]{10})\))"', run("/usr/bin/security", "find-identity", "-v", "-p", "codesigning"))
    return m.groups() if m else ("-", "")


def sign(what, who, may=(), name=None):
    how = ["/usr/bin/codesign", "--force", "--options", "runtime", "--sign", who]
    how += ["--timestamp"] if who != "-" else []
    how += ["--identifier", name] if name else []
    with tempfile.NamedTemporaryFile(suffix=".plist") as f:
        if may:
            plistlib.dump({"com.apple.security." + m: True for m in may}, f)
            f.flush()
            how += ["--entitlements", f.name]
        run(*how, what)


def sign_all(app, who):
    """안쪽부터. Mac 앱은 제 서명을 그대로 둔다."""
    inner = os.path.join(app, "Contents", "Resources", "plop.app")
    programs = os.path.join(inner, "Contents", "MacOS")
    for path, name in (("plop-hwp", "hwp"), ("plop-listen", "listen"), ("plop-places", "places"), ("bin/plop", "command")):
        sign(os.path.join(programs, path), who, name="app.plop." + name)
    sign(inner, who, MAY_ASK)
    sign(app, who, ["device.audio-input"])
    run("/usr/bin/codesign", "--verify", "--strict", "--deep", app)


def notarize(sent, staple):
    out = subprocess.run(["/usr/bin/xcrun", "notarytool", "submit", sent, "--keychain-profile", "plop-notary", "--wait", "--output-format", "json"],
                         capture_output=True, text=True)
    try:
        got = json.loads(out.stdout)
    except ValueError:
        raise SystemExit("멈춤: 공증에 보내지 못했어요\n" + (out.stderr or out.stdout)[-800:])
    if got.get("status") != "Accepted":
        log = subprocess.run(["/usr/bin/xcrun", "notarytool", "log", got.get("id", ""), "--keychain-profile", "plop-notary"], capture_output=True, text=True)
        raise SystemExit("멈춤: 공증 결과 %s\n%s" % (got.get("status"), log.stdout[-2000:]))
    run("/usr/bin/xcrun", "stapler", "staple", staple)
    print("공증 통과: %s %s" % (os.path.basename(staple), got.get("id")))


def notarize_app(app):
    """앱에도 표를 붙여야 디스크 밖으로 꺼내거나 인터넷이 없어도 경고 없이 열린다."""
    with tempfile.TemporaryDirectory() as tmp:
        z = os.path.join(tmp, "app.zip")
        run("/usr/bin/ditto", "-c", "-k", "--keepParent", app, z)
        notarize(z, app)


def gatekeeper(made):
    """받은 사람의 Mac 이 여는지."""
    def ask(*cmd):
        r = subprocess.run(cmd, capture_output=True, text=True)
        print("%s: %s" % ("통과" if r.returncode == 0 else "거절", (r.stderr or r.stdout).strip().replace("\n", " / ")[:300]))
        return r.returncode == 0
    fine = ask("/usr/sbin/spctl", "-a", "-t", "open", "--context", "context:primary-signature", "-vv", made)
    with tempfile.TemporaryDirectory() as at:
        run("/usr/bin/hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", at, made)
        try:
            app = os.path.join(at, "plop.app")
            run("/usr/bin/codesign", "--verify", "--strict", "--deep", app)   # 옮겨 담은 뒤에도 온전한가. 깨졌으면 "손상된 앱"으로 뜬다
            fine = ask("/usr/sbin/spctl", "-a", "-t", "exec", "-vv", app) and ask("/usr/bin/xcrun", "stapler", "validate", app) and fine
        finally:
            disk.detach(at)
    return fine


def pack(made, out, mac_app, send):
    who, team = identity()
    if send and not team:
        raise SystemExit("멈춤: 공증은 Developer ID Application 인증서가 있어야 해요.")
    about = dict(release(), team=team)
    for name in (*RUST, *SWIFT):
        os.chmod(os.path.join(made, name), 0o755)   # GitHub 에서 받아 온 파일은 켤 수 있다는 표시가 빠져 있다
    built = run(os.path.join(made, "plop"), "version").strip()
    if built != about["version"]:
        raise SystemExit("멈춤: 본체는 %s 로 지었어요. 이번 판은 %s 예요." % (built, about["version"]))
    top = os.path.join(out, "plop-" + about["version"])
    if os.path.exists(top):
        shutil.rmtree(top)
    app = os.path.join(top, "plop.app")
    if mac_app and send:
        if "Developer ID Application" not in run("/usr/bin/codesign", "-dvv", mac_app):
            raise SystemExit("멈춤: Mac 앱이 Developer ID 로 서명되지 않았어요.")
        notarize_app(mac_app)
    setup(app, made, about, mac_app)
    sign_all(app, who)
    if send:
        notarize_app(app)
    name = top + ".dmg"
    disk.make(app, name)
    run("/usr/bin/codesign", "--force", *(["--timestamp"] if team else []), "--sign", who, name)
    if send:
        notarize(name, name)
    cask.write(name, about["version"], about["repo"], out)
    print("%s (서명: %s, %.1f MB)" % (name, who, os.path.getsize(name) / 1e6))
    if send and not gatekeeper(name):
        raise SystemExit("멈춤: 받은 사람의 Mac 이 열지 않아요.")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="do", required=True)
    p = sub.add_parser("parts")
    p.add_argument("made")
    p.add_argument("--only", nargs="*", choices=list(RUST), help="이것만 다시 짓는다")
    p = sub.add_parser("pack")
    p.add_argument("made")
    p.add_argument("--out", required=True)
    p.add_argument("--mac-app")
    p.add_argument("--notarize", action="store_true")
    a = ap.parse_args()
    if a.do == "parts":
        parts(os.path.abspath(a.made), a.only)
    else:
        pack(os.path.abspath(a.made), os.path.abspath(a.out), a.mac_app and os.path.abspath(a.mac_app), a.notarize)


if __name__ == "__main__":
    main()
