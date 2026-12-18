#!/bin/bash
# plop 설치하기 — 두 번 눌러 열면 이 Mac 에 plop 을 깔고 늘 켜 둡니다. 다시 열면 새 판으로 바꿉니다(설정·기록은 그대로).
# 바꿀 수 있는 값(보통은 그대로): PLOP_ROOT(설치 자리) PLOP_WORK(작업 폴더) PLOP_PORT PLOP_LABEL PLOP_AGENTS PLOP_NO_OPEN=1
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC="$HERE/app"
[ -f "$SRC/server.py" ] || SRC="$(cd "$HERE/../.." && pwd)"          # 꾸러미가 아니라 원본 안에서 돌릴 때
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
WORK="${PLOP_WORK:-$HOME/plop}"
PORT="${PLOP_PORT:-8787}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
APP="$ROOT/app"; DATA="$ROOT/data"; LOGS="$ROOT/logs"
PLIST="$AGENTS/$LABEL.plist"
say() { printf '%s\n' "$*"; }
stop() { say ""; say "설치를 멈췄어요: $*"; say "이 창은 닫아도 돼요."; exit 1; }

say "plop 을 설치할게요."
say ""

# 1. 명령어 도구(파이썬·스위프트)가 있는지
if ! /usr/bin/xcrun --find swiftc >/dev/null 2>&1 || ! /usr/bin/xcrun --find python3 >/dev/null 2>&1; then
  say "먼저 Apple 의 '명령어 도구'가 필요해요. 설치 창을 띄울게요."
  /usr/bin/xcode-select --install >/dev/null 2>&1 || true
  stop "명령어 도구 설치가 끝나면 이 파일을 다시 열어 주세요."
fi
PY="$(/usr/bin/python3 -c 'import os,sys;print(os.path.realpath(sys.executable))' 2>/dev/null)" || stop "파이썬을 찾지 못했어요."
/usr/bin/python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' || stop "파이썬이 3.9 보다 오래됐어요. 명령어 도구를 새로 받아 주세요."
say "1/5 준비물 확인했어요."

# 1-1. 늘 켜 두기 폴더(~/Library/LaunchAgents)에 쓸 수 있는지. 다른 앱이 sudo 로 만들어 주인이 root 인 Mac 이 있다(12-18 다른 Mac 에서 PermissionError).
mkdir -p "$AGENTS" 2>/dev/null || true
if [ ! -w "$AGENTS" ]; then
  say "  $AGENTS 폴더에 쓸 수 없어요. 관리자 암호 창이 뜨면 이 Mac 암호를 넣어 주세요."
  /usr/bin/osascript - "$AGENTS" "$(id -un)" >/dev/null 2>&1 <<'OSA' || true
on run argv
  set d to quoted form of (item 1 of argv)
  do shell script "/bin/mkdir -p " & d & " && /usr/sbin/chown " & quoted form of (item 2 of argv) & " " & d & " && /bin/chmod u+rwx " & d with administrator privileges
end run
OSA
  [ -w "$AGENTS" ] || stop "$AGENTS 폴더에 쓸 수 없어요. 터미널에서 sudo chown $(id -un) ~/Library/LaunchAgents 를 한 번 실행한 뒤 이 설치를 다시 열어 주세요."
  say "  폴더 권한을 고쳤어요."
fi

# 2. 이미 켜져 있으면 잠깐 끄고 코드 바꾸기 (자료 폴더는 따로라 그대로)
/bin/launchctl bootout "gui/$(id -u)/$LABEL" >/dev/null 2>&1 || true
mkdir -p "$APP" "$DATA" "$LOGS"
if [ -f "$DATA/hub.db" ] && [ -f "$SRC/backup.py" ]; then   # backup-1211: 새 판으로 바꾸기 전에 자료 통째 백업 하나
  HUB_DATA="$DATA" /usr/bin/python3 "$SRC/backup.py" --why "새 판으로 바꾸기 전" 2>/dev/null | sed 's/^/  /' || true
fi
/usr/bin/rsync -a --delete --exclude 'data/' --exclude 'bin/plop-keyhelper' --exclude '__pycache__/' "$SRC/" "$APP/"
say "2/5 plop 을 $APP 에 넣었어요."

