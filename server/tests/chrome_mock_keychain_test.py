"""Chrome 을 화면 없이 띄우는 줄에는 --use-mock-keychain 이 꼭 있어야 한다.

빠지면 시험 Chrome 이 로그인 키체인을 찾다가 Mac 에 '키체인 발견할 수 없음' 창을 띄운다(2026-12-17).
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bad = []
for d, dirs, files in os.walk(ROOT):
    dirs[:] = [x for x in dirs if x not in ("node_modules", ".git", "out", "data", "data-verify", "bundle", "vendor")]
    for f in files:
        if not f.endswith((".py", ".js", ".mjs")) or f == os.path.basename(__file__):
            continue
        p = os.path.join(d, f)
        with open(p, encoding="utf-8", errors="ignore") as fh:
            for n, line in enumerate(fh, 1):
                if "--headless=new" in line and "--use-mock-keychain" not in line:
                    bad.append(f"{os.path.relpath(p, ROOT)}:{n}")

if bad:
    print("FAIL --use-mock-keychain 빠진 곳:\n  " + "\n  ".join(bad))
    sys.exit(1)
print("OK 화면 없는 Chrome 모두 --use-mock-keychain")
