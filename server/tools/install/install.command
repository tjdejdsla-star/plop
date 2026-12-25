#!/bin/bash
# plop 설치하기 — 이 Mac 에 plop 을 넣고 늘 켜 둡니다. 다시 돌리면 새 판으로 바꿉니다(설정·기록은 그대로).
# 설치 창(tools/setup), Homebrew, plop 안의 새 판 받기(selfupdate.py)가 모두 이 파일 하나로 깝니다.
# 새 파일을 옆에 다 갖춰 놓은 뒤에야 쓰던 plop 을 끄고 바꿔 끼우며, 켜지지 않으면 앞 판으로 저절로 되돌립니다(runtime-1222).
# 바꿀 수 있는 값(보통은 그대로): PLOP_ROOT(설치 자리) PLOP_WORK(작업 폴더) PLOP_PORT PLOP_LABEL PLOP_AGENTS PLOP_NO_OPEN=1
#   PLOP_APPS(Mac 앱을 찾을 폴더, 시험용) PLOP_RUNTIME(서버를 돌릴 plop.app. 없으면 이 파일 옆의 것)
#   PLOP_PROGRESS=1: 창이 읽을 줄도 함께 찍기. "@plop step <이름>", "@plop fail <까닭>", "@plop done <포트>"
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
SRC="$HERE/app"
[ -f "$SRC/server.py" ] || SRC="$(cd "$HERE/../.." && pwd)"          # 꾸러미가 아니라 원본 안에서 돌릴 때
cd /                                                                 # 앞 판의 폴더 안에서 불려도 그 폴더를 바꿀 수 있게
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
WORK="${PLOP_WORK:-$HOME/plop}"
PORT="${PLOP_PORT:-8787}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
RT="${PLOP_RUNTIME:-$HERE/plop.app}"
APP="$ROOT/app"; RUN="$ROOT/plop.app"; DATA="$ROOT/data"; LOGS="$ROOT/logs"
NEW="$ROOT/.new"; OLD="$ROOT/.old"   # 갖춰 놓는 자리, 바꾸는 동안 앞 판을 두는 자리
PLIST="$AGENTS/$LABEL.plist"
JOB="gui/$(id -u)/$LABEL"

# 한국어 Mac 이 아니면 영어로
IS_KO=0
SYS_LANG="${PLOP_LANG:-$(/usr/bin/defaults read -g AppleLanguages 2>/dev/null | /usr/bin/head -n 2 | /usr/bin/tr -d ' \n\"()' || echo "${LANG:-en}")}"
case "$SYS_LANG" in *ko*|*KO*) IS_KO=1 ;; esac
msg() { if [ "$IS_KO" -eq 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }
mark() { [ -z "${PLOP_PROGRESS:-}" ] || printf '@plop %s\n' "$*"; }
stop() {   # 까닭 이름, 한국어, 영어
  mark "fail $1"
  msg "설치를 멈췄어요. $2" "Installation stopped. $3"
  exit 1
}
copy() {   # 폴더째 옮겨 담기. 자리가 모자라면 그렇게 알린다
  local err
  mkdir -p "$2"
  err="$(/usr/bin/rsync -a "${@:3}" "$1/" "$2/" 2>&1)" && return 0
  case "$err" in
    *"No space left"*) stop space "저장 공간이 모자라요. 조금 비운 뒤 다시 해 주세요." "There isn't enough storage. Free up some space and try again." ;;
  esac
  printf '%s\n' "$err" | /usr/bin/tail -n 5
  stop copy "파일을 넣지 못했어요." "Couldn't copy the files."
}
off() {   # 끄고, 정말 내려갈 때까지 기다린다(덜 내려갔을 때 다시 올리면 launchd 가 거절한다)
  /bin/launchctl bootout "$JOB" >/dev/null 2>&1 || true
  for _ in $(seq 1 100); do /bin/launchctl print "$JOB" >/dev/null 2>&1 || return 0; sleep 0.25; done
}
on() { /bin/launchctl bootstrap "gui/$(id -u)" "$PLIST"; }

