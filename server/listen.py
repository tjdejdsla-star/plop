# -*- coding: utf-8 -*-
"""녹음과 영상의 말을 이 Mac 안에서 글로 옮긴다 (listen-1225).

- macOS 26 부터 들어 있는 받아쓰기(SpeechAnalyzer)를 쓴다. 바깥으로 보내지 않고, 돈이나 AI 한도도 쓰지 않는다.
- text()  서버가 받은 녹음·영상에 붙일 글. 못 하면 "" (다른 Mac, 말이 없는 소리, 너무 긴 것).
- 맡은 일의 AI 는 명령으로 부른다: python3 listen.py 파일 [언어 ko-KR]   → 줄마다 [분:초] 말
"""
import os
import re
import subprocess
import sys

import devkit

SOURCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "listen.swift")


def _run(path, language, wait):
    """→ ([(초, 말)], 오류 글)"""
    cmd = devkit.swift("plop-listen", SOURCE) if sys.platform == "darwin" else None
    if not cmd:
        return [], "이 컴퓨터에서는 받아쓸 수 없어요."
    try:
        p = subprocess.run(cmd + [path, language], stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace", timeout=wait)
    except subprocess.TimeoutExpired:
        return [], "받아쓰기가 너무 오래 걸려 멈췄어요."
    except OSError as e:
        return [], str(e)
    rows = [line.split("\t", 1) for line in p.stdout.splitlines() if "\t" in line]
    return [(int(at), said) for at, said in rows if at.isdigit() and re.search(r"\w", said)], "" if p.returncode == 0 else (p.stderr.strip().splitlines() or ["받아쓰지 못했어요."])[-1]


def text(path, wait=60, language="ko-KR"):
    rows, error = _run(path, language, wait)
    return "" if error else " ".join(said for _, said in rows)


def main(args):
    if not args or args[0].startswith("-") or not os.path.isfile(args[0]):
        print("쓰는 법: python3 listen.py 파일 [언어 ko-KR]", file=sys.stderr)
        return 2
    rows, error = _run(args[0], args[1] if len(args) > 1 else "ko-KR", 3600)
    for at, said in rows:
        h, m = divmod(at // 60, 60)
        print("[%s%02d:%02d] %s" % ("%d:" % h if h else "", m, at % 60, said))
    if error or not rows:
        print(error or "말소리가 없어요.", file=sys.stderr)
    return 1 if error else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
