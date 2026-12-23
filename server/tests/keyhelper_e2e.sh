#!/bin/bash
# 키 보관소 도우미 끝까지 시험 (vault-1210). 진짜 열쇠고리에 "plop.keybox / t1210.*" 시험 항목을 잠깐 넣었다가 뺀다.
#   bash tests/keyhelper_e2e.sh [<plop 서버 파이썬>]
# 1) launchd 가 띄운 '가짜 plop 서버'(정해 둔 파이썬 + 정해 둔 server.py)가 넣기·꺼내기·빼기를 해 본다 → 되어야 함
# 2) 터미널에서 같은 도우미로 꺼내기 → 막혀야 함(4)
# 3) 다른 프로그램이 창 없이 열쇠고리에서 바로 꺼내기 → 막혀야 함
set -u
PLOP="$(cd "$(dirname "$0")/.." && pwd)"
PY="${1:-$(/usr/bin/plutil -extract ProgramArguments.0 raw "$HOME/Library/LaunchAgents/app.plop.server.plist" 2>/dev/null || command -v python3)}"
T="$(mktemp -d /tmp/plop-kh-XXXX)"
LABEL="test.plop.keyhelper.$$"
fail=0
ok() { echo "  통과: $1"; }
no() { echo "  실패: $1"; fail=1; }

bash "$PLOP/tools/keyhelper/build.sh" --plop "$T" --python "$PY" >/dev/null 2>"$T/build.err" || { cat "$T/build.err"; exit 5; }
xcrun swiftc -suppress-warnings "$PLOP/tools/keyhelper/peek.swift" -o "$T/peek" 2>/dev/null
cat > "$T/server.py" <<'EOF'
import json, os, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
h = os.path.join(here, "bin", "plop-keyhelper")
def run(*a, inp=None):
    r = subprocess.run([h] + list(a), input=inp, capture_output=True)
    return {"rc": r.returncode, "out": r.stdout.decode(), "err": r.stderr.decode().strip()}
out = {"put": run("put", "t1210.a", inp=b"sk-test-1210-abcd"),
       "get": run("get", "t1210.a"),
       "put2": run("put", "t1210.a", inp=b"sk-test-1210-efgh"),
       "get2": run("get", "t1210.a"),
       "miss": run("get", "t1210.none"),
       "ping": run("ping")}
json.dump(out, open(os.path.join(here, "out.json"), "w"))
EOF
launchctl submit -l "$LABEL" -- "$PY" "$T/server.py"
for i in $(seq 1 40); do [ -f "$T/out.json" ] && break; sleep 0.25; done
launchctl remove "$LABEL" 2>/dev/null
[ -f "$T/out.json" ] || { echo "가짜 서버가 끝나지 않았어요"; exit 5; }
python3 - "$T/out.json" <<'EOF' || fail=1
import json, sys
d = json.load(open(sys.argv[1]))
bad = 0
def chk(c, m):
    global bad
    print("  %s: %s" % ("통과" if c else "실패", m)); bad |= (not c)
chk(d["put"]["rc"] == 0, "plop 서버가 넣기 %s" % d["put"])
chk(d["get"]["rc"] == 0 and d["get"]["out"] == "sk-test-1210-abcd", "plop 서버가 꺼내기")
chk(d["put2"]["rc"] == 0 and d["get2"]["out"] == "sk-test-1210-efgh", "같은 이름 바꿔 넣기")
chk(d["miss"]["rc"] == 2, "없는 키는 2")
chk(d["ping"]["rc"] == 0, "열쇠고리 풀림 확인")
sys.exit(bad)
EOF
r="$("$T/bin/plop-keyhelper" get t1210.a 2>&1)"; rc=$?
[ $rc -eq 4 ] && ok "터미널에서 도우미로 꺼내기는 막힘 ($r)" || no "터미널에서 꺼내기 rc=$rc"
r="$(sh -c "\"$T/bin/plop-keyhelper\" get t1210.a" 2>&1)"; rc=$?
[ $rc -eq 4 ] && ok "다른 셸을 거쳐도 막힘" || no "다른 셸 rc=$rc"
r="$("$T/peek" t1210.a 2>&1)"; rc=$?
[ $rc -ne 0 ] && ok "다른 프로그램이 열쇠고리에서 바로 꺼내기는 막힘 ($r)" || no "다른 프로그램이 꺼냄"
cp "$T/bin/plop-keyhelper" "$T/copy-helper"
r="$("$T/copy-helper" get t1210.a 2>&1)"; rc=$?
[ $rc -eq 4 ] && ok "도우미를 복사해 불러도 막힘" || no "복사본 rc=$rc"
# 치우기: 가짜 서버로 빼기
cat > "$T/server.py" <<'EOF'
import os, subprocess
here = os.path.dirname(os.path.abspath(__file__))
r = subprocess.run([os.path.join(here, "bin", "plop-keyhelper"), "del", "t1210.a"])
open(os.path.join(here, "del.txt"), "w").write(str(r.returncode))
EOF
launchctl submit -l "$LABEL.d" -- "$PY" "$T/server.py"
for i in $(seq 1 40); do [ -f "$T/del.txt" ] && break; sleep 0.25; done
launchctl remove "$LABEL.d" 2>/dev/null
[ "$(cat "$T/del.txt" 2>/dev/null)" = "0" ] && ok "시험 항목 빼기" || no "시험 항목 빼기"
security find-generic-password -s plop.keybox -a t1210.a >/dev/null 2>&1 && no "시험 항목이 남음" || ok "열쇠고리에 시험 항목 없음"
rm -rf "$T"
[ $fail -eq 0 ] && echo "모두 통과" || echo "실패 있음"
exit $fail