CHANGING=""
finish() {
  local rc=$?
  trap - EXIT
  set +e
  if [ "$rc" -ne 0 ] && [ -n "$CHANGING" ]; then
    off
    for d in app plop.app; do
      [ -d "$OLD/$d" ] || continue
      [ "$d" = app ] && [ -d "$APP/data" ] && mv "$APP/data" "$OLD/app/data"
      rm -rf "${ROOT:?}/$d" && mv "$OLD/$d" "$ROOT/$d"
    done
    if [ -f "$OLD/server.plist" ]; then
      cp "$OLD/server.plist" "$PLIST" && on && msg "쓰던 plop 으로 되돌렸어요." "Your previous plop is back."
    else
      rm -f "$PLIST"
    fi
  fi
  rm -rf "$NEW" "$OLD"
  exit "$rc"
}
trap finish EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

if [ -f "$PLIST" ]; then msg "plop 을 새 판으로 바꿀게요." "Updating plop."; else msg "plop 을 설치할게요." "Installing plop."; fi
mark step files

# 1. 서버를 돌릴 파이썬. 함께 온 plop.app 을 쓰고, 그것이 없거나 안 도는 Mac(인텔)에서만 Apple 명령어 도구의 것을 찾는다
if "$RT/Contents/MacOS/plop" -I -c '' >/dev/null 2>&1; then
  PY="$RT/Contents/MacOS/plop"; KEEP="$RUN/Contents/MacOS/plop"
else
  RT=""
  tools() { /usr/bin/xcrun --find swiftc >/dev/null 2>&1 && /usr/bin/xcrun --find python3 >/dev/null 2>&1; }
  if ! tools; then
    msg "먼저 Apple 의 명령어 도구가 필요해요. 뜨는 창에서 '설치'를 누르면 받는 대로 이어서 깔아요." "Apple's Command Line Tools are needed first. Click Install in the prompt; plop continues once they're ready."
    /usr/bin/xcode-select --install >/dev/null 2>&1 || true
    for _ in $(seq 1 180); do tools && break; sleep 5; done
    tools || stop tools "명령어 도구를 다 받으면 다시 열어 주세요." "Open this again after Command Line Tools finish installing."
  fi
  PY="$(/usr/bin/python3 -c 'import os,sys;print(os.path.realpath(sys.executable))' 2>/dev/null)" || stop tools "파이썬을 찾지 못했어요." "Python 3 was not found."
  "$PY" -c 'import sys; sys.exit(sys.version_info < (3, 9))' || stop tools "명령어 도구가 오래됐어요. 새로 받아 주세요." "Please update Command Line Tools."
  KEEP="$PY"
fi

# 2. 늘 켜 두기 폴더에 쓸 수 있는지. 다른 앱이 관리자 권한으로 만들어 주인이 root 인 Mac 이 있다(12-18)
mkdir -p "$AGENTS" 2>/dev/null || true
if [ ! -w "$AGENTS" ]; then
  /usr/bin/osascript - "$AGENTS" "$(id -un)" >/dev/null 2>&1 <<'OSA' || true
on run argv
  set d to quoted form of (item 1 of argv)
  do shell script "/bin/mkdir -p " & d & " && /usr/sbin/chown " & quoted form of (item 2 of argv) & " " & d & " && /bin/chmod u+rwx " & d with administrator privileges
end run
OSA
  [ -w "$AGENTS" ] || stop agents "로그인할 때 켜지게 등록하려면 이 Mac 의 암호가 필요해요." "Your Mac password is needed so plop can start at login."
fi

# 3. 새 판을 옆에 갖춘다. 쓰던 plop 은 아직 켜져 있다
if [ -d "$OLD/app" ] && [ ! -d "$APP" ]; then mv "$OLD/app" "$APP"; fi   # 지난번에 바꾸다 Mac 이 꺼졌으면 앞 판부터 제자리로
if [ -d "$OLD/plop.app" ] && [ ! -d "$RUN" ]; then mv "$OLD/plop.app" "$RUN"; fi
rm -rf "$NEW" "$OLD"
mkdir -p "$DATA" "$LOGS" "$NEW" "$OLD"
copy "$SRC" "$NEW/app" --exclude /data/ --exclude /bin/plop-keyhelper --exclude __pycache__/
"$PY" -m compileall -q -j 0 -x '/(bundle|tests)/' -s "$NEW/app" -p "$APP" "$NEW/app" >/dev/null 2>&1 || true   # 처음 켤 때 기다리지 않게 미리
if [ -n "$RT" ]; then   # 쓰던 것과 같으면 그대로 둔다(켜 둔 권한도, 돌고 있는 것도 건드리지 않게)
  /usr/bin/cmp -s "$RT/Contents/MacOS/plop" "$KEEP" && /usr/bin/codesign --verify --strict "$RUN" 2>/dev/null || copy "$RT" "$NEW/plop.app"
