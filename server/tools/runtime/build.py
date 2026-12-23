# -*- coding: utf-8 -*-
"""plop 서버를 돌리는 묶음(plop.app) 만들기 (runtime-1222). Apple 칩 Mac 에서 돌린다.

python3 tools/runtime/build.py <나올 폴더> [--sign <서명 이름>] [--cache <폴더>]

<나올 폴더>/plop.app 이 생긴다. 설치하기가 ~/Library/Application Support/plop/ 에 넣고, launchd 가 그 안의 plop 으로 server.py 를 돌린다.
- 시스템 설정의 권한 목록과 백그라운드 목록에 "Python" 이 아니라 "plop" 이 제 아이콘으로 보인다.
- Apple 명령어 도구(Python)가 없는 Mac 에서도 돈다.

안에 든 것: 실행기(main.c), 파이썬(python-build-standalone), cryptography·cffi. 받을 파일은 아래 PARTS 에 지문(sha256)까지 적어 둔다.
묶음은 통째로 서명되어 한 글자라도 바뀌면 열리지 않는다. 그래서 .pyc 를 미리, 고친 때를 견주지 않는 꼴로 만들어 넣는다.
같은 재료·같은 서명이면 만들어 둔 것을 그대로 쓴다: 새 판을 낼 때마다 묶음이 바뀌면 받는 쪽도 매번 바꿔 넣어야 한다.
"""
import argparse
import hashlib
import os
import plistlib
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
VERSION, SERIES = "3.13.18", "3.13"
PARTS = {
    "python": ("https://github.com/astral-sh/python-build-standalone/releases/download/20261026/"
               "cpython-3.13.18%2B20261026-aarch64-apple-darwin-install_only_stripped.tar.gz",
               "8392b6ea51d94391befb2c31ebe75463f045d0b69dfcf5e1bb3234e1f5fa3405"),
    "cryptography": ("https://files.pythonhosted.org/packages/49/7f/8e4e67c45d820ac683a7c99e0542f2f2a30cc7431f1233bda41669edbd29/"
                     "cryptography-51.0.1-cp311-abi3-macosx_11_0_arm64.whl",
                     "bd30acaa76c9f3a0037cb2a9250558bf207b98b9fc97dc1322654986f8a789c2"),
    "cffi": ("https://files.pythonhosted.org/packages/55/41/4c7042f317b9217502988f0873af87e16ad606dc20f84e546e3e6ce9764c/"
             "cffi-2.1.1-cp313-cp313-macosx_11_0_arm64.whl",
             "19ee6127ee34de7d83ce3d371ebc5ed91addbdcc39f9ab15ce4eb35a4e534971"),
}
# 서버가 쓰지 않는 것: 창 도구, 꾸러미 설치기, 시험, 개발용 설정
DROP = re.compile(r"^(idlelib|tkinter|turtledemo|turtle\.py|test|ensurepip|venv|pydoc_data|config-[^/]+|site-packages|lib-dynload|__phello__)(/|$)")

BUNDLE = "app.plop.server"
# 시스템이 허용을 물을 때 plop 이 덧붙이는 까닭 (한국어, 영어). plop 이 띄운 AI 가 연 파일도 macOS 는 plop 이 연 것으로 본다
WHY = {
    "NSDesktopFolderUsageDescription": ("맡긴 일을 하려고 데스크탑의 파일을 읽고 고쳐요.", "plop reads and edits files on your Desktop for the work you hand off."),
    "NSDocumentsFolderUsageDescription": ("맡긴 일을 하려고 문서 폴더의 파일을 읽고 고쳐요.", "plop reads and edits files in Documents for the work you hand off."),
    "NSDownloadsFolderUsageDescription": ("맡긴 일을 하려고 다운로드 폴더의 파일을 읽고 고쳐요.", "plop reads and edits files in Downloads for the work you hand off."),
    "NSRemovableVolumesUsageDescription": ("맡긴 일을 하려고 외장 디스크의 파일을 읽고 고쳐요.", "plop reads and edits files on external disks for the work you hand off."),
    "NSNetworkVolumesUsageDescription": ("맡긴 일을 하려고 네트워크 폴더의 파일을 읽고 고쳐요.", "plop reads and edits files on network volumes for the work you hand off."),
    "NSFileProviderDomainUsageDescription": ("맡긴 일을 하려고 클라우드 폴더의 파일을 읽고 고쳐요.", "plop reads and edits files in cloud folders for the work you hand off."),
    "NSAppleEventsUsageDescription": ("맡긴 일을 하려고 캘린더나 메일 같은 앱을 대신 다뤄요.", "plop works in apps like Calendar and Mail for the work you hand off."),
    "NSCalendarsUsageDescription": ("맡긴 일을 하려고 캘린더를 읽고 고쳐요.", "plop reads and edits your calendars for the work you hand off."),
    "NSCalendarsFullAccessUsageDescription": ("맡긴 일을 하려고 캘린더를 읽고 고쳐요.", "plop reads and edits your calendars for the work you hand off."),
    "NSRemindersUsageDescription": ("맡긴 일을 하려고 미리 알림을 읽고 고쳐요.", "plop reads and edits your reminders for the work you hand off."),
    "NSRemindersFullAccessUsageDescription": ("맡긴 일을 하려고 미리 알림을 읽고 고쳐요.", "plop reads and edits your reminders for the work you hand off."),
    "NSContactsUsageDescription": ("맡긴 일을 하려고 연락처를 찾아봐요.", "plop looks up contacts for the work you hand off."),
    "NSPhotoLibraryUsageDescription": ("맡긴 일을 하려고 사진을 찾아봐요.", "plop looks up photos for the work you hand off."),
    "NSLocalNetworkUsageDescription": ("같은 Wi-Fi 에 있는 iPhone 과 바로 이어요.", "plop connects directly to your iPhone on the same Wi-Fi."),
}
MAY_ASK = ["com.apple.security.automation.apple-events", "com.apple.security.personal-information.calendars",
           "com.apple.security.personal-information.addressbook", "com.apple.security.personal-information.photos-library"]
