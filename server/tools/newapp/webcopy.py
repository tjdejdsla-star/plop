#!/usr/bin/env python3
"""웹 앱 폴더에서 남에게 보여도 되는 파일만 올릴 자리로 옮긴다.  webcopy.py <앱 폴더> <올릴 자리>

숨은 파일(.git 따위), build/, 바로가기(링크), 아래 종류가 아닌 파일은 옮기지 않는다. 옮긴 파일 이름을 한 줄씩 적는다.
"""
import os
import shutil
import sys

OK = {".html", ".css", ".js", ".mjs", ".json", ".webmanifest", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".ico", ".woff2", ".mp3", ".m4a", ".wav", ".mp4", ".wasm"}
SKIP = {"build", "node_modules", "tests", "data"}


def copy(src, dst):
    out = []
    for base, dirs, files in os.walk(src):
        dirs[:] = [d for d in dirs if not d.startswith(".") and d not in SKIP and not os.path.islink(os.path.join(base, d))]
        for f in sorted(files):
            p = os.path.join(base, f)
            if f.startswith(".") or os.path.islink(p) or os.path.splitext(f)[1].lower() not in OK:
                continue
            rel = os.path.relpath(p, src)
            os.makedirs(os.path.dirname(os.path.join(dst, rel)), exist_ok=True)
            shutil.copyfile(p, os.path.join(dst, rel))
            out.append(rel)
    return out


if __name__ == "__main__":
    print("\n".join(copy(sys.argv[1], sys.argv[2])))