fi

# 4. 쓰던 plop 을 끄고, 자료를 통째로 백업한 뒤 바꿔 끼운다
CHANGING=1
if [ -f "$PLIST" ]; then cp "$PLIST" "$OLD/server.plist"; fi
off
if ls "$DATA"/*.db >/dev/null 2>&1; then
  mark step backup
  PLOP_DATA="$DATA" "$PY" "$NEW/app/backup.py" --why "새 판으로 바꾸기 전" 2>/dev/null | sed 's/^/  /' || true
fi
for d in app plop.app; do
  [ -d "$NEW/$d" ] || continue
  if [ -d "$ROOT/$d" ]; then mv "$ROOT/$d" "$OLD/$d"; fi
  mv "$NEW/$d" "$ROOT/$d"
done
if [ -d "$OLD/app/data" ]; then mv "$OLD/app/data" "$APP/data"; fi
msg "  파일을 넣었어요." "  Files are in place."

# 5. 처음 설정 (있으면 그대로)
CONF="$("$PY" "$APP/tools/install/first_config.py" --data "$DATA" --work "$WORK" --label "$LABEL")" || stop config "처음 설정을 만들지 못했어요." "Couldn't create the initial settings."
conf() { printf '%s' "$CONF" | "$PY" -c 'import json,sys; v=json.load(sys.stdin)[sys.argv[1]]; print(", ".join({"claude":"Claude","codex":"Codex","gemini":"Gemini"}.get(x,x) for x in v) if isinstance(v,list) else v)' "$1"; }
TOOLPATH="$(conf tool_path)"; ENGINES="$(conf engines)"
if [ -n "$ENGINES" ]; then msg "  AI 를 찾았어요: $ENGINES" "  Found your AI: $ENGINES"; fi

# 6. 키 보관소 도우미 (이 Mac 의 plop 서버만 부를 수 있게 이 자리에서 만듦)
PRE="$SRC/bin/plop-keyhelper"   # 나눠 주는 판에 서명돼 들어 있는 도우미(이 설치 자리용)면 그대로 씀
mkdir -p "$APP/bin"
if [ -x "$PRE" ] && /usr/bin/codesign --verify --strict "$PRE" >/dev/null 2>&1 && [ "$("$PRE" version 2>/dev/null | cut -f2)" = "$APP" ]; then
  cp -p "$PRE" "$APP/bin/plop-keyhelper"
elif ! bash "$APP/tools/keyhelper/build.sh" --plop "$APP" --python "$KEEP" >"$LOGS/keyhelper-build.log" 2>&1; then
  msg "  키 보관소는 아직 못 써요. 나머지는 그대로 쓸 수 있어요." "  The key vault isn't available yet. Everything else works."
fi

# 7. 늘 켜 두기 등록
mark step start
RUN_LANG="en_US.UTF-8"
[ "$IS_KO" -eq 1 ] && RUN_LANG="ko_KR.UTF-8"
LABEL="$LABEL" PY="$KEEP" APP="$APP" DATA="$DATA" LOGS="$LOGS" PORT="$PORT" TOOLPATH="$TOOLPATH" PLIST="$PLIST" RUN_LANG="$RUN_LANG" "$PY" - <<'EOF'
import os, plistlib, sys
e = os.environ
sys.path.insert(0, e["APP"])
import oldnames   # names-1222
try:
    with open(e["PLIST"], "rb") as f:
        before = plistlib.load(f).get("EnvironmentVariables") or {}
except Exception:
    before = {}
pl = {
    "Label": e["LABEL"],
    "ProgramArguments": [e["PY"], "-s", os.path.join(e["APP"], "server.py")],
    "AssociatedBundleIdentifiers": ["app.sungdong.hub.mac", "app.plop.mac", "app.plop.setup", "app.plop.server"],   # 시스템 설정의 백그라운드 목록에 plop.app 과 한 묶음으로 보이게
    "WorkingDirectory": e["APP"],
    "EnvironmentVariables": {"PATH": e["TOOLPATH"], "PLOP_DATA": e["DATA"], "PLOP_SERVER_PORT": e["PORT"],
                             "PYTHONIOENCODING": "utf-8", "LANG": e["RUN_LANG"]},
    "RunAtLoad": True,
    "KeepAlive": True,
    "ThrottleInterval": 10,
    "ProcessType": "Interactive",   # 12-24 적지 않으면 macOS 가 plop 과 plop 이 부른 AI 를 낮은 우선순위로 돌려, Mac 이 바쁘면 첫 화면이 9초 넘게 안 떴다(같은 때 보통 우선순위는 0.03초)
    "StandardOutPath": os.path.join(e["LOGS"], "server.log"),
    "StandardErrorPath": os.path.join(e["LOGS"], "server.log"),
}
for name, val in (("DATA", e["DATA"]), ("PORT", e["PORT"])):   # 먼저 깔린 plop 이면 앞 판이 읽던 이름도 남긴다: 되돌렸을 때 앞 판이 제 자료를 찾는다
    if oldnames.OLD_ENV + name in before:
        pl["EnvironmentVariables"][oldnames.OLD_ENV + name] = val
tmp = e["PLIST"] + ".tmp"
with open(tmp, "wb") as f:
    plistlib.dump(pl, f)
os.replace(tmp, e["PLIST"])
EOF
rm -f "$DATA/port"
on || stop register "시스템 설정 > 일반 > 로그인 항목 및 확장 프로그램에서 plop 이 꺼져 있으면 켜 주세요." "If plop is turned off in System Settings > General > Login Items & Extensions, turn it on."

# 8. 켜질 때까지. 처음 켜는 바쁜 Mac 은 오래 걸리니 서버가 살아 있는 동안은 기다리고, 켜지다 끝나 버리면 바로 멈춘다
UP=""; DOWN=0
for _ in $(seq 1 360); do
  if [ -s "$DATA/port" ] && /usr/bin/curl -fsS -m 5 -o /dev/null "http://127.0.0.1:$(cat "$DATA/port")/health" 2>/dev/null; then UP=1; break; fi
  case "$(/bin/launchctl print "$JOB" 2>/dev/null)" in
    *"state = running"*|*"last exit code = (never exited)"*) DOWN=0 ;;
    *) DOWN=$((DOWN+1)) ;;
  esac
  [ "$DOWN" -lt 6 ] || break
  sleep 0.5
done
[ -n "$UP" ] || { /usr/bin/tail -n 15 "$LOGS/server.log" 2>/dev/null || true; stop start "plop 이 켜지지 않았어요." "plop didn't start."; }
P="$(cat "$DATA/port")"
if [ -f "$OLD/server.plist" ]; then   # 나중에 '앞 판으로' 를 누르면 등록 파일도 그 판의 것으로 돌아가게 남긴다(selfupdate.undo)
  WAS="$(/usr/bin/plutil -extract version raw -o - "$OLD/app/release.json" 2>/dev/null || sed -n 's/^VERSION = "\([^"]*\)".*/\1/p' "$OLD/app/server.py" 2>/dev/null)" || WAS=""
  if [ -n "$WAS" ] && [ -f "$DATA/updates/app-$WAS.tgz" ]; then cp "$OLD/server.plist" "$DATA/updates/server-$WAS.plist"; fi
fi
CHANGING=""
msg "  plop 을 켰어요." "  plop is running."

# 9. 이미 쓰던 앱(plop.app)도 새 판으로. 다른 자리(PLOP_ROOT)에 깐 plop 은 응용 프로그램의 앱을 건드리지 않는다(firstuse-1222)
if [ "$ROOT" = "$HOME/Library/Application Support/plop" ] || [ -n "${PLOP_APPS:-}" ]; then
  mark step app
  TEAM="$(/usr/bin/plutil -extract team raw -o - "$APP/release.json" 2>/dev/null || true)"
  PLOP_KO="$IS_KO" "$PY" "$APP/tools/install/mac_app.py" --src "$HERE/mac/plop.app" --setup "$HERE/../.." --keep "$DATA/updates" --team "$TEAM" || true
fi
mark "done $P"
msg "다 됐어요. 이 Mac 을 다시 켜도 plop 은 저절로 켜져요." "All done. plop starts by itself when you log in."
if [ -z "${PLOP_NO_OPEN:-}" ]; then /usr/bin/open "http://127.0.0.1:$P" || true; fi
