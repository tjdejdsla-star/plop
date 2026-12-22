#!/usr/bin/env python3
"""Codex 명령도 돌리기 전에 plop 에 묻는지. Codex 도 서버도 띄우지 않는다."""
import io, json, os, subprocess, sys, tempfile
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ["HUB_DATA"] = tempfile.mkdtemp()
os.environ["HUB_CODEX"] = sys.executable
import approve
import engines.codex as codex
from engines.base import Req

codex.CliRun = codex._MailRun = lambda engine, req, cmd, **k: cmd


def start(sup, **k):
    codex._super = lambda req: sup
    return codex.Codex("codex", {"model": "m"}).start(Req("work", "글", cwd=HERE, job_id=7, hub_url="http://127.0.0.1:1", **k))


for resume in (None, "00000000-0000-0000-0000-000000000001"):
    cmd = start(True, tools="full", resume=resume)
    gate = [a for a in cmd if a.startswith("hooks.PreToolUse=")]
    assert len(gate) == 1 and "HUB_JOB_ID=7" in gate[0] and "--hook" in gate[0], cmd
    assert "--dangerously-bypass-hook-trust" in cmd and "unified_exec_tty" in cmd, cmd
    assert cmd[cmd.index("hooks") - 1] == "--enable", cmd   # .codex/config.toml 이 훅을 꺼 두었어도 켠다
for cmd in (start(False, tools="full"), start(True, tools="none")):
    assert not [a for a in cmd if "hook" in a], cmd


def hook(text, answer):
    approve.decide = lambda name, ti: answer
    sys.stdin, out = io.StringIO(text), io.StringIO()
    with redirect_stdout(out):
        approve.hook()
    return json.loads(out.getvalue())["hookSpecificOutput"] if out.getvalue() else None


ASK = json.dumps({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": HERE})
assert hook(ASK, ("allow", "")) is None
no = hook(ASK, ("deny", "안 돼요"))
assert no["permissionDecision"] == "deny" and no["permissionDecisionReason"] == "안 돼요"
assert hook("깨진 글", ("allow", ""))["permissionDecision"] == "deny"

codex._super = lambda req: True
run = json.loads(codex._gate_args(Req("work", "글", job_id=7, hub_url="http://127.0.0.1:1"))[-1].split("command=", 1)[1].rsplit(",timeout", 1)[0])
gone = subprocess.run(["sh", "-c", run.replace("approve.py", "none.py")], input=ASK, capture_output=True, text=True)
assert gone.returncode == 2 and gone.stderr, gone   # 훅이 못 뜨면 막는다
print("통과  Codex 명령 물음: Super 일에만 붙고, 거절·고장은 막음")