# 3. 처음 설정 (있으면 그대로)
CONF="$(/usr/bin/python3 "$APP/tools/install/first_config.py" --data "$DATA" --work "$WORK" --label "$LABEL")" || stop "처음 설정을 만들지 못했어요."
TOOLPATH="$(printf '%s' "$CONF" | /usr/bin/python3 -c 'import json,sys;print(json.load(sys.stdin)["tool_path"])')"
ENGINES="$(printf '%s' "$CONF" | /usr/bin/python3 -c 'import json,sys;print(", ".join(json.load(sys.stdin)["engines"]))')"
say "3/5 설정을 만들었어요. 찾은 AI 도구: ${ENGINES:-없음}"

# 4. 키 보관소 도우미 (이 Mac 의 plop 서버만 부를 수 있게 이 자리에서 만듦)
PRE="$SRC/bin/plop-keyhelper"   # 나눠 주는 판에 서명돼 들어 있는 도우미(이 설치 자리용)면 그대로 씀
if [ -x "$PRE" ] && /usr/bin/codesign --verify --strict "$PRE" >/dev/null 2>&1 \
   && [ "$("$PRE" version 2>/dev/null | cut -f2)" = "$APP" ]; then
  mkdir -p "$APP/bin" && cp -p "$PRE" "$APP/bin/plop-keyhelper"
  say "4/5 키 보관소 도우미를 넣었어요."
elif bash "$APP/tools/keyhelper/build.sh" --hub "$APP" --python "$PY" >"$LOGS/keyhelper-build.log" 2>&1; then
  say "4/5 키 보관소 도우미를 만들었어요."
else
  say "4/5 키 보관소 도우미를 만들지 못했어요(자세히: $LOGS/keyhelper-build.log). 키 맡기기만 안 되고 나머지는 써요."
fi

# 5. 늘 켜 두기 등록
LABEL="$LABEL" PY="$PY" APP="$APP" DATA="$DATA" LOGS="$LOGS" PORT="$PORT" TOOLPATH="$TOOLPATH" PLIST="$PLIST" /usr/bin/python3 - <<'EOF'
import os, plistlib
e = os.environ
pl = {
    "Label": e["LABEL"],
    "ProgramArguments": [e["PY"], "-s", os.path.join(e["APP"], "server.py")],
    "WorkingDirectory": e["APP"],
    "EnvironmentVariables": {"PATH": e["TOOLPATH"], "HUB_DATA": e["DATA"], "HUB_PORT": e["PORT"],
                             "PYTHONIOENCODING": "utf-8", "LANG": "ko_KR.UTF-8"},
    "RunAtLoad": True,
    "KeepAlive": True,
    "ThrottleInterval": 10,
    "StandardOutPath": os.path.join(e["LOGS"], "server.log"),
    "StandardErrorPath": os.path.join(e["LOGS"], "server.log"),
}
tmp = e["PLIST"] + ".tmp"
with open(tmp, "wb") as f:
    plistlib.dump(pl, f)
os.replace(tmp, e["PLIST"])
EOF
rm -f "$DATA/port"
/bin/launchctl bootstrap "gui/$(id -u)" "$PLIST" || stop "늘 켜 두기 등록이 안 됐어요."
for i in $(seq 1 40); do
  [ -s "$DATA/port" ] && /usr/bin/curl -fsS -o /dev/null "http://127.0.0.1:$(cat "$DATA/port")/health" 2>/dev/null && break
  sleep 0.5
done
[ -s "$DATA/port" ] || stop "plop 이 켜지지 않았어요. $LOGS/server.log 를 보여 주세요."
P="$(cat "$DATA/port")"
say "5/5 plop 을 켰어요. 이 Mac 을 다시 켜도 저절로 켜져요."
say ""
say "이제 할 일"
say "  1) 열리는 '키 보관소' 화면에서 쓰는 AI 키를 맡겨 주세요(없으면 건너뛰어도 돼요)."
say "  2) 아이폰 plop 앱으로 이 Mac 을 연결해 주세요(열리는 '연결' 화면)."
say "  주소: http://127.0.0.1:$P"
if [ -z "${PLOP_NO_OPEN:-}" ]; then
  /usr/bin/open "http://127.0.0.1:$P/internal/keybox/page" || true
  /usr/bin/open "http://127.0.0.1:$P/internal/link/page" || true
fi
say ""
say "다 됐어요. 이 창은 닫아도 돼요."
