#!/bin/bash
# plop 설치하기 — 두 번 눌러 열면 이 Mac 에 plop 을 깔고 늘 켜 둡니다. 다시 열면 새 판으로 바꿉니다(설정·기록은 그대로).
# 바꿀 수 있는 값(보통은 그대로): PLOP_ROOT(설치 자리) PLOP_WORK(작업 폴더) PLOP_PORT PLOP_LABEL PLOP_AGENTS PLOP_NO_OPEN=1 PLOP_APPS(Mac 앱을 찾을 폴더, 시험용)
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

# 언어 감지 (한국어 외에는 영어 출력)
IS_KO=0
SYS_LANG="${PLOP_LANG:-$(/usr/bin/defaults read -g AppleLanguages 2>/dev/null | /usr/bin/head -n 2 | /usr/bin/tr -d ' \n\"()' || echo "${LANG:-en}")}"
case "$SYS_LANG" in *ko*|*KO*) IS_KO=1 ;; esac
msg() { if [ "$IS_KO" -eq 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }
say() { printf '%s\n' "$*"; }
stop() {
  say ""
  msg "설치를 멈췄어요: $1" "Installation stopped: $2"
  msg "이 창은 닫아도 돼요." "You can close this window."
  exit 1
}

msg "plop 을 설치할게요." "Installing plop..."
say ""

# 1. 명령어 도구(파이썬·스위프트)가 있는지 — 없으면 설치 창을 띄우고 끝날 때까지 자동 대기
if ! /usr/bin/xcrun --find swiftc >/dev/null 2>&1 || ! /usr/bin/xcrun --find python3 >/dev/null 2>&1; then
  msg "먼저 Apple 의 '명령어 도구'가 필요해요. 설치 창을 띄울게요." "Apple's Command Line Tools are required first. Opening the installer..."
  msg "안내 창에서 '설치'를 누르면 끝나는 대로 plop 설치가 저절로 이어져요(최대 15분 대기)." "Click Install in the prompt; plop setup will resume automatically once finished (waiting up to 15 min)."
  /usr/bin/xcode-select --install >/dev/null 2>&1 || true
  for i in $(seq 1 180); do
    if /usr/bin/xcrun --find swiftc >/dev/null 2>&1 && /usr/bin/xcrun --find python3 >/dev/null 2>&1; then
      break
    fi
    sleep 5
  done
  if ! /usr/bin/xcrun --find swiftc >/dev/null 2>&1 || ! /usr/bin/xcrun --find python3 >/dev/null 2>&1; then
    stop "명령어 도구 설치가 끝나면 이 파일을 다시 열어 주세요." "Please reopen this installer after Command Line Tools finish installing."
  fi
fi
PY="$(/usr/bin/python3 -c 'import os,sys;print(os.path.realpath(sys.executable))' 2>/dev/null)" || stop "파이썬을 찾지 못했어요." "Python 3 was not found."
/usr/bin/python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)' || stop "파이썬이 3.9 보다 오래됐어요. 명령어 도구를 새로 받아 주세요." "Python 3.9 or newer is required. Please update Command Line Tools."
msg "1/5 준비물 확인했어요." "1/5 Prerequisites checked."

# 1-1. 늘 켜 두기 폴더(~/Library/LaunchAgents)에 쓸 수 있는지. 다른 앱이 sudo 로 만들어 주인이 root 인 Mac 이 있다(12-18 다른 Mac 에서 PermissionError).
mkdir -p "$AGENTS" 2>/dev/null || true
if [ ! -w "$AGENTS" ]; then
  msg "  $AGENTS 폴더에 쓸 수 없어요. 관리자 암호 창이 뜨면 이 Mac 암호를 넣어 주세요." "  Cannot write to $AGENTS. Enter your Mac password if prompted."
  /usr/bin/osascript - "$AGENTS" "$(id -un)" >/dev/null 2>&1 <<'OSA' || true
