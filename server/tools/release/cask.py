# -*- coding: utf-8 -*-
"""Homebrew 꾸러미 글(Casks/plop.rb) 만들기 (대조 62, 12-11).

python3 tools/release/cask.py <dmg> [--repo 주인/plop] [--out <폴더>]
build_release.py --app 이 dmg 를 만든 뒤 저절로 부른다. 받는 곳은 GitHub 릴리스(v<판>/plop-<판>.dmg).
brew install --cask <주인>/plop/plop  → plop.app 을 /Applications 에 놓고, 그 안의 설치하기 스크립트로 서버를 켠다. plop 을 열면 처음 설정부터 이어진다.
brew upgrade 는 새 판 dmg 로 같은 일을 하고(설정·기록은 그대로, 바꾸기 전 백업), brew uninstall 은 깔려 있는 plop 의 지우기 스크립트.
올리기(탭 저장소에 넣기)는 사람이 허락한 뒤에만: 이 파일은 글만 만든다.
"""
import argparse
import hashlib
import os
import sys

TPL = '''cask "plop" do
  version "{ver}"
  sha256 "{sha}"

  url "{url}"
  name "plop"
  desc "Drop an idea and the AI tools on your Mac do the rest"
  homepage "{home}"

  auto_updates true
  depends_on macos: ">= :ventura"

  app "plop.app"
  installer script: {{
    executable: "#{{staged_path}}/plop.app/Contents/Resources/install.command",
    sudo:       false,
    print_stderr: false,
  }}

  uninstall script: {{
    executable:   "#{{Dir.home}}/Library/Application Support/plop/app/tools/install/uninstall.command",
    must_succeed: false,
    sudo:         false,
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


def text(ver, sha, repo, home="https://plop.sungdong.app", tag=None):
    """tag 가 v<판> 과 다르면(미리보기 v1.17.0-preview.6 처럼) 판을 "1.17.0,preview.6" 로 적어 받는 주소를 맞춘다. 파일 이름은 늘 plop-<판>.dmg."""
    base = "https://github.com/%s/releases/download/" % repo
    if tag and tag != "v" + ver and tag.startswith("v" + ver + "-"):
        ver = ver + "," + tag[len("v" + ver + "-"):]
        url = base + "v#{version.csv.first}-#{version.csv.second}/plop-#{version.csv.first}.dmg"
    else:
        url = base + "v#{version}/plop-#{version}.dmg"
    return TPL.format(ver=ver, sha=sha, url=url, home=home)


def write(dmg, ver, out, repo=None, tag=None):
    repo = repo or os.environ.get("PLOP_CASK_REPO") or "tjdejdsla-star/plop"
    tag = tag or os.environ.get("PLOP_RELEASE_TAG")
    d = os.path.join(out, "Casks")
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, "plop.rb")
    with open(p, "w", encoding="utf-8") as f:
        f.write(text(ver, sha256(dmg), repo, tag=tag))
    return p


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("dmg")
    ap.add_argument("--repo")
    ap.add_argument("--out")
    ap.add_argument("--tag", help="릴리스 태그(예: v1.17.0-preview.6). 없으면 v<판>")
    a = ap.parse_args(argv)
    base = os.path.basename(a.dmg)
    ver = base[len("plop-"):-len(".dmg")] if base.startswith("plop-") and base.endswith(".dmg") else "0"
    print(write(a.dmg, ver, a.out or os.path.dirname(os.path.abspath(a.dmg)), a.repo, tag=a.tag))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
