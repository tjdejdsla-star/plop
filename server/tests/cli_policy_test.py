"""Real loopback plop in a new HOME. No CLI sessions, user settings or paid calls."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import urllib.request
import _kit

root = Path(__file__).resolve().parent.parent
base = Path(tempfile.mkdtemp(prefix="plop-cli-policy-")).resolve()
work = base / "Work"
for name in ("Work", "data", "home"):
    (base / name).mkdir()
port = _kit.free_port()
url = "http://127.0.0.1:%d" % port
env = dict(os.environ, HOME=str(base / "home"), PLOP_WORK_DIR=str(work), PLOP_DATA=str(base / "data"),
           PLOP_CLAUDE=str(base / "none"), PLOP_CODEX=str(base / "none"), PLOP_AGY=str(base / "none"),
           PLOP_SERVER_PORT=str(port), PLOP_URL=url, PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_LINK="0")
env.pop("PLOP_INSIDE", None)


def post(path, **body):
    req = urllib.request.Request(url + path, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=6) as r:
        return json.load(r)


def run(app, payload, **extra):
    proc = subprocess.run([sys.executable, "-B", str(root / "tools/ai_hook.py"), "--app", app],
                          text=True, input=json.dumps(payload), capture_output=True,
                          timeout=5, env=dict(env, **extra), check=True)
    return json.loads(proc.stdout) if proc.stdout else None


def test_permissions():
    post("/permissions", level="auto")
    shell = dict(hook_event_name="PermissionRequest", tool_name="Bash", tool_input={"command": "pwd"}, cwd=str(work))
    for agent in ("claude", "codex"):
        dec = run(agent, shell)["hookSpecificOutput"]
        assert dec["hookEventName"] == "PermissionRequest" and dec["decision"] == {"behavior": "allow"}
        assert run(agent, shell, PLOP_INSIDE="1") is None
    assert run("unknown", shell) is None
    a = dict(hookEventName="PreToolUse", cwd=str(work), toolCall=dict(name="run_command", args=dict(CommandLine="pwd")))
    assert run("agy", a) == {"decision": "auto_approve"}
    assert run("agy", a, PLOP_INSIDE="1") is None
    for change in [dict(Cwd="/"), dict(BypassSandbox=True), dict(IsDaemon=True), dict(CommandLine="ls; pwd"),
                   dict(CommandLine="ls /"), dict(CommandLine="ls", extra=True)]:
        payload = dict(a, toolCall=dict(name="run_command", args=dict({"CommandLine": "pwd"}, **change)))
        assert run("agy", payload) is None
    post("/permissions", engine_level=dict(engine="gemini", level="basic"))
    assert run("agy", a) is None
    assert run("codex", shell)["hookSpecificOutput"]["decision"]["behavior"] == "allow"
    post("/permissions", engine_level=dict(engine="codex", level="basic"))
    def ask(app):
        return post("/internal/asks", tool_name="Bash", tool_input={"command":"pwd"}, outside={"app":app,"cwd":str(work)})
    assert ask("future")["status"] == "pass"
    assert ask("codex")["status"] == "pass"
    assert ask("claude")["status"] == "allowed"
    print("PASS CLI auto, per-engine exceptions, unknown CLI and no duplicate approvals")


def test_config():
    for app, path in [("claude", ".claude/settings.json"), ("codex", ".codex/hooks.json"), ("agy", ".gemini/config/hooks.json")]:
        f = base / "home" / path
        f.parent.mkdir(parents=True, exist_ok=True)
        seed = {"keep": {"enabled": False}}
        f.write_text(json.dumps(seed))
        def toggle(on):
            return post("/notify/ai_hook", app=app, on=on)["ai_hook"][app]["on"]
        assert toggle(True) and toggle(True)
        before = json.loads(f.read_text())
        key, event = ("plop-review", "PreToolUse") if app == "agy" else ("hooks", "PermissionRequest")
        assert len(before[key][event]) == 1
        other = {"type":"command","command":"python3 /tmp/another_ai_hook.py --app codex"}
        before[key][event][0]["hooks"].append(other)
        f.write_text(json.dumps(before))
        assert not toggle(False)
        after = json.loads(f.read_text())
        assert after["keep"] == seed["keep"] and after[key][event][0]["hooks"] == [other]
        assert list(f.parent.glob(f.name + ".bak-plop-*"))
        if app != "agy":
            f.write_text('{"hooks":"custom"}')
            proc = subprocess.run([sys.executable, "-B", str(root / "tools/ai_hook.py"), "install", app], env=env, capture_output=True)
            assert proc.returncode != 0 and f.read_text() == '{"hooks":"custom"}'
    print("PASS isolated installs, backups, idempotence, mixed hooks and malformed settings")


def test_acp():
    sys.path.insert(0, str(root))
    from engines.acp import AcpRun
    run = AcpRun.__new__(AcpRun)
    sent, run._nos = [], []
    run._send = sent.append
    for allowed, options, wanted in [
        (True, ["allow_always", "allow_once"], "allow_once"),
        (False, ["reject_always", "reject_once"], "reject_once"),
        (True, ["allow_always"], None), (True, ["allow_once", "allow_once"], None),
        (False, ["allow_once"], None), (True, ["unknown"], None)]:
        run._decide = lambda tc: (allowed, "")
        run._answer(1, {"toolCall": {}, "options":[dict(kind=k, optionId=k) for k in options]})
        expected = dict(outcome="selected", optionId=wanted) if wanted else dict(outcome="cancelled")
        assert sent[-1]["result"]["outcome"] == expected
    print("PASS ACP single-use grants, duplicate IDs, permanent-only and unknown options")


if __name__ == "__main__":
    srv = subprocess.Popen([sys.executable, "-B", str(root / "server.py")], env=env, stdout=subprocess.PIPE)
    try:
        assert srv.stdout.readline()
        test_permissions()
        test_config()
    finally:
        srv.terminate()
        srv.wait(timeout=10)
    os.environ.update(env)
    test_acp()