on run argv
  set d to quoted form of (item 1 of argv)
  do shell script "/bin/mkdir -p " & d & " && /usr/sbin/chown " & quoted form of (item 2 of argv) & " " & d & " && /bin/chmod u+rwx " & d with administrator privileges
end run
OSA
  [ -w "$AGENTS" ] || stop "$AGENTS 폴더에 쓸 수 없어요. 터미널에서 sudo chown $(id -un) ~/Library/LaunchAgents 를 한 번 실행한 뒤 이 설치를 다시 열어 주세요." "Cannot write to $AGENTS. Run 'sudo chown $(id -un) ~/Library/LaunchAgents' in Terminal and reopen this installer."
  msg "  폴더 권한을 고쳤어요." "  Fixed folder permissions."
fi

# 2. 이미 켜져 있으면 잠깐 끄고 코드 바꾸기 (자료 폴더는 따로라 그대로)
/bin/launchctl bootout "gui/$(id -u)/$LABEL" >/dev/null 2>&1 || true
mkdir -p "$APP" "$DATA" "$LOGS"
if [ -f "$DATA/hub.db" ] && [ -f "$SRC/backup.py" ]; then   # backup-1211: 새 판으로 바꾸기 전에 자료 통째 백업 하나
  HUB_DATA="$DATA" /usr/bin/python3 "$SRC/backup.py" --why "새 판으로 바꾸기 전" 2>/dev/null | sed 's/^/  /' || true
fi
/usr/bin/rsync -a --delete --exclude 'data/' --exclude 'bin/plop-keyhelper' --exclude '__pycache__/' "$SRC/" "$APP/"
msg "2/5 plop 을 $APP 에 넣었어요." "2/5 Installed plop to $APP."

# 3. 처음 설정 (있으면 그대로)
CONF="$(/usr/bin/python3 "$APP/tools/install/first_config.py" --data "$DATA" --work "$WORK" --label "$LABEL")" || stop "처음 설정을 만들지 못했어요." "Failed to create initial configuration."
TOOLPATH="$(printf '%s' "$CONF" | /usr/bin/python3 -c 'import json,sys;print(json.load(sys.stdin)["tool_path"])')"
ENGINES="$(printf '%s' "$CONF" | /usr/bin/python3 -c 'import json,sys;print(", ".join(json.load(sys.stdin)["engines"]))')"
MADE="$(printf '%s' "$CONF" | /usr/bin/python3 -c 'import json,sys;print("1" if json.load(sys.stdin)["made"] else "")')"
if [ -z "$MADE" ]; then   # 다시 설치: 쓰던 설정 그대로(firstuse-1222)
  msg "3/5 쓰던 설정을 그대로 뒀어요. 찾은 AI 도구: ${ENGINES:-없음}" "3/5 Kept your existing settings. Detected AI tools: ${ENGINES:-none}"
elif [ -n "$ENGINES" ]; then
  msg "3/5 설정을 만들었어요. 찾은 AI 도구: $ENGINES" "3/5 Configuration ready. Detected AI tools: $ENGINES"
else
  msg "3/5 설정을 만들었어요. 아직 찾은 AI 도구가 없어요(plop 설정 > AI 연결에서 바로 설치·로그인할 수 있어요)." "3/5 Configuration ready. No AI tools found yet (you can install or sign in from Settings > AI connection in plop)."
fi

# 4. 키 보관소 도우미 (이 Mac 의 plop 서버만 부를 수 있게 이 자리에서 만듦)
PRE="$SRC/bin/plop-keyhelper"   # 나눠 주는 판에 서명돼 들어 있는 도우미(이 설치 자리용)면 그대로 씀
if [ -x "$PRE" ] && /usr/bin/codesign --verify --strict "$PRE" >/dev/null 2>&1 \
   && [ "$("$PRE" version 2>/dev/null | cut -f2)" = "$APP" ]; then
  mkdir -p "$APP/bin" && cp -p "$PRE" "$APP/bin/plop-keyhelper"
  msg "4/5 키 보관소 도우미를 넣었어요." "4/5 Installed key vault helper."
