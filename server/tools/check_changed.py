#!/usr/bin/env python3
"""바뀐 파일과 이어진 시험만, 둘씩 돌린다 (a2-1210, Orca check-changed 참고).

  python3 tools/check_changed.py worker.py flow.py     # 이 파일들을 가져오거나 이름이 든 시험
  python3 tools/check_changed.py --since 60            # 60분 안에 바뀐 .py
  python3 tools/check_changed.py --all                 # 모든 시험(둘씩)
시험마다 빈 임시 HUB_DATA 를 주고, 포트는 시험이 스스로 빈 것을 고른다(tests/_kit.py).
"""
import concurrent.futures as cf
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JOBS = int(os.environ.get("CHECK_JOBS", "2"))
TIMEOUT = int(os.environ.get("CHECK_TIMEOUT", "300"))


def changed(args):
    if "--since" in args:
        mins = float(args[args.index("--since") + 1])
        cut = time.time() - mins * 60
        out = []
        for p in glob.glob(os.path.join(ROOT, "*.py")) + glob.glob(os.path.join(ROOT, "channels", "*.py")):
            if os.path.getmtime(p) >= cut:
                out.append(os.path.relpath(p, ROOT))
        return out
    return [a for a in args if not a.startswith("-")]


def pick(files):
    tests = sorted(glob.glob(os.path.join(ROOT, "tests", "*_test.py")))
    if "--all" in sys.argv:
        return tests
    stems = {os.path.splitext(os.path.basename(f))[0] for f in files}
    out = []
    for t in tests:
        name = os.path.basename(t)
        if os.path.relpath(t, ROOT) in files:
            out.append(t); continue
        try:
            src = open(t, encoding="utf-8").read()
        except OSError:
            continue
        for s in stems:
            if s in name or re.search(r"^\s*(import|from)\s+[^\n]*\b%s\b" % re.escape(s), src, re.M):
                out.append(t); break
    return out


def run(t):
    d = tempfile.mkdtemp(prefix="plop-check-")
    env = dict(os.environ, HUB_DATA=d, HUB_WORK_DIR=os.path.join(d, "work"))
    env.pop("HUB_PORT", None)
    t0 = time.time()
    try:
        r = subprocess.run([sys.executable, "-B", t], cwd=ROOT, env=env, capture_output=True, text=True, timeout=TIMEOUT)
        rc, out = r.returncode, (r.stdout + r.stderr)
    except subprocess.TimeoutExpired as e:
        rc, out = 124, "시간 넘김 %d초" % TIMEOUT
    shutil.rmtree(d, ignore_errors=True)
    return t, rc, out, time.time() - t0


def main():
    files = changed(sys.argv[1:])
    tests = pick(files)
    if not tests:
        print("돌릴 시험이 없어요.")
        return 0
    print("시험 %d개를 %d개씩 돌려요." % (len(tests), JOBS))
    bad = []
    with cf.ThreadPoolExecutor(JOBS) as ex:
        for t, rc, out, sec in ex.map(run, tests):
            name = os.path.basename(t)
            print("%s %s (%.0f초)" % ("통과" if rc == 0 else "실패", name, sec))
            if rc != 0:
                bad.append(name)
                tail = [l for l in out.splitlines() if not l.strip().startswith("통과")][-15:]
                print("\n".join("    " + l for l in tail))
    print("실패 %d개%s" % (len(bad), (": " + ", ".join(bad)) if bad else ""))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
