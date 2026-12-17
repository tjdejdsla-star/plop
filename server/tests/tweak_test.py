# -*- coding: utf-8 -*-
"""프로그램 끄기·Mac 설정 값 바꾸기(tweak)가 처음 한 번만 묻기로 가고, 위험한 것은 그대로 묻거나 막히는지 (2026-11-28)."""
import os, subprocess, sys
os.environ["HUB_FEEDBACK_MODE"] = "job"   # 설치판(.git 없음)은 기본이 note 라서
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import permissions as P

WD = os.path.expanduser("~/Work")
kid = subprocess.Popen(["sleep", "60"])
try:
    pid = str(kid.pid)
    cases = [
        ("kill " + pid, "tweak", ["Mac:sleep 끄기"]),
        ("kill -9 " + pid, "tweak", ["Mac:sleep 끄기"]),
        ("kill -s TERM " + pid, "tweak", ["Mac:sleep 끄기"]),
        ("killall Safari", "tweak", ["Mac:Safari 끄기"]),
        ("defaults write com.apple.dock autohide -bool true", "tweak", ["Mac:com.apple.dock 설정 바꾸기"]),
        ("defaults write -g AppleShowAllExtensions -bool true", "tweak", ["Mac:NSGlobalDomain 설정 바꾸기"]),
        ("killall Dock; defaults write com.apple.dock tilesize -int 40", "tweak", ["Mac:Dock 끄기", "Mac:com.apple.dock 설정 바꾸기"]),
        ("launchctl kickstart -k gui/501/com.example.foo", "tweak", ["Mac:com.example.foo 켜고 멈추기"]),
        ("pkill -f Safari", "system", None),                       # 넓게 고르는 조건
        ("defaults write com.apple.loginwindow x 1", "system", None),
        ("launchctl load ~/Library/LaunchAgents/x.plist", "system", None),  # 자동 실행 등록
        ("pmset -a displaysleep 5", "system", None),
        ("kill 999999", "system", None),                           # 무엇인지 모름
        ("killall claude", "lifeline", None),
        ("kill 1", "lifeline", None),
        ("launchctl kickstart -k gui/501/app.plop.server", "lifeline", None),
    ]
    bad = 0
    for cmd, want, sigs in cases:
        cat, got = P.classify("Bash", {"command": cmd}, WD)
        ok = cat == want and (sigs is None or got == sigs)
        bad += not ok
        print("ok " if ok else "XX ", cat, got, "|", cmd)
    assert P.BY_ID["tweak"][3] == "remember"
    assert P.mode("lifeline") == "block"
    assert "Safari 끄기" in P.hint("tweak", ["Mac:Safari 끄기"])
    assert not bad, "%d개 틀림" % bad
    print("통과")
finally:
    kid.kill()
