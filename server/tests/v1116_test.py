#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11.6 시험: 플롭 밖에서 도는 AI 세션(Claude Code, Codex)의 허락 요청을 플롭 카드로 받는다.  python3 tests/v1116_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
import _tools
from _tools import check, wait_for
os.environ.setdefault("PLOP_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
HOOK = PLOP + "/tools/ai_hook.py"
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop1116-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_SERVER_PORT=str(PORT), PLOP_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", PLOP_OUTSIDE_STALE="4")
env.pop("PLOP_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(WORK + "/모임")
os.makedirs(tmp + "/data")
os.makedirs(tmp + "/proj/plop-ios")
os.makedirs(tmp + "/home")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
HENV = dict(os.environ, PLOP_URL=BASE, HOME=tmp + "/home", PYTHONDONTWRITEBYTECODE="1", CLAUDE_CODE_ENTRYPOINT="cli")   # 터미널 세션처럼 (데스크톱 앱 세션은 4-2)
HENV.pop("PLOP_INSIDE", None)


call = _tools.caller(BASE)


def asks():
    return call("/state")[1]["asks"]


def start_hook(tool, inp, app="claude", cwd=None, extra=None, event="PermissionRequest", environ=None):
    """그 AI 가 허락을 물을 때 훅을 부르는 것과 같은 모양."""
    msg = {"session_id": "s-123", "transcript_path": "/x", "cwd": cwd or tmp + "/proj/plop-ios", "permission_mode": "default",
           "hook_event_name": event, "tool_name": tool, "tool_input": inp}
    msg.update(extra or {})
    p = subprocess.Popen([sys.executable, HOOK, "--app", app], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=environ or HENV)
    p.stdin.write(json.dumps(msg).encode())
    p.stdin.close()
    return p


def done(p, sec=20):
    p.wait(timeout=sec)
    out = p.stdout.read().decode().strip()
    return p.returncode, (json.loads(out) if out else None)


def run_hook(*a, **k):
    return done(start_hook(*a, **k))


def tool(*args):
    r = subprocess.run([sys.executable, HOOK] + list(args), capture_output=True, text=True, env=HENV)
    return r.returncode, r.stdout.strip()


srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 사람이 정할 물음은 카드를 올리지 않고 그 AI 의 창에 맡긴다 (12-23)")
    check("버전 1.11.6 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:3]) >= (1, 11, 6))
    call("/permissions", {"preset": "normal"})
    n0 = len(asks())
    t0 = time.time()
    for ai, name, inp in (("claude", "Bash", {"command": "npm test"}), ("claude", "Bash", {"command": "rm -rf build"}),
                          ("claude", "mcp__chrome-devtools__click", {"uid": "3"}),
                          ("codex", "Write", {"file_path": tmp + "/proj/plop-ios/App.swift", "content": "x"})):
        for e in (HENV, dict(HENV, CLAUDE_CODE_ENTRYPOINT="claude-desktop")):
            check("%s %s: 아무것도 정하지 않고 바로 끝난다" % (ai, name), run_hook(name, inp, app=ai, environ=e) == (0, None))
    check("카드가 하나도 없고 기다리지 않는다", len(asks()) == n0 and time.time() - t0 < 10)
    made = call("/internal/asks", {"tool_name": "Bash", "tool_input": {"command": "npm test"}, "outside": {"app": "claude", "cwd": tmp}})[1]
    check("옛 훅이 카드를 달라고 해도 올리지 않는다", made == {"status": "pass"} and len(asks()) == n0)

    print("2. 허락 설정대로 대신 답하는 것은 그대로")
    call("/permissions", {"preset": "free"})
    check("모두 맡기기면 바로 허용이 간다", run_hook("Bash", {"command": "npm test"})[1] == {"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    call("/permissions", {"preset": "normal"})

    print("3. 플롭에서 정할 수 없는 것은 그 AI 의 화면에 맡긴다")
    n0 = len(asks())
    check("Claude 를 끄는 명령", run_hook("Bash", {"command": "pkill -f claude"}) == (0, None) and len(asks()) == n0)
    check("Mac 을 끄는 명령", run_hook("Bash", {"command": "sudo shutdown -h now"}) == (0, None) and len(asks()) == n0)
    check("플롭의 주소를 건드리는 명령 (제 카드를 스스로 누르지 못하게)", run_hook("Bash", {"command": "curl -s -X POST %s/ask/1 -d '{\"allow\":true}'" % BASE}) == (0, None) and len(asks()) == n0)
    check("플롭의 설정 파일을 고치는 것", run_hook("Edit", {"file_path": tmp + "/data/config.json", "old_string": "a", "new_string": "b"}) == (0, None) and len(asks()) == n0)
    check("고르는 물음과 계획 승인", run_hook("AskUserQuestion", {"questions": []}) == (0, None) and run_hook("ExitPlanMode", {"plan": "x"}) == (0, None) and len(asks()) == n0)
    check("허락을 묻는 순간이 아닌 것", run_hook("Bash", {"command": "npm test"}, event="PreToolUse") == (0, None) and len(asks()) == n0)
    inside = dict(HENV, PLOP_INSIDE="1")
    check("플롭이 맡긴 일의 AI 는 비켜난다", run_hook("Bash", {"command": "npm test"}, environ=inside) == (0, None) and len(asks()) == n0)
    acts = call("/acts?sec=60")[1]["acts"]
    check("넘긴 것도 기록에 남는다", any(a["status"] == "passed" for a in acts))
    off = dict(HENV, PLOP_URL="http://127.0.0.1:9")
    t0 = time.time()
    check("플롭이 꺼져 있으면 바로 비켜난다", run_hook("Bash", {"command": "npm test"}, environ=off) == (0, None) and time.time() - t0 < 12)
    p = subprocess.run([sys.executable, HOOK, "--app", "claude"], input=b"not json", capture_output=True, env=HENV)
    check("이상한 입력에도 조용히 끝난다", p.returncode == 0 and p.stdout == b"")

    cfg = json.load(open(tmp + "/data/config.json"))
    cfg["outside_asks"] = False
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    time.sleep(2.6)
    check("설정에서 끄면 카드를 올리지 않는다", run_hook("Bash", {"command": "npm test"}) == (0, None) and not any(a.get("src") for a in asks()))
    cfg["outside_asks"] = True
    json.dump(cfg, open(tmp + "/data/config.json", "w"), ensure_ascii=False)
    time.sleep(2.6)

    print("5. 플롭이 맡긴 일은 예전 그대로")
    call("/permissions", {"preset": "free"})   # perm-1210 오토
    made = call("/internal/asks", {"tool_name": "Bash", "tool_input": {"command": "npm test"}})[1]
    check("맡기기 설정에서는 묻지 않고 지나간다", made.get("status") == "allowed")
    check("끄는 명령은 여전히 카드 없이 거절", call("/internal/asks", {"tool_name": "Bash", "tool_input": {"command": "pkill -f claude"}})[1].get("status") == "denied")

    print("6. 켜고 끄기 (설정 파일)")
    cs = tmp + "/home/.claude/settings.json"
    os.makedirs(os.path.dirname(cs))
    json.dump({"permissions": {"deny": ["Bash(rm:*)"]}, "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo hi"}]}]}}, open(cs, "w"))
    check("처음에는 꺼짐", tool("status", "claude") == (1, "꺼짐"))
    code, out = tool("install", "claude")
    d = json.load(open(cs))
    mine = d["hooks"]["PermissionRequest"]
    check("켜면 훅이 들어간다", code == 0 and len(mine) == 1 and mine[0]["matcher"] == "*" and HOOK in mine[0]["hooks"][0]["command"]
          and "--app claude" in mine[0]["hooks"][0]["command"] and mine[0]["hooks"][0]["timeout"] == 3600)
    check("있던 설정은 그대로다", d["permissions"] == {"deny": ["Bash(rm:*)"]} and d["hooks"]["PreToolUse"][0]["hooks"][0]["command"] == "echo hi")
    check("고치기 전 사본이 남는다", any(f.startswith("settings.json.bak-plop-") for f in os.listdir(os.path.dirname(cs))))
    check("켜짐으로 보인다", tool("status", "claude") == (0, "켜짐"))
    tool("install", "claude")
    check("두 번 켜도 한 줄이다", len(json.load(open(cs))["hooks"]["PermissionRequest"]) == 1)
    code, out = tool("uninstall", "claude")
    d = json.load(open(cs))
    check("끄면 훅만 빠진다", code == 0 and "PermissionRequest" not in d["hooks"] and d["hooks"]["PreToolUse"] and d["permissions"] == {"deny": ["Bash(rm:*)"]})
    check("다시 꺼짐", tool("status", "claude") == (1, "꺼짐"))
    code, out = tool("install", "codex")
    cx = json.load(open(tmp + "/home/.codex/hooks.json"))
    check("Codex 는 제 파일에 들어가고 처음 한 번 믿어야 한다고 알린다", code == 0 and "--app codex" in cx["hooks"]["PermissionRequest"][0]["hooks"][0]["command"] and "/hooks" in out)
    tool("uninstall", "codex")
    check("Codex 도 끄면 빠진다", "hooks" not in json.load(open(tmp + "/home/.codex/hooks.json")))
    open(cs, "w").write("{깨진 파일")
    code, out = tool("install", "claude")
    check("설정 파일이 깨져 있으면 건드리지 않는다", code == 2 and open(cs).read() == "{깨진 파일")
    print("\n모두 통과 (%d개)" % check.n)
finally:
    srv.terminate()
