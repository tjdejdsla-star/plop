# -*- coding: utf-8 -*-
"""이미 깔린 Mac 앱(plop.app)을 설치 파일에 함께 든 새 판으로 바꾸기·되돌리기 (firstuse-1222).

서버만 새 판이 되면 앱과 약속이 어긋난다. install.command 가 서버를 켠 뒤 맨 끝에 부르므로, 앞 판의 업데이트로도 앱까지 바뀐다.

python3 mac_app.py --src <설치 파일 속 plop.app> --keep <data/updates> --team <서명 팀>
python3 mac_app.py --restore --keep <data/updates> --since <앞 판 묶음을 만든 때>     # 앞 판으로 되돌리기(selfupdate.undo)

- 앱이 이미 있을 때만 바꾼다. 없는 사람에게 새로 깔지 않고, 직접 지은 앱(판 번호 1 등)은 덮지 않는다.
- 새 앱은 같은 앱·같은 서명 팀·온전한 서명·더 높은 판일 때만 받는다.
- 앱이 켜져 있으면 정상 종료를 부탁하고 기다린다. 안 꺼지면 억지로 끄지 않고 건너뛴다. 암호도 묻지 않는다.
- 옛 앱은 <keep>/mac-app/plop.app 에 하나 남기고, 바꾸다 실패하면 제자리로 돌린다.
- 서버 설치는 이미 끝난 뒤라, 앱을 못 바꿔도 나가는 값은 늘 0. 결과는 <keep>/mac-app.json 과 화면 한 줄에 남긴다.
시험용 자리: PLOP_APPS=<폴더>[:<폴더>] (없으면 /Applications, ~/Applications)
"""
import argparse
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import time

BUNDLE = "app.sungdong.hub.mac"
RELEASED = 10 ** 11   # 공개한 앱의 판 번호는 지은 때(202612211436)다. 이보다 작으면(예: 1) 소스에서 직접 지은 앱
WAIT = 20   # 앱이 스스로 꺼지기를 기다리는 시간(초)
KO = os.environ.get("PLOP_KO", "1") == "1"


class Skip(Exception):
    """바꾸지 않고 넘어갈 까닭 (한국어, 영어)."""


def say(ko, en):
    print("  " + (ko if KO else en), flush=True)


def places():
    v = os.environ.get("PLOP_APPS")
    return [p for p in v.split(":") if p] if v else ["/Applications", os.path.expanduser("~/Applications")]


def info(app):
    try:
        with open(os.path.join(app, "Contents", "Info.plist"), "rb") as f:
            return plistlib.load(f)
    except Exception:
        return {}


def nums(v):
    return tuple(int(x) for x in re.findall(r"\d+", str(v or ""))) or (0,)


def installed():
    """깔려 있는 plop.app 자리. 이름만 같은 다른 앱은 세지 않는다."""
    for d in places():
        p = os.path.join(d, "plop.app")
        if os.path.isdir(p) and not os.path.islink(p) and info(p).get("CFBundleIdentifier") == BUNDLE:
            return p
    return None


def signed(app, team):
    """서명이 온전하고 같은 팀인가."""
    if not team:
        return False
    if subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", app], capture_output=True).returncode != 0:
        return False
    r = subprocess.run(["/usr/bin/codesign", "-dv", "--verbose=2", app], capture_output=True, text=True)
    m = re.search(r"^TeamIdentifier=(\S+)$", (r.stderr or "") + (r.stdout or ""), re.M)
    return bool(m) and m.group(1) == team


# 이 자리의 앱만 본다: 같은 이름의 앱이 다른 자리에서 돌고 있어도 끄지 않는다. 애플 이벤트를 보내지 않아 '제어 허용' 창이 뜨지 않는다.
JXA = """ObjC.import('AppKit');
function run(argv){
  var want = $(argv[0]).stringByResolvingSymlinksInPath.js, n = 0;
  var a = $.NSRunningApplication.runningApplicationsWithBundleIdentifier('%s');
  for (var i = 0; i < a.count; i++) {
    var r = a.objectAtIndex(i), u = r.bundleURL;
    if (!u.isNil() && u.path.stringByResolvingSymlinksInPath.js === want) { n++; if (argv[1] === 'quit') r.terminate; }
  }
  return String(n);
}""" % BUNDLE


def running(app, quit=False):
    """켜져 있는 수. 알 수 없으면 켜진 것으로 본다."""
    r = subprocess.run(["/usr/bin/osascript", "-l", "JavaScript", "-e", JXA, app, "quit" if quit else "count"], capture_output=True, text=True)
    try:
        return int(r.stdout.strip())
    except ValueError:
        return 1


def close(app):
    """켜져 있으면 정상 종료를 부탁한다. → 켜져 있었는가"""
    if not running(app):
        return False
    running(app, quit=True)
    end = time.time() + WAIT
    while time.time() < end:
        if not running(app):
            return True
        time.sleep(0.5)
    raise Skip("plop 앱이 켜져 있어서 앱은 다음에 바꿔요.", "The plop app is still open, so it will be updated next time.")


def swap(new, target, keep):
    """target 자리에 new 를 넣고 옛 앱은 keep 에 남긴다. 실패하면 옛 앱을 제자리로."""
    folder = os.path.dirname(target)
    old = os.path.join(folder, ".plop-old-%d.app" % os.getpid())
    os.rename(target, old)
    try:
        os.rename(new, target)
    except OSError:
        os.rename(old, target)
        raise
    try:
        os.makedirs(keep, exist_ok=True)
        box = os.path.join(keep, "plop.app")
        if os.path.isdir(box):
            shutil.rmtree(box)   # 옛 판은 하나만 남긴다
        shutil.move(old, box)
    except OSError:   # 새 앱은 이미 자리에 있다. 옛 앱을 못 옮겼으면 숨은 이름으로 두고 되돌리기만 못 한다
        return False
    return True


