#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.11.6 시험: 플롭 밖에서 도는 AI 세션(Claude Code, Codex)의 허락 요청을 플롭 카드로 받는다.  python3 tests/v1116_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")   # 시험은 이 컴퓨터의 램 사정과 상관없이 돈다 (램 문지기 시험은 ram_test.py)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
HOOK = HUB + "/tools/ai_hook.py"
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub1116-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           FAKE_SLOW="1", PYTHONDONTWRITEBYTECODE="1", HUB_OUTSIDE_STALE="4")
env.pop("HUB_PARALLEL", None)
env.pop("PLOP_INSIDE", None)
os.makedirs(WORK + "/모임")
os.makedirs(tmp + "/data")
os.makedirs(tmp + "/proj/hub-ios")
os.makedirs(tmp + "/home")
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0
HENV = dict(os.environ, HUB_URL=BASE, HOME=tmp + "/home", PYTHONDONTWRITEBYTECODE="1", CLAUDE_CODE_ENTRYPOINT="cli")   # 터미널 세션처럼 (데스크톱 앱 세션은 4-2)
HENV.pop("PLOP_INSIDE", None)


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def asks():
    return call("/state")[1]["asks"]


def start_hook(tool, inp, app="claude", cwd=None, extra=None, event="PermissionRequest", environ=None):
    """그 AI 가 허락을 물을 때 훅을 부르는 것과 같은 모양."""
    msg = {"session_id": "s-123", "transcript_path": "/x", "cwd": cwd or tmp + "/proj/hub-ios", "permission_mode": "default",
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


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 밖 세션의 허락 요청이 카드로 온다")
    check("버전 1.11.6 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:3]) >= (1, 11, 6))
    call("/permissions", {"preset": "normal"})   # perm-1210 매뉴얼: 밖 세션의 허락 요청은 카드로 (오토는 조심할 일만 카드)
    p = start_hook("Bash", {"command": "npm test", "description": "고친 것이 맞는지 시험을 돌려 보려고"})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("맡기기 설정이어도 카드가 뜬다 (스스로 허용하지 않는다)", c is not None and p.poll() is None)
    check("어느 AI 의 어느 폴더인지 온다", c["src"] == {"app": "claude", "label": "Claude", "where": "hub-ios", "cwd": c["src"]["cwd"], "mode": "default"} and c["from"] == "Claude 세션 · hub-ios")
    check("풀이 네 가지가 온다", c.get("say") == "고친 것이 맞는지 시험을 돌려 보려고" and c.get("does") == ["시험 돌리기 (npm)"] and c.get("if_yes") and "거절했다고 알려요" in c.get("if_no", ""))
    check("왜 묻는지에 밖 세션이라고 적힌다", "plop 밖" in c.get("why", "") and "Claude" in c["why"])  # polish-1210 voice-1203 앱 이름 'plop'(플롭 밖→plop 밖)
    check("'앞으로 묻지 않기'와 기억하기가 없다", "can_always" not in c and "remember" not in c and "job" not in c)
    check("남은 시간이 온다", 28 <= c.get("left_min", 0) <= 30)
    call("/ask/%d" % c["id"], {"allow": True, "remember": True})
    code, out = done(p)
    check("카드에서 허용하면 그 AI 에 허용이 간다", code == 0 and out == {"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    check("허용을 기억하지 않는다", call("/remembered")[1]["items"] == [])
    p = start_hook("Bash", {"command": "npm test"})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("같은 것을 또 물으면 또 카드가 뜬다", c is not None)
    call("/ask/%d" % c["id"], {"allow": False, "note": "지금은 하지 마"})
    code, out = done(p)
    d = (out or {}).get("hookSpecificOutput", {}).get("decision", {})
    check("거절하면 거절과 사용자의 말이 간다", code == 0 and d.get("behavior") == "deny" and "지금은 하지 마" in d.get("message", ""))

    print("2. 여러 도구, 여러 AI")
    p = start_hook("Write", {"file_path": tmp + "/proj/hub-ios/App.swift", "content": "x"}, app="codex")
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("Codex 의 파일 쓰기도 카드로", c and c["src"]["app"] == "codex" and c["from"] == "Codex 세션 · hub-ios" and c["does"][0].startswith("새 파일 만들기"))
    call("/ask/%d" % c["id"], {"allow": True})
    check("허용이 간다", done(p)[1]["hookSpecificOutput"]["decision"]["behavior"] == "allow")
    p = start_hook("mcp__chrome-devtools__click", {"uid": "3"})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("화면 누르기도 카드로", c and c["cat"] == "press")
    call("/ask/%d" % c["id"], {"allow": False})
    check("거절이 간다", done(p)[1]["hookSpecificOutput"]["decision"]["behavior"] == "deny")
    p = start_hook("Bash", {"command": "rm -rf build"})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("플롭에서 금지인 지우기도 밖 세션 것은 막지 않고 묻는다", c and c["cat"] == "delete" and "되돌릴 수 없어요" in c["if_yes"])
    call("/ask/%d" % c["id"], {"allow": False})
    done(p)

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
    off = dict(HENV, HUB_URL="http://127.0.0.1:9")
    t0 = time.time()
    check("플롭이 꺼져 있으면 바로 비켜난다", run_hook("Bash", {"command": "npm test"}, environ=off) == (0, None) and time.time() - t0 < 12)
    p = subprocess.run([sys.executable, HOOK, "--app", "claude"], input=b"not json", capture_output=True, env=HENV)
    check("이상한 입력에도 조용히 끝난다", p.returncode == 0 and p.stdout == b"")

    print("4. 묻던 세션이 사라지면 카드도 사라진다")
    p = start_hook("Bash", {"command": "npm run build"})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    check("카드가 뜬다", c is not None)
    p.kill()
    p.wait()
    check("세션이 닫히면 카드가 거둬진다", wait_for(lambda: not any(a["id"] == c["id"] for a in asks()), 45))

    print("4-2. 그 세션 쪽 창에서 먼저 답하면 카드를 거둔다 (ask-gone-1217)")
    import sqlite3
    tr = tmp + "/transcript.jsonl"
    use = lambda i, cmd: json.dumps({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": i, "name": "Bash", "input": {"command": cmd}}]}}) + "\n"
    res = lambda i: json.dumps({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": i, "content": "ok"}]}}) + "\n"
    with open(tr, "w") as f:
        f.write(use("tu0", "make app") + res("tu0") + use("tu1", "make app"))   # 앞서 같은 명령은 이미 끝남, tu1 이 지금 묻는 것
    p = start_hook("Bash", {"command": "make app"}, extra={"transcript_path": tr})
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None))
    time.sleep(6)
    check("앞서 끝난 같은 명령의 결과로는 거두지 않는다", c is not None and p.poll() is None and any(a["id"] == c["id"] for a in asks()))
    with open(tr, "a") as f:
        f.write(res("tu1")[:20])
        f.flush()
        time.sleep(1)
        f.write(res("tu1")[20:])   # 반쯤 써진 줄도 견딘다
    code, out = done(p, 20)
    note = lambda i: sqlite3.connect(tmp + "/data/hub.db").execute("SELECT status, note FROM asks WHERE id=?", (i,)).fetchone()
    check("그 세션에서 도구가 돌면 훅이 조용히 끝나고 카드가 바로 거둬진다", code == 0 and out is None and not any(a["id"] == c["id"] for a in asks()))
    check("지우지 않고 '그 세션 쪽에서 먼저 답함'으로 남는다", note(c["id"]) == ("expired", "그 세션 쪽에서 먼저 답함"))
    desk = dict(HENV, CLAUDE_CODE_ENTRYPOINT="claude-desktop")
    with open(tr, "a") as f:
        f.write(use("tu2", "make lint"))
    n0 = len(asks())
    t0 = time.time()
    p = start_hook("Bash", {"command": "make lint"}, extra={"transcript_path": tr}, environ=desk)
    time.sleep(3)
    with open(tr, "a") as f:
        f.write(res("tu2"))
    code, out = done(p, 20)
    check("데스크톱 앱 세션: 그 앱에서 곧 답하면 카드를 아예 올리지 않는다", (code, out) == (0, None) and len(asks()) == n0 and time.time() - t0 < 15)
    with open(tr, "a") as f:
        f.write(use("tu3", "make lint"))
    t0 = time.time()
    p = start_hook("Bash", {"command": "make lint"}, extra={"transcript_path": tr}, environ=desk)
    time.sleep(8)
    check("데스크톱 앱 세션: 기다리는 동안은 카드가 없다", p.poll() is None and not any(a.get("src") for a in asks()))
    c = wait_for(lambda: next((a for a in asks() if a.get("src")), None), 30)
    check("데스크톱 앱 세션: 20초 지나도 기다리면 그때 카드가 뜬다", c is not None and time.time() - t0 >= 19)
    call("/ask/%d" % c["id"], {"allow": True})
    check("그 카드에서 허용하면 허용이 간다", done(p)[1]["hookSpecificOutput"]["decision"]["behavior"] == "allow")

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
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
