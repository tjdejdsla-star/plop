# -*- coding: utf-8 -*-
"""지어낸 명령마다 묻는지 안 묻는지 (tests/cases/perm.json · send.json). 명령은 하나도 돌리지 않는다.
자료는 파이썬과 상관없는 JSON 이라, 다른 말로 쓴 plop 본체도 같은 자료로 견줄 수 있다."""
import json, os, shutil, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
W = os.path.realpath(tempfile.mkdtemp(prefix="cases-", dir=os.path.expanduser("~")))   # 임시 자리로 보이지 않는 곳
T = tempfile.mkdtemp()
os.environ.update(PLOP_DATA=T, PLOP_CONFIG=T + "/config.json", PLOP_WORK_DIR=W)


with open(T + "/config.json", "w") as f:
    json.dump({"perm_level": "super", "workshop": "shop", "blocked_dirs": ["live-shop"]}, f)
import config, permissions as P, sendgate, super_check, super_look  # noqa: E402
from _tools import Check  # noqa: E402

ck = Check(stop=False)
load = lambda name: json.load(open(os.path.join(HERE, "cases", name), encoding="utf-8"))
P.SELF.update({"127.0.0.1:8787", "localhost:8787", "0.0.0.0:8787"})


def put(root, files):
    for name, text in files.items():
        p = os.path.join(root, name)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf-8") as f:
            f.write(fill(text))
        os.chmod(p, 0o755)


SHOP, DOC = W + "/shop/tmp/here", W + "/shop/projects/original"
fill = lambda s: s.replace("{DOC}", DOC).replace("{SHOP}", SHOP)
sleeper = subprocess.Popen(["sleep", "300"])
LIFE = 77001
name0, ps0, num0 = P._proc_name, P._ps, super_look._numbers
KNOWN = {LIFE: "claude", sleeper.pid: "sleep"}   # ps 를 못 쓰는 자리(샌드박스)에서도 같게
P._proc_name = lambda pid: KNOWN.get(int(pid)) or name0(pid)
P._ps = lambda pid: (1, KNOWN[int(pid)]) if int(pid) in KNOWN else ps0(pid)
super_look._numbers = lambda argv: [LIFE] if any(":8787" in a for a in argv) else num0(argv)
try:
    d = load("perm.json")
    os.makedirs(DOC)
    put(DOC, {"a.txt": "원본"})
    put(SHOP, d["files"])
    put(SHOP, {k: "%s\n" % {"ok": sleeper.pid, "me": os.getpid(), "life": LIFE}.get(v, v) for k, v in d["pids"].items()})
    for lv in ("super", "basic"):
        config.get().update(perm_level=lv)
        for c in d["cases"]:
            want = c.get(lv)
            if not want:
                continue
            cmd = fill(c["cmd"])
            cat, _ = P.classify_bash(cmd, SHOP, cwd=SHOP, job=77)
            if lv == "super":
                asks = cat in ("lifeline", "keybox") or super_check.check(cat, "Bash", {"command": cmd}, SHOP)[0] != "allow"
            else:
                asks = cat not in ("read_work", "read_out", "write_shop", "write_work")
            ck("%s %s: %s" % (lv, want, c["cmd"][:90].replace("\n", "⏎")), asks == (want == "ask"), cat)
    config.get().update(perm_level="super")
    d = load("send.json")
    box = os.path.join(T, "send")
    put(box, d["files"])
    for want in ("ask", "fine"):
        for c in d[want]:
            ck("보내기 %s: %s" % (want, c[:90].replace("\n", "⏎")), bool(sendgate.sends(c, box, None, lambda: 'bundleID="com.google.Chrome"')) == (want == "ask"))
finally:
    sleeper.kill()
    shutil.rmtree(W, ignore_errors=True)
    shutil.rmtree(T, ignore_errors=True)
print("통과 %d · 실패 %d" % (ck.n, len(ck.bad)))
sys.exit(1 if ck.bad else 0)
