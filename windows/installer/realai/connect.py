#!/usr/bin/env python3
"""AI 가 하나도 없는 새 PC 에서 연결 단추를 눌러 본다. 설치는 공식 방법으로 진짜로 하고, 로그인은 창이 열리는 데까지만 한다.

  connect.py --plop <자리> --home <빈 집 폴더> --work <작업 폴더> --out <기록을 둘 곳> [--ai claude,codex] [--port 8881]

로그인이 끝난 것은 지어낸 로그인을 놓아 흉내 낸다: plop 이 저절로 알아채는지 본다.
"""
import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

from drive import WINDOWS, Checks, Plop, house, short, sign_in, wait

# 로그인 창이 여는 주소의 앞부분
DOORS = {"claude": ("claude.ai", "claude.com"), "codex": ("auth.openai.com",), "gemini": ("accounts.google.com",)}
# plop 이 Gemini 프로그램에 주는 것(core/src/engines/agy.rs, agy_work.rs). 회사가 이름을 바꾸면 여기서 먼저 안다
AGY = ("--print", "--output-format", "--print-timeout", "--model", "--conversation", "acp", "login", "models", "usage")


def tool(p, ai):
    return next(t for t in p.get("/engines")["connect"]["tools"] if t["id"] == ai)


def place(p, ai):
    return next(e["where"] for e in p.get("/engines")["engines"] if e["name"] == ai)


def ask(program, *args, say=""):
    """AI 프로그램을 바로 불러 한 말. 스스로 끝나지 않으면 30초 뒤 끝낸다."""
    try:
        r = subprocess.run([program, *args], input=say.encode(), capture_output=True, timeout=30)
    except subprocess.TimeoutExpired as e:
        r = e
    return b"\n".join(x or b"" for x in (r.stdout, r.stderr)).decode(errors="replace")


def browsers(ai):
    """그 회사의 로그인 주소를 연 프로그램들(이름과 번호)."""
    if not WINDOWS:
        return []
    where = " -or ".join(f"$_.CommandLine -match '{d}/.*(oauth|authorize|auth)'" for d in DOORS[ai])
    ps = f"Get-CimInstance Win32_Process | Where-Object {{ $_.Name -notmatch 'powershell|pwsh|rundll32|cmd' -and ({where}) }} | ForEach-Object {{ \"$($_.Name) $($_.ProcessId)\" }}"
    return subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.splitlines()


def shut(ai):
    """우리가 연 브라우저를 닫는다. 켜져 있으면 다음 로그인은 그 창의 새 탭으로 열려, 열렸는지 볼 수 없다."""
    for b in browsers(ai):
        subprocess.run(["taskkill", "/f", "/t", "/pid", b.split()[-1]], capture_output=True)


def t_empty(p, ai, _):
    """아무 AI 도 없으면 보내기 앞에서 연결하라고 하고 설치 단추를 준다"""
    t = wait(lambda: tool(p, ai), 60, "AI 찾기가 끝나지 않음")
    assert t["state"] in ("none", "install") and t["action"]["do"] == "install", short(t)
    block = p.state().get("compose_block")
    assert block and block["action"]["do"] == "install", short(block)
    return short({"say": block["say"], "button": block["action"]["label"], "tool": t["say"]})


def t_install(p, ai, _):
    """설치 단추가 공식 방법으로 깔고 곧바로 로그인으로 넘어간다"""
    t0 = time.time()
    p.post("/engines/connect", {"id": ai, "do": "install"})
    assert tool(p, ai).get("busy") == "install", short(tool(p, ai))
    say = tool(p, ai)["say"]
    t = wait(lambda: (lambda t: t if t.get("busy") != "install" else None)(tool(p, ai)), 600, lambda: "설치가 안 끝남: " + short(tool(p, ai)))
    where = place(p, ai)
    assert where and t.get("busy") == "login", short(t)
    ways = sum(f"{ai} 설치(" in line for line in p.notes())  # 첫 방법이 막혀 다음 방법으로 깔렸으면 2
    return short({"초": round(time.time() - t0), "say": say, "then": t["say"], "where": where, "해 본 방법": ways})


def t_window(p, ai, _):
    """로그인할 브라우저가 열린다"""
    got = wait(lambda: browsers(ai), 60, lambda: "브라우저가 안 열림: " + short(tool(p, ai)))
    return short(sorted({g.split()[0] for g in got}))


def t_knows(p, ai, _):
    """계정 없이 볼 수 있는 데까지: plop 이 쓰는 명령을 진짜 프로그램이 알고, 일을 맡길 때의 첫인사에 답한다"""
    said = ask(place(p, ai), "--help")
    missing = [w for w in AGY if w not in said]
    assert not missing, short({"모르는 것": missing, "help": said}, 3000)
    hello = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {}}}
    said = ask(place(p, ai), "acp", say=json.dumps(hello) + "\n")
    assert '"protocolVersion"' in said, short(said, 1500)
    return short(said)


def t_notice(p, ai, home):
    """로그인이 끝나면 저절로 알아채고, 열린 브라우저는 그대로 둔다"""
    had = browsers(ai)
    # plop 은 15초마다 본다. 느린 기계에서는 막 깔린 프로그램이 한 번 답하는 데도 몇 초가 걸려 넉넉히 기다린다
    sign_in(ai, home, "http://127.0.0.1:9")
    t0 = time.time()
    t = wait(lambda: (lambda t: t if t["state"] == "ready" and not t.get("busy") else None)(tool(p, ai)), 90, lambda: "알아채지 못함: " + short(tool(p, ai)))
    took = time.time() - t0
    time.sleep(2)
    assert not had or browsers(ai), "로그인이 끝나자 브라우저가 닫혔다"
    roles = {r: [x["engine"] for x in v] for r, v in p.get("/engines").get("roles", {}).items()}
    return short({"초": round(took), "say": t["say"], "roles": roles})


def main():
    q = argparse.ArgumentParser()
    for k in ("plop", "home", "work", "out"):
        q.add_argument("--" + k, required=True)
    q.add_argument("--ai", default="claude,codex", type=lambda s: s.split(","))
    q.add_argument("--port", default=8881, type=int)
    a = q.parse_args()
    home, out = Path(a.home), Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    Path(a.work).mkdir(parents=True, exist_ok=True)
    os.environ.update(house(home))
    p, checks = Plop(a, None, None, out), Checks()
    try:
        for ai in a.ai:
            # Gemini 는 지어낸 로그인을 놓을 자리를 몰라 창이 열리는 데까지만 본다
            steps = [t_empty, t_install, t_window, t_knows if ai == "gemini" else t_notice]
            for step in steps if ai == a.ai[0] else steps[1:]:
                checks.run(ai, step, p, ai, home)
            shut(ai)
    finally:
        p.stop()
    return checks.bad


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
