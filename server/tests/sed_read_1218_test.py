"""sed 를 읽기로 볼 때는 파일 쓰기·명령 실행이 없는 것만 (12-18). 읽기면 확인 글도 '읽기만 해요'."""
import os, shlex, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import permissions as P

CASES = [("sed -n 426,445p appupdate.py", True), ("sed -E -n /x/p a.txt", True), ("sed s/a/b/g f.txt", True),
         ("sed -n '$p' f", True), ("sed -i '' s/a/b/ x.py", False), ("sed -ni p x", False),
         ("sed --in-place s/a/b/ x", False), ("sed 's/a/b/w out.txt' x", False), ("sed 's/a/b/e' x", False),
         ("sed -n '1w out.txt' x", False), ("sed '1e rm -rf x' f", False), ("sed -e '/x/w out' f", False),
         ("sed -n -e 426,445p f", True), ("sed -n -e1p f", True), ("sed --expression=1p f", True),
         ("sed -n '/^def /p' f", True), ("sed -n '1,5p;10q' f", True), ("sed -n '/a/,/b/p' f", True),
         ("sed -n -e1w/tmp/x f", False), ("sed -e1e/tmp/x f", False), ("sed --expression=1w/tmp/x f", False),
         ("sed -f evil.sed f", False), ("sed -nf evil.sed f", False), ("sed --file=evil.sed f", False),
         ("sed -n 1rfile f", False), ("sed 's|a|b|w x' f", False), ("sed -n", False),
         ("sed 's/a/b/;1w out' f", False), ("sed '1{w out' f", False)]
bad = 0
for cmd, want in CASES:
    a = shlex.split(cmd)
    got = P._read_prog(a[0], a[1:])
    line = P._prog_line(a[0], a[1:], ".")
    ok = got == want and (line is None) == want
    bad += not ok
    print("  %s  %s → 읽기 %s, 글 %r" % ("통과" if ok else "실패", cmd, got, line))
print("통과 %d, 실패 %d" % (len(CASES) - bad, bad))
sys.exit(1 if bad else 0)
