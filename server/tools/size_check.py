#!/usr/bin/env python3
"""새로 커진 파일만 경고 (a5-1210). 이미 큰 파일은 목록에 두고 조용히, 새로 800줄을 넘긴 파일만 알린다.
  python3 tools/size_check.py
"""
import glob
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIMIT = 800
KNOWN_BIG = {'server.py', 'permissions.py', 'memo.py', 'route.py', 'suggest.py', 'linkmemo.py', 'worker.py', 'autotune.py', 'link.py', 'addons.py', 'dispatch.py', 'worksite.py', 'readable.py', 'store.py', 'skillrefine.py', 'flow.py', 'dropin.py', 'guard.py'}


def main():
    out = []
    for p in sorted(glob.glob(os.path.join(ROOT, "*.py")) + glob.glob(os.path.join(ROOT, "channels", "*.py"))):
        rel = os.path.relpath(p, ROOT)
        with open(p, encoding="utf-8", errors="replace") as f:
            n = sum(1 for _ in f)
        if n > LIMIT and rel not in KNOWN_BIG:
            out.append("새로 커진 파일: %s %d줄. 나눌 수 있는지 볼 것" % (rel, n))
    print("\n".join(out) or "새로 커진 파일 없음")
    return 0


if __name__ == "__main__":
    sys.exit(main())
