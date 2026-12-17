# -*- coding: utf-8 -*-
"""Homebrew 꾸러미 글(Casks/plop.rb) 만들기 (대조 62, 12-11).

python3 tools/release/cask.py <dmg> [--repo 주인/plop] [--out <폴더>]
build_release.py --app 이 dmg 를 만든 뒤 저절로 부른다. 받는 곳은 GitHub 릴리스(v<판>/plop-<판>.dmg).
brew install --cask <주인>/plop/plop  → dmg 안의 plop.app 을 /Applications 에, 서버는 설치하기 스크립트로.
brew upgrade 는 새 판 dmg 로 같은 일을 하고(설정·기록은 그대로, 바꾸기 전 백업), brew uninstall 은 지우기 스크립트(PLOP_YES=1).
올리기(탭 저장소에 넣기)는 사람이 허락한 뒤에만: 이 파일은 글만 만든다.
"""
import argparse
import hashlib
import os
import subprocess
import sys

TPL = '''cask "plop" do
  version "{ver}"
  sha256 "{sha}"

  url "https://github.com/{repo}/releases/download/v#{{version}}/plop-#{{version}}.dmg"
  name "plop"
  desc "Hand off work in one line; the AIs on your Mac split it up and you just check"
  homepage "{home}"

  depends_on macos: ">= :ventura"
{app}
  installer script: {{
    executable: "#{{staged_path}}/plop 설치.app/Contents/Resources/install.command",
    sudo:       false,
    print_stderr: false,
  }}

  uninstall script: {{
    executable: "#{{staged_path}}/plop 설치.app/Contents/Resources/uninstall.command",
    sudo:       false,
  }},
            launchctl: "app.plop.server"

  zap trash: [
    "~/Library/Application Support/plop",
    "~/Library/LaunchAgents/app.plop.server.plist",
  ]
end
'''


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def has_mac_app(dmg):
    """dmg 안에 plop.app 이 있는지(hdiutil 이 없거나 못 열면 False)."""
    try:
        out = subprocess.run(["/usr/bin/hdiutil", "imageinfo", dmg], capture_output=True, text=True, timeout=60)
        if out.returncode != 0:
            return False
        mnt = subprocess.run(["/usr/bin/mktemp", "-d"], capture_output=True, text=True).stdout.strip()
        subprocess.run(["/usr/bin/hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", mnt, dmg], capture_output=True, timeout=120, check=True)
        try:
            return os.path.isdir(os.path.join(mnt, "plop.app"))
        finally:
            subprocess.run(["/usr/bin/hdiutil", "detach", mnt], capture_output=True)
    except Exception:
        return False


def text(ver, sha, repo, home="https://plop.sungdong.app", app=False):
    return TPL.format(ver=ver, sha=sha, repo=repo, home=home, app='  app "plop.app"\n' if app else "")


def write(dmg, ver, out, repo=None, app=None):
    repo = repo or os.environ.get("PLOP_CASK_REPO") or "OWNER/plop"
    if app is None:
        app = has_mac_app(dmg)
    d = os.path.join(out, "Casks")
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, "plop.rb")
    with open(p, "w", encoding="utf-8") as f:
        f.write(text(ver, sha256(dmg), repo, app=app))
    return p


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("dmg")
    ap.add_argument("--repo")
    ap.add_argument("--out")
    a = ap.parse_args(argv)
    base = os.path.basename(a.dmg)
    ver = base[len("plop-"):-len(".dmg")] if base.startswith("plop-") and base.endswith(".dmg") else "0"
    print(write(a.dmg, ver, a.out or os.path.dirname(os.path.abspath(a.dmg)), a.repo))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