MACHO = (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe")

CHECK = """
import ctypes, hashlib, json, lzma, os, sqlite3, ssl, subprocess, sys, zoneinfo
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
a, b = X25519PrivateKey.generate(), X25519PrivateKey.generate()
assert a.exchange(b.public_key()) == b.exchange(a.public_key())
assert ChaCha20Poly1305(b"k" * 32).encrypt(b"n" * 12, b"x", b"")
assert ssl.create_default_context().cert_store_stats()["x509_ca"] > 50, "CA"
sqlite3.connect(":memory:").execute("create virtual table t using fts5(a)")
ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices").AXIsProcessTrusted()
assert subprocess.run([sys.executable, "-c", "print(1)"], capture_output=True, text=True).stdout == "1\\n"
print(sys.version.split()[0], ssl.OPENSSL_VERSION, "SQLite", sqlite3.sqlite_version)
"""


def run(*cmd, **kw):
    r = subprocess.run(cmd, capture_output=True, text=True, **kw)
    if r.returncode:
        raise SystemExit("멈춤: %s\n%s" % (" ".join(cmd[:4]), (r.stderr or r.stdout)[-1500:]))
    return r.stdout + r.stderr


def fetch(name, cache):
    url, want = PARTS[name]
    path = os.path.join(cache, want[:16] + "-" + url.rsplit("/", 1)[1].replace("%2B", "+"))
    if not os.path.isfile(path):
        os.makedirs(cache, exist_ok=True)
        urllib.request.urlretrieve(url, path + ".part")
        os.replace(path + ".part", path)
    with open(path, "rb") as f:
        got = hashlib.sha256(f.read()).hexdigest()
    if got != want:
        os.replace(path, path + ".bad")
        raise SystemExit("멈춤: 받은 파일의 지문이 달라요: " + url)
    return path


def lay_out(contents, include, cache):
    """받은 꾸러미에서 쓸 것만 제자리에. include 에는 실행기를 지을 때만 쓰는 머리 파일."""
    lib = os.path.join(contents, "Resources", "lib", "python" + SERIES)
    with tarfile.open(fetch("python", cache)) as tar:
        for m in tar:
            for top, to in (("python/lib/python%s/" % SERIES, lib), ("python/include/python%s/" % SERIES, include)):
                rel = m.name[len(top):] if m.name.startswith(top) else ""
                if rel and m.isfile() and not (to == lib and DROP.match(rel)):
                    path = os.path.join(to, rel)
                    os.makedirs(os.path.dirname(path), exist_ok=True)
                    with open(path, "wb") as f:
                        shutil.copyfileobj(tar.extractfile(m), f)
            if m.name == "python/lib/libpython%s.dylib" % SERIES:
                os.makedirs(os.path.join(contents, "Frameworks"))
                with open(os.path.join(contents, "Frameworks", os.path.basename(m.name)), "wb") as f:
                    shutil.copyfileobj(tar.extractfile(m), f)
    os.makedirs(os.path.join(lib, "lib-dynload"))   # 비어 있어도 파이썬이 이 폴더로 제 자리를 확인한다
    with open(os.path.join(lib, "lib-dynload", "README"), "w") as f:
        f.write("Extension modules are built into libpython.\n")
    for name in ("cryptography", "cffi"):
        with zipfile.ZipFile(fetch(name, cache)) as z:
            z.extractall(os.path.join(lib, "site-packages"))


def describe(contents):
    res = os.path.join(contents, "Resources")
    info = {"CFBundleIdentifier": BUNDLE, "CFBundleName": "plop", "CFBundleDisplayName": "plop", "CFBundleExecutable": "plop",
            "CFBundlePackageType": "APPL", "CFBundleInfoDictionaryVersion": "6.0", "CFBundleIconFile": "AppIcon",
            "CFBundleShortVersionString": VERSION, "CFBundleVersion": VERSION, "CFBundleDevelopmentRegion": "en",
            "CFBundleSupportedPlatforms": ["MacOSX"], "LSMinimumSystemVersion": "13.0", "LSUIElement": True,
            "NSBonjourServices": ["_plop._tcp"]}
    info.update({k: en for k, (_, en) in WHY.items()})
    with open(os.path.join(contents, "Info.plist"), "wb") as f:
        plistlib.dump(info, f)
    os.makedirs(os.path.join(res, "ko.lproj"))
    with open(os.path.join(res, "ko.lproj", "InfoPlist.strings"), "w", encoding="utf-8") as f:
        f.writelines('"%s" = "%s";\n' % (k, ko) for k, (ko, _) in WHY.items())
    for name in ("AppIcon.icns", "LICENSES.txt"):
        shutil.copy2(os.path.join(HERE, name), res)


def sign(app, identity, tmp):
    may = {k: True for k in MAY_ASK}
    if identity == "-":
        may["com.apple.security.cs.disable-library-validation"] = True   # 임시 서명에는 팀이 없어, 이것 없이는 옆의 libpython 도 못 부른다
    ent = os.path.join(tmp, "may.plist")
    with open(ent, "wb") as f:
        plistlib.dump(may, f)
    how = ["/usr/bin/codesign", "--force", "--options", "runtime", "--sign", identity]
    if identity.startswith("Developer ID"):
        how.append("--timestamp")
    for root, _, files in os.walk(app):
        for p in (os.path.join(root, f) for f in files):
            with open(p, "rb") as f:
                inner = f.read(4) in MACHO and os.path.basename(root) != "MacOS"
            if inner:
                run(*how, p)
    run(*how, "--entitlements", ent, app)


def build(app, identity, cache, tmp):
    contents, include = os.path.join(app, "Contents"), os.path.join(tmp, "include")
    exe = os.path.join(contents, "MacOS", "plop")
    lay_out(contents, include, cache)
    os.makedirs(os.path.dirname(exe))
    run("/usr/bin/xcrun", "clang", "-Os", "-Wall", "-Wextra", "-Werror", "-arch", "arm64", "-mmacosx-version-min=13.0", "-I", include,
        os.path.join(HERE, "main.c"), "-L", os.path.join(contents, "Frameworks"), "-lpython" + SERIES,
        "-Wl,-rpath,@executable_path/../Frameworks", "-Wl,-stack_size,0x1000000", "-o", exe)   # 16MB: python.org 판과 같은 스택
    res = os.path.join(contents, "Resources")
    run(exe, "-I", "-m", "compileall", "-q", "-f", "-j", "0", "--invalidation-mode", "unchecked-hash", "-s", res, os.path.join(res, "lib"))
    describe(contents)
    sign(app, identity, tmp)


def check(app):
    say = run(os.path.join(app, "Contents", "MacOS", "plop"), "-I", "-c", CHECK).strip()
    run("/usr/bin/codesign", "--verify", "--strict", "--deep", app)   # 한 번 돌린 뒤에도 묶음이 그대로인가
    return say


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--sign", default="-")
    ap.add_argument("--cache", default="~/Library/Caches/app.plop.build")
    a = ap.parse_args()
    cache, dst = os.path.expanduser(a.cache), os.path.join(os.path.abspath(a.out), "plop.app")
    h = hashlib.sha256(a.sign.encode())
    for name in ("build.py", "main.c", "AppIcon.icns", "LICENSES.txt"):
        with open(os.path.join(HERE, name), "rb") as f:
            h.update(hashlib.sha256(f.read()).digest())
    ready = os.path.join(cache, "runtime-" + h.hexdigest()[:16], "plop.app")
    if not os.path.isdir(ready):
        with tempfile.TemporaryDirectory() as tmp:
            app = os.path.join(tmp, "plop.app")
            build(app, a.sign, cache, tmp)
            check(app)
            os.makedirs(os.path.dirname(ready), exist_ok=True)
            run("/usr/bin/ditto", app, ready)
    if os.path.exists(dst):
        shutil.rmtree(dst)
    run("/usr/bin/ditto", ready, dst)
    print("만듦: %s\n  %s" % (dst, check(dst)))


if __name__ == "__main__":
    sys.exit(main())
