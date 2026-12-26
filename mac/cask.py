# -*- coding: utf-8 -*-
"""Homebrew 꾸러미 글(Casks/plop.rb). build.py 가 dmg 를 만든 뒤 부른다. 받는 곳은 GitHub 릴리스(v<판>/plop-<판>.dmg).

brew install --cask <주인>/plop/plop 은 plop.app 을 /Applications 에 놓고, 그 안의 설치 스크립트로 본체를 켠다.
brew uninstall 은 깔려 있는 plop 의 지우기 스크립트. 올리기(탭 저장소에 넣기)는 사람이 허락한 뒤에만 한다.
"""
import hashlib
import os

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
    executable:   "#{{Dir.home}}/Library/Application Support/plop/app/uninstall.command",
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


def text(version, sha, repo):
    url = "https://github.com/%s/releases/download/v#{version}/plop-#{version}.dmg" % repo
    return TPL.format(ver=version, sha=sha, url=url, home="https://plop.sungdong.app")


def write(dmg, version, repo, out):
    with open(dmg, "rb") as f:
        sha = hashlib.sha256(f.read()).hexdigest()
    folder = os.path.join(out, "Casks")
    os.makedirs(folder, exist_ok=True)
    with open(os.path.join(folder, "plop.rb"), "w", encoding="utf-8") as f:
        f.write(text(version, sha, repo))
