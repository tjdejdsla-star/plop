# -*- coding: utf-8 -*-
"""받은 사람이 처음 보는 디스크 이미지: 창 하나에 plop 하나. 두 번 누르면 시작한다. build.py 가 부른다.

- 응용 프로그램 폴더로 옮기는 일은 plop 이 스스로 한다(setup/Home.swift 의 Place). 그래서 화살표도 폴더도 두지 않는다.
- 창의 크기와 아이콘 자리는 Finder 가 .DS_Store 에 적어 두는 값이다. Finder 를 움직여 적게 하면 허용 창이 뜨고 때마다 달라져서
  파일을 바로 쓴다. 쓰는 도구(ds_store 와 그것이 부르는 mac_alias, MIT)는 지문을 확인해 받고 꾸러미에는 넣지 않는다.
  배경은 적지 않는다. 그러면 창이 밝은 화면과 어두운 화면을 따라간다.
- "plop 설치.app" 은 plop.app 을 가리키는 숨은 이름이다. 1.17.1 까지의 plop 이 새 판을 받으면 이 이름을 찾는다.
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

PYPI = "https://files.pythonhosted.org/packages/"
TOOLS = {
    "ds_store": (PYPI + "48/9d/ced6d5b2d74d6b30e8afbb384fe7425e521ce963053a72984865aa6a326c/ds_store-1.3.4-py3-none-any.whl",
                 "6d8ae662921846c96b03c244a92aab19a5b4fb3d9cada118fc83cace9250f049"),
    "mac_alias": (PYPI + "ef/5f/27dfff0e5ae012b4ddcf9db0357f64d51213b881dcef7d9acdedbf5ba42b/mac_alias-2.2.4-py3-none-any.whl",
                  "c20f95f75d7f966dd8ea2f84c317d4ff4abee0db9cc8a13b454891c15aa04226"),
}
CACHE = os.path.expanduser("~/Library/Caches/app.plop.build")
NAME = "plop"
SIZE, BAR = (500, 340), 28          # 창 안쪽, 창 제목 줄
ICON, AT = 128, (250, 158)          # 아래에 이름이 붙으므로 가운데보다 조금 위
OLD = "plop 설치.app"


def run(*cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode:
        raise SystemExit("멈춤: %s\n%s" % (" ".join(cmd[:4]), (r.stderr or r.stdout)[-1500:]))


def fetch(name):
    url, want = TOOLS[name]
    path = os.path.join(CACHE, want[:16] + "-" + url.rsplit("/", 1)[1])
    if not os.path.isfile(path):
        os.makedirs(CACHE, exist_ok=True)
        urllib.request.urlretrieve(url, path + ".part")
        os.replace(path + ".part", path)
    with open(path, "rb") as f:
        if hashlib.sha256(f.read()).hexdigest() != want:
            os.remove(path)
            raise SystemExit("멈춤: 받은 파일의 지문이 달라요: " + url)
    return path


def arrange(disk):
    """disk: 쓸 수 있게 붙여 둔 디스크. 창과 아이콘의 자리를 적는다."""
    from ds_store import DSStore
    with DSStore.open(os.path.join(disk, ".DS_Store"), "w+") as d:
        d["."]["vSrn"] = ("long", 1)
        d["."]["bwsp"] = {"WindowBounds": "{{470, 300}, {%d, %d}}" % (SIZE[0], SIZE[1] + BAR), "ShowStatusBar": False, "ShowPathbar": False,
                          "ShowToolbar": False, "ShowTabView": False, "ShowSidebar": False, "ContainerShowSidebar": False,
                          "PreviewPaneVisibility": False, "SidebarWidth": 0}
        d["."]["icvp"] = {"viewOptionsVersion": 1, "backgroundType": 0, "backgroundColorRed": 1.0, "backgroundColorGreen": 1.0, "backgroundColorBlue": 1.0,
                          "arrangeBy": "none", "iconSize": float(ICON), "textSize": 13.0, "labelOnBottom": True, "showIconPreview": True,
                          "showItemInfo": False, "gridOffsetX": 0.0, "gridOffsetY": 0.0, "gridSpacing": 100.0,
                          "scrollPositionX": 0.0, "scrollPositionY": 0.0}
        d["."]["icvl"] = (b"type", b"icnv")
        d[NAME + ".app"]["Iloc"] = AT
        d[OLD]["Iloc"] = (SIZE[0] + 300, AT[1])   # 숨은 파일까지 보이게 해 둔 Mac 에서도 창 밖에


def detach(disk):
    for n in range(12):   # 방금 쓴 디스크는 Spotlight 가 잠깐 쥐고 있다
        if subprocess.run(["/usr/bin/hdiutil", "detach", disk] + (["-force"] if n > 8 else []), capture_output=True).returncode == 0:
            return
        time.sleep(1 + n / 2)
    raise SystemExit("멈춤: 디스크 이미지를 떼지 못했어요")


def make(app, dmg):
    for name in ("mac_alias", "ds_store"):
        sys.path.insert(0, fetch(name))
    need = int(subprocess.run(["/usr/bin/du", "-sm", app], capture_output=True, text=True, check=True).stdout.split()[0])
    with tempfile.TemporaryDirectory() as tmp:
        draft, disk = os.path.join(tmp, "draft.dmg"), os.path.join(tmp, "disk")
        os.mkdir(disk)
        # HFS+ 는 한글 파일 이름을 풀어 적어 앱의 서명이 깨진다
        run("/usr/bin/hdiutil", "create", "-size", "%dm" % (need * 1.2 + 40), "-fs", "APFS", "-volname", NAME, "-type", "UDIF", draft)
        run("/usr/bin/hdiutil", "attach", "-nobrowse", "-noautoopen", "-owners", "off", "-mountpoint", disk, draft)
        try:
            run("/usr/bin/ditto", app, os.path.join(disk, "plop.app"))
            os.symlink("plop.app", os.path.join(disk, OLD))
            run("/usr/bin/chflags", "-h", "hidden", os.path.join(disk, OLD))
            shutil.copy(os.path.join(app, "Contents", "Resources", "AppIcon.icns"), os.path.join(disk, ".VolumeIcon.icns"))
            run("/usr/bin/xcrun", "SetFile", "-a", "C", disk)   # 디스크도 plop 아이콘으로
            arrange(disk)
        finally:
            detach(disk)
        if os.path.exists(dmg):
            os.remove(dmg)
        run("/usr/bin/hdiutil", "convert", draft, "-format", "ULFO", "-o", dmg)

