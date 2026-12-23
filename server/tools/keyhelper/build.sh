#!/bin/bash
# plop 키 보관소 도우미 만들기 (vault-1210)
#   bash tools/keyhelper/build.sh [--plop <plop 폴더>] [--python <server.py 를 돌리는 파이썬>] [--sign <서명 이름>]
#   bash tools/keyhelper/build.sh --release <나올 파일> [--runtime <plop.app>]
#     나눠 주는 판: 설치 자리(~/Library/Application Support/plop/app)를 박고, 함께 나가는 plop.app(tools/runtime)이나 명령어 도구 파이썬이
#     부를 수 있게 한다. Apple 칩·인텔 둘 다, Developer ID 가 있으면 그것으로 서명(공증용 시각 도장 포함)
# 결과: <plop 폴더>/bin/plop-keyhelper
# - 도우미 안에 plop 폴더 자리와 "plop 서버를 돌리는 파이썬의 서명"을 박는다. 그래서 도우미를 다른 곳에 복사해도,
#   다른 파이썬이 불러도 키를 내주지 않는다. plop 폴더를 옮기거나 파이썬(시작 파일)을 바꾸면 다시 만든다.
# - 서명: 고정된 서명(Apple Development / Developer ID)이 있으면 그것으로. 그래야 다시 만들어도 열쇠고리가 같은 도우미로 알아본다.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
PLOP="$(cd "$HERE/../.." && pwd)"
PY=""
SIGN=""
REL=""
RUNTIME=""
while [ $# -gt 0 ]; do
  case "$1" in
    --plop) PLOP="$(cd "$2" && pwd)"; shift 2;;
    --python) PY="$2"; shift 2;;
    --sign) SIGN="$2"; shift 2;;
    --release) REL="$2"; shift 2;;
    --runtime) RUNTIME="$2"; shift 2;;
    *) echo "모르는 값: $1" >&2; exit 6;;
  esac
done

if [ -n "$REL" ]; then
  PLOP="~/Library/Application Support/plop/app"
  REQ='anchor apple and identifier "com.apple.python3"'
  PY="(명령어 도구 파이썬)"
  if [ -n "$RUNTIME" ]; then
    MINE="$(/usr/bin/codesign -d -r- "$RUNTIME" 2>/dev/null | sed -n 's/^.*designated => //p')"   # 그 묶음의 서명이 스스로 밝히는 조건(이름표와 팀)
    [ -n "$MINE" ] || { echo "plop.app 의 서명을 읽지 못했어요: $RUNTIME" >&2; exit 5; }
    REQ="($REQ) or ($MINE)"
    PY="plop.app, 명령어 도구 파이썬"
  fi
fi
# plop 서버를 돌리는 파이썬: 주지 않으면 늘 켜기 등록(launchd)에서 찾고, 없으면 python3
if [ -z "$REL" ] && [ -z "$PY" ]; then
  for pl in "$HOME/Library/LaunchAgents/"*.plist; do
    if [ -f "$pl" ] && /usr/bin/plutil -extract ProgramArguments.1 raw "$pl" 2>/dev/null | grep -q "^$PLOP/server.py$"; then
      PY="$(/usr/bin/plutil -extract ProgramArguments.0 raw "$pl")"; break
    fi
  done
fi
[ -n "$PY" ] || PY="$(command -v python3)"
if [ -z "$REL" ]; then
# Apple 이 서명한 파이썬(Xcode·명령어 도구, /usr/bin/python3 가 넘겨주는 것)이면 "Apple 서명 + 그 파이썬의 이름표"로,
# 아니면(이름을 바꾼 시작 파일 등) 그 파일 하나의 지문(cdhash)으로 박는다. sh·perl 같은 다른 Apple 프로그램은 통과하지 못한다.
if /usr/bin/codesign --verify -R="anchor apple" "$PY" >/dev/null 2>&1; then
  REAL="$("$PY" -c 'import os,sys;print(os.path.realpath(sys.executable))')"
  IDF="$(/usr/bin/codesign -dv "$REAL" 2>&1 | sed -n 's/^Identifier=//p' | head -1)"
  [ -n "$IDF" ] || { echo "파이썬 이름표를 읽지 못했어요: $REAL" >&2; exit 5; }
  REQ="anchor apple and identifier \"$IDF\""
else
  CD="$(/usr/bin/codesign -dvvv "$PY" 2>&1 | sed -n 's/^CDHash=//p' | head -1)"
  [ -n "$CD" ] || { echo "파이썬 서명을 읽지 못했어요: $PY" >&2; exit 5; }
  REQ="cdhash H\"$CD\""
fi
fi

if [ -z "$SIGN" ]; then
  SIGN="$(/usr/bin/security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Developer ID Application:[^"]*\)".*/\1/p' | head -1)"
  [ -n "$SIGN" ] || SIGN="$(/usr/bin/security find-identity -v -p codesigning 2>/dev/null | sed -n 's/.*"\(Apple Development:[^"]*\)".*/\1/p' | head -1)"
  [ -n "$SIGN" ] || { SIGN="-"; echo "알림: 고정 서명이 없어 임시 서명으로 만들어요. 다시 만들면 열쇠고리가 새 도우미로 보고 키를 다시 맡겨야 해요." >&2; }
fi

esc() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/Build.swift" <<EOF
// build.sh 가 만든 파일 — 손으로 고치지 않는다
let PLOP_DIR = "$(esc "$PLOP")"
let PARENT_REQ = "$(esc "$REQ")"
EOF
if [ -n "$REL" ]; then
  OUT="$REL"; mkdir -p "$(dirname "$OUT")"
  for a in arm64 x86_64; do
    /usr/bin/xcrun swiftc -O -suppress-warnings -target $a-apple-macos13.0 "$HERE/main.swift" "$TMP/Build.swift" -o "$TMP/h-$a"
  done
  /usr/bin/lipo -create "$TMP/h-arm64" "$TMP/h-x86_64" -output "$TMP/plop-keyhelper"
else
  mkdir -p "$PLOP/bin"
  OUT="$PLOP/bin/plop-keyhelper"
  /usr/bin/xcrun swiftc -O -suppress-warnings "$HERE/main.swift" "$TMP/Build.swift" -o "$TMP/plop-keyhelper"
fi
TS=""; case "$SIGN" in "Developer ID"*) TS="--timestamp";; esac
/usr/bin/codesign --force --options runtime $TS --identifier app.plop.keyhelper --sign "$SIGN" "$TMP/plop-keyhelper" >/dev/null
mv -f "$TMP/plop-keyhelper" "$OUT"
chmod 755 "$OUT"
echo "만듦: $OUT"
echo "  plop 자리: $PLOP"
echo "  부를 수 있는 파이썬: $PY ($REQ)"
echo "  서명: $SIGN"