def put(src, target, keep, check):
    """src 를 옆에 복사해 살펴본 뒤 바꾼다. → 옛 앱을 남겼는가"""
    folder = os.path.dirname(target)
    if not os.access(folder, os.W_OK):
        raise Skip("%s 폴더에 쓸 수 없어서 앱은 그대로 뒀어요. 설치 파일의 plop 을 응용 프로그램으로 끌어다 놓아 주세요." % folder,
                   "Can't write to %s, so the app was left as is. Drag plop from the disk image to Applications." % folder)
    new = os.path.join(folder, ".plop-new-%d.app" % os.getpid())
    try:
        subprocess.run(["/usr/bin/ditto", src, new], check=True, capture_output=True)
        if not check(new):
            raise Skip("복사한 앱의 서명이 맞지 않아 앱은 그대로 뒀어요.", "The copied app didn't pass its signature check, so the app was left as is.")
        was = close(target)
        try:
            return swap(new, target, keep)
        finally:
            if was:
                subprocess.run(["/usr/bin/open", "-g", target], capture_output=True)
    finally:
        if os.path.isdir(new):
            shutil.rmtree(new, ignore_errors=True)


def update(src, keep, team):
    target = installed()
    if not target:
        return None   # 앱을 쓰지 않는 사람
    if not os.path.isdir(src):
        raise Skip("설치 파일 속 plop 앱을 찾지 못했어요. plop 을 응용 프로그램으로 끌어다 놓으면 앱도 새 판이 돼요.",
                   "Couldn't find the plop app in the disk image. Drag plop to Applications to update the app too.")
    a, b = info(target), info(src)
    if b.get("CFBundleIdentifier") != BUNDLE:
        raise Skip("설치 파일 속 앱이 plop 이 아니어서 앱은 그대로 뒀어요.", "The app in the disk image isn't plop, so the app was left as is.")
    if nums(a.get("CFBundleVersion"))[0] < RELEASED:
        raise Skip("직접 지은 plop 앱이라 그대로 뒀어요.", "Your plop app was built from source, so it was left as is.")
    if nums(b.get("CFBundleVersion")) <= nums(a.get("CFBundleVersion")):
        return None   # 이미 같거나 더 새 앱
    low = b.get("LSMinimumSystemVersion")
    here = platform.mac_ver()[0]
    if low and here and nums(here) < nums(low):
        raise Skip("새 plop 앱은 macOS %s 이상이 필요해서 앱은 그대로 뒀어요." % low, "The new plop app needs macOS %s or later, so the app was left as is." % low)
    if not signed(src, team):
        raise Skip("새 앱의 서명을 확인하지 못해 앱은 그대로 뒀어요.", "Couldn't verify the new app's signature, so the app was left as is.")
    kept = put(src, target, os.path.join(keep, "mac-app"), lambda p: signed(p, team))
    say("Mac 앱도 새 판으로 바꿨어요.", "Updated the Mac app too.")
    return {"state": "updated", "path": target, "kept": kept, "from": a.get("CFBundleVersion"), "to": b.get("CFBundleVersion")}


def restore(keep, since):
    """그 앞 판 묶음을 만든 뒤에 앱도 바꿨으면 앱도 되돌린다."""
    rec = load(keep)
    box = os.path.join(keep, "mac-app", "plop.app")
    if rec.get("state") != "updated" or not rec.get("kept") or float(rec.get("at") or 0) < since or not os.path.isdir(box):
        return None
    target = rec["path"]
    if not os.path.isdir(target) or info(target).get("CFBundleVersion") != rec.get("to"):
        return None   # 그 뒤 사람이 앱을 지웠거나 다른 판을 넣었다
    want = info(box).get("CFBundleVersion")
    put(box, target, os.path.join(keep, "mac-app-undone"), lambda p: info(p).get("CFBundleVersion") == want)
    say("Mac 앱도 앞 판으로 되돌렸어요.", "Restored the previous Mac app too.")
    return {"state": "restored", "path": target, "from": rec.get("to"), "to": want}


def load(keep):
    try:
        with open(os.path.join(keep, "mac-app.json"), encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default="")
    ap.add_argument("--keep", required=True)
    ap.add_argument("--team", default="")
    ap.add_argument("--restore", action="store_true")
    ap.add_argument("--since", type=float, default=0)
    a = ap.parse_args(argv)
    try:
        rec = restore(a.keep, a.since) if a.restore else update(a.src, a.keep, a.team)
    except Skip as e:
        say(*e.args)
        rec = {"state": "skipped", "why": e.args[0]}
    except Exception as e:   # macOS 가 앱 바꾸기를 막은 때(앱 관리 권한)도 여기로
        say("Mac 앱은 바꾸지 못했어요. 설치 파일의 plop 을 응용 프로그램으로 끌어다 놓아 주세요.",
            "Couldn't update the Mac app. Drag plop from the disk image to Applications.")
        rec = {"state": "skipped", "why": "%s: %s" % (type(e).__name__, str(e)[:200])}
    if rec:
        old = load(a.keep)
        if rec["state"] == "skipped" and old.get("state") == "updated":   # 되돌릴 기록은 지키고 까닭만 덧붙인다
            rec = dict(old, last_skip=rec["why"])
        else:
            rec["at"] = time.time()
        os.makedirs(a.keep, exist_ok=True)
        p = os.path.join(a.keep, "mac-app.json")
        with open(p + ".tmp", "w", encoding="utf-8") as f:
            json.dump(rec, f, ensure_ascii=False)
        os.replace(p + ".tmp", p)
    return 0


if __name__ == "__main__":
    sys.exit(main())
