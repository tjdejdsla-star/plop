#!/usr/bin/env python3
"""Codex 의 명령·파일 고치기·연결 도구도 하기 전에 plop 에 묻는지. Codex 도 서버도 띄우지 않는다."""
import io, json, os, subprocess, sys, tempfile
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ["PLOP_DATA"] = tempfile.mkdtemp()
os.environ["PLOP_CODEX"] = sys.executable
import aiusage
import approve
import engines.codex as codex
from engines.base import Req

codex.CliRun = codex._MailRun = lambda engine, req, cmd, **k: cmd


def listed(eng, method, params, args, cwd):
    """가짜 hooks/list: 받은 설정 그대로 이름표를 만들고, 남의 훅도 하나 섞는다."""
    assert method == "hooks/list" and cwd == "/", (method, cwd)
    run = json.loads(args[args.index("-c") + 1].split("command=", 1)[1].rsplit(",timeout", 1)[0])
    row = lambda k, c, s: {"key": k, "currentHash": "sha256:" + k, "command": c, "source": s}
    return {"data": [{"hooks": [row("pre", run, "sessionFlags"), row("req", run, "sessionFlags"), row("남의 훅", "echo", "project")]}]}


def broken(*a, **k):
    raise ValueError("답이 없음")


aiusage._ask_codex = listed


def start(sup, **k):
    codex._super = lambda req: sup
    return codex.Codex("codex", {"model": "m"}).start(Req("work", "글", cwd=HERE, job_id=7, plop_url="http://127.0.0.1:1", **k))


for resume in (None, "00000000-0000-0000-0000-000000000001"):
    cmd = start(True, tools="full", resume=resume)
    gate = [a for a in cmd if a.startswith("hooks.PreToolUse=")]
    assert len(gate) == 1 and "^(Bash|apply_patch|mcp__.*)$" in gate[0] and "--hook" in gate[0], cmd
    assert "unified_exec_tty" in cmd, cmd
    trust = [a for a in cmd if a.startswith("hooks.state=")]   # plop 의 훅 둘만 믿는다
    assert len(trust) == 1 and '"sha256:pre"' in trust[0] and '"sha256:req"' in trust[0] and "남의" not in trust[0], cmd
    assert "--dangerously-bypass-hook-trust" not in cmd, cmd
    assert cmd[cmd.index("hooks") - 1] == "--enable", cmd   # .codex/config.toml 이 훅을 꺼 두었어도 켠다
for cmd in (start(False, tools="full"), start(True, tools="none")):
    gate = [a for a in cmd if a.startswith("hooks.PreToolUse=")]   # 샌드박스가 막는 명령과 파일은 그대로 두고, 밖으로 나가는 연결 도구만 묻는다
    assert len(gate) == 1 and "^mcp__" in gate[0] and "Bash" not in gate[0] and "unified_exec_tty" not in cmd, cmd
aiusage._ask_codex = broken
codex._TRUST.clear()
cmd = start(True, tools="full")   # 이름표를 못 받아도 막기는 돈다
assert "--dangerously-bypass-hook-trust" in cmd and not [a for a in cmd if a.startswith("hooks.state=")], cmd
aiusage._ask_codex = listed


def hook(text, answer):
    asked.clear()
    approve.decide = lambda name, ti, call_id="": (asked.append((name, ti)), answer)[1]
    sys.stdin, out = io.StringIO(text), io.StringIO()
    with redirect_stdout(out):
        approve.hook()
    return json.loads(out.getvalue())["hookSpecificOutput"] if out.getvalue() else None


asked = []
ASK = json.dumps({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": HERE})
assert hook(ASK, ("allow", "")) is None
no = hook(ASK, ("deny", "안 돼요"))
assert no["permissionDecision"] == "deny" and no["permissionDecisionReason"] == "안 돼요"
assert hook("깨진 글", ("allow", ""))["permissionDecision"] == "deny"

PATCH = "*** Begin Patch\n*** Add File: a.txt\n+x\n*** Update File: b.txt\n*** Move to: /tmp/c.txt\n@@\n-x\n+y\n*** Delete File: d e.txt\n*** End Patch"
event = lambda name, ti, kind="PreToolUse": json.dumps({"hook_event_name": kind, "tool_name": name, "tool_input": ti, "cwd": HERE})
at = lambda n: os.path.join(HERE, n)
assert hook(event("apply_patch", {"command": PATCH}), ("allow", "")) is None
assert asked == [("Write", {"file_path": at("a.txt")}), ("Edit", {"file_path": at("b.txt")}), ("Edit", {"file_path": "/tmp/c.txt"}),
                 ("Bash", {"command": "rm '%s'" % at("d e.txt")})], asked   # 고치는 파일마다 묻는다
assert hook(event("apply_patch", {"command": PATCH}), ("deny", "x"))["permissionDecision"] == "deny" and len(asked) == 1
assert hook(event("apply_patch", {"command": "모르는 꼴"}), ("allow", ""))["permissionDecision"] == "deny"
assert hook(event("mcp__mailer__send_email", {"to": "a"}), ("deny", "x"))["permissionDecision"] == "deny" and asked[0][0] == "mcp__mailer__send_email"
yes = hook(event("mcp__mailer__send_email", {"to": "a"}, "PermissionRequest"), ("deny", "x"))   # 이미 물은 것이라 다시 묻지 않는다
assert yes["decision"] == {"behavior": "allow"} and not asked
for name in ("mcp__codex_apps__gmail_send_email", "mcp__node_repl__js", "Bash"):   # 이것들은 Codex 가 정한 대로 둔다
    assert hook(event(name, {}, "PermissionRequest"), ("allow", "")) is None

run = json.loads(codex._gate_args(codex.Codex("codex", {}), True)[3].split("command=", 1)[1].rsplit(",timeout", 1)[0])
gone = subprocess.run(["sh", "-c", run.replace("approve.py", "none.py")], input=ASK, capture_output=True, text=True)
assert gone.returncode == 2 and gone.stderr, gone   # 훅이 못 뜨면 막는다
print("통과  Codex 물음: 명령·파일은 Super 일에, 연결 도구는 모든 일에 붙고, plop 훅만 믿고, 거절·고장은 막음")
