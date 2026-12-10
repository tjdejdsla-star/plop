#!/usr/bin/env python3
"""옛 앱·옛 기록 맞춤 코드(COMPAT 꼬리표) 한눈에 (c3-1210, Paseo COMPAT 꼬리표 참고).
  python3 tools/compat_list.py        # 파일:줄  무엇 · 언제 지우나
새 앱이 다 깔리면(서버 /health 의 min_app 을 올린 뒤) 여기 나온 곳을 지운다.
"""
import glob
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TAG = re.compile(r"#.*?COMPAT\((.+)\)\s*$")


def main():
    n = 0
    for p in sorted(glob.glob(os.path.join(ROOT, "*.py")) + glob.glob(os.path.join(ROOT, "channels", "*.py"))):
        if os.path.basename(p) == "compat_list.py":
            continue
        for i, line in enumerate(open(p, encoding="utf-8"), 1):
            m = TAG.search(line)
            if m:
                n += 1
                print("%s:%d  %s" % (os.path.relpath(p, ROOT), i, m.group(1)))
    print("COMPAT %d곳" % n)


if __name__ == "__main__":
    main()