elif bash "$APP/tools/keyhelper/build.sh" --hub "$APP" --python "$PY" >"$LOGS/keyhelper-build.log" 2>&1; then
  msg "4/5 키 보관소 도우미를 만들었어요." "4/5 Built key vault helper."
else
  msg "4/5 키 보관소 도우미를 만들지 못했어요(자세히: $LOGS/keyhelper-build.log). 키 맡기기만 안 되고 나머지는 써요." "4/5 Could not build key vault helper (see $LOGS/keyhelper-build.log). Everything else still works."
fi

# 5. 늘 켜 두기 등록
RUN_LANG="en_US.UTF-8"
[ "$IS_KO" -eq 1 ] && RUN_LANG="ko_KR.UTF-8"
LABEL="$LABEL" PY="$PY" APP="$APP" DATA="$DATA" LOGS="$LOGS" PORT="$PORT" TOOLPATH="$TOOLPATH" PLIST="$PLIST" RUN_LANG="$RUN_LANG" /usr/bin/python3 - <<'EOF'
import os, plistlib
e = os.environ
pl = {
    "Label": e["LABEL"],
    "ProgramArguments": [e["PY"], "-s", os.path.join(e["APP"], "server.py")],
    "WorkingDirectory": e["APP"],
    "EnvironmentVariables": {"PATH": e["TOOLPATH"], "HUB_DATA": e["DATA"], "HUB_PORT": e["PORT"],
                             "PYTHONIOENCODING": "utf-8", "LANG": e["RUN_LANG"]},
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
/bin/launchctl bootstrap "gui/$(id -u)" "$PLIST" || stop "늘 켜 두기 등록이 안 됐어요." "Failed to register background launch agent."
for i in $(seq 1 40); do
  [ -s "$DATA/port" ] && /usr/bin/curl -fsS -o /dev/null "http://127.0.0.1:$(cat "$DATA/port")/health" 2>/dev/null && break
  sleep 0.5
done
[ -s "$DATA/port" ] || stop "plop 이 켜지지 않았어요. $LOGS/server.log 를 보여 주세요." "plop failed to start. Please check $LOGS/server.log."
P="$(cat "$DATA/port")"
msg "5/5 plop 을 켰어요. 이 Mac 을 다시 켜도 저절로 켜져요." "5/5 plop is running and will start automatically on login."
# 6. 이미 쓰던 Mac 앱(plop.app)도 새 판으로. 다른 자리(PLOP_ROOT)에 깐 plop 은 응용 프로그램의 앱을 건드리지 않는다(firstuse-1222)
if [ "$ROOT" = "$HOME/Library/Application Support/plop" ] || [ -n "${PLOP_APPS:-}" ]; then
  TEAM="$(/usr/bin/python3 -c 'import json,sys;print(json.load(open(sys.argv[1])).get("team") or "")' "$APP/release.json" 2>/dev/null || true)"
  PLOP_KO="$IS_KO" /usr/bin/python3 "$APP/tools/install/mac_app.py" --src "$HERE/../../../plop.app" --keep "$DATA/updates" --team "$TEAM" || true
fi
say ""
msg "이제 할 일" "Next steps"
msg "  - 메인 화면이 브라우저로 열려요: http://127.0.0.1:$P" "  - Main app opens in your browser: http://127.0.0.1:$P"
msg "  - (선택) 키 보관소: http://127.0.0.1:$P/internal/keybox/page" "  - (Optional) Key vault: http://127.0.0.1:$P/internal/keybox/page"
msg "  - (선택) 폰 QR 연결: http://127.0.0.1:$P/internal/link/page" "  - (Optional) Phone QR pairing: http://127.0.0.1:$P/internal/link/page"
if [ -z "${PLOP_NO_OPEN:-}" ]; then
  /usr/bin/open "http://127.0.0.1:$P" || true
fi
say ""
msg "다 됐어요. 이 창은 닫아도 돼요." "All done. You can close this window."
