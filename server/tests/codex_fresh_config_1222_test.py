#!/usr/bin/env python3
"""설정이 빈 사람도 Codex 가 시작하는지. Codex 가 없으면 넘기는 값의 꼴만 본다. AI 는 부르지 않는다."""
import json, os, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ["PLOP_DATA"] = tempfile.mkdtemp()
import engines.codex as codex

OFF, CMD = "mcp_servers.node_repl.enabled=false", 'mcp_servers.node_repl.command="false"'
args = codex.lean_args({})
assert OFF in args and CMD in args, args
src = open(os.path.join(HERE, "engines", "codex.py"), encoding="utf-8").read()
assert src.count(OFF) == 1, "끄는 값은 _NO_REPL 한 곳에만 적는다"

binary = os.environ.get("CODEX_BIN") or shutil.which("codex")
if not binary:
    print("통과  넘기는 값의 꼴 (Codex 가 없어 실제로 켜 보지는 않음)")
    sys.exit(0)

MINE = '[mcp_servers.node_repl]\ncommand = "node"\nargs = ["x.js"]\n\n[mcp_servers.node_repl.env]\nA = "1"\n'
for name, text in (("빈 설정", ""), ("node_repl 이 있는 설정", MINE)):
    home = tempfile.mkdtemp()
    with open(os.path.join(home, "config.toml"), "w") as f:
        f.write(text)
    r = subprocess.run([binary] + codex._NO_REPL + ["mcp", "list", "--json"], env=dict(os.environ, CODEX_HOME=home),
                       stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
    assert r.returncode == 0, (name, r.stderr)
    row = [m for m in json.loads(r.stdout) if m["name"] == "node_repl"]
    assert row and row[0]["enabled"] is False, (name, r.stdout)
print("통과  설정이 비었거나 node_repl 이 있어도 Codex 가 시작하고 node_repl 은 꺼짐")
