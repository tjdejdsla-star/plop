#!/bin/bash
# plop 설치하기: 이 Mac 에 plop 을 넣고 늘 켜 둔다. 다시 돌리면 새 판으로 바꾼다(설정과 기록은 그대로).
# 설치 창(setup), Homebrew, plop 안의 업데이트(windows/core/src/update/mac.rs)가 모두 이 파일 하나로 깐다.
#   install.command        깔거나 새 판으로 바꾼다. 새 파일을 옆에 다 갖춘 뒤에야 쓰던 plop 을 끄고, 켜지지 않으면 앞 판으로 되돌린다
#   install.command undo   바로 앞 판으로 되돌린다(updates/before 에 통째로 남아 있는 것)
#
# 자리: plop.app(본체)과 app(스크립트와 판 번호)은 바꿀 때마다 갈고, 나머지(plop.db, config.json …)는 자료다.
# 1.18.0 까지의 자료는 data 폴더에 따로 있었다. 그것은 읽기만 하고 그대로 둔다. 그래서 앞 판으로 돌아가도 온전하다.
#
# 바꿀 수 있는 값(보통은 그대로): PLOP_ROOT(설치 자리) PLOP_PORT PLOP_LABEL PLOP_AGENTS PLOP_LANG PLOP_NO_OPEN=1
#   PLOP_APPS(앱을 찾을 폴더, 시험용) PLOP_BACKED=1(백업을 이미 했음)
#   PLOP_PROGRESS=1: 창이 읽을 줄도 찍기. "@plop step <이름>", "@plop fail <까닭>", "@plop done <포트>"
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd -P)"
cd /                                   # 바뀔 폴더 안에서 불려도 되게
unset PLOP_INSIDE                      # 1.18.0 까지의 plop 은 제가 부르는 것마다 "맡긴 일"이라는 표를 남긴다. 그대로면 본체가 옮겨 오기를 거절한다
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
APP="$ROOT/app"; RUN="$ROOT/plop.app"; LOGS="$ROOT/logs"; UPDATES="$ROOT/updates"
NEW="$ROOT/.new"; OLD="$ROOT/.old"     # 갖춰 놓는 자리, 바꾸는 동안 앞 판을 두는 자리
BEFORE="$UPDATES/before"               # 되돌아갈 앞 판
PLIST="$AGENTS/$LABEL.plist"
JOB="gui/$(id -u)/$LABEL"
BIN="Contents/MacOS/plop"

# 한국어 Mac 이 아니면 영어로
IS_KO=0
SYS_LANG="${PLOP_LANG:-$(/usr/bin/defaults read -g AppleLanguages 2>/dev/null | /usr/bin/head -n 2 | /usr/bin/tr -d ' \n\"()' || echo "${LANG:-en}")}"
case "$SYS_LANG" in *ko*|*KO*) IS_KO=1 ;; esac
msg() { if [ "$IS_KO" -eq 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }
mark() { [ -z "${PLOP_PROGRESS:-}" ] || printf '@plop %s\n' "$*"; }
stop() {   # 까닭 이름, 한국어, 영어
  mark "fail $1"
  msg "멈췄어요. $2" "Stopped. $3"
  exit 1
}
copy() {
  local err
  err="$(/usr/bin/ditto "$1" "$2" 2>&1)" && return 0
  case "$err" in
    *"No space left"*) stop space "저장 공간이 모자라요. 조금 비운 뒤 다시 해 주세요." "There isn't enough storage. Free up some space and try again." ;;
  esac
  printf '%s\n' "$err" | /usr/bin/tail -n 5
  stop copy "파일을 넣지 못했어요." "Couldn't copy the files."
}
fact() { /usr/bin/plutil -extract "$2" raw -o - "$1" 2>/dev/null; }

# ---------------------------------------------------------------- 켜고 끄기
off() {   # 정말 내려갈 때까지 기다린다. 덜 내려갔을 때 다시 올리면 launchd 가 거절한다
  /bin/launchctl bootout "$JOB" >/dev/null 2>&1 || true
  for _ in $(seq 1 100); do /bin/launchctl print "$JOB" >/dev/null 2>&1 || return 0; sleep 0.25; done
}
on() { /bin/launchctl bootstrap "gui/$(id -u)" "$PLIST"; }
set_env() {   # 등록 파일의 환경에서. 1.17.1 까지는 이름의 앞말이 달랐다
  local k v
  for k in "PLOP_$2" "HU""B_$2"; do v="$(fact "$1" "EnvironmentVariables.$k")" && { printf '%s' "$v"; return 0; }; done
  return 0
}
is_python() { [ -f "$1/server.py" ]; }   # 1.18.0 까지의 plop
heard() { [ -s "$1/port" ] && /usr/bin/curl -fsS -m 5 -o /dev/null "http://127.0.0.1:$(cat "$1/port")/health" 2>/dev/null; }
up() {   # 자료 폴더의 port 에 적힌 자리에서 답할 때까지. 살아 있는 동안은 기다리고, 켜지다 끝나 버리면 바로 멈춘다
  local down=0
  for _ in $(seq 1 360); do
    heard "$1" && return 0
    case "$(/bin/launchctl print "$JOB" 2>/dev/null)" in
      *"state = running"*|*"last exit code = (never exited)"*) down=0 ;;
      *) down=$((down+1)) ;;
    esac
    [ "$down" -lt 6 ] || break
    sleep 0.5
  done
  return 1
}

# ---------------------------------------------------------------- 어긋나면 쓰던 것을 제자리로
CHANGING=""
finish() {
  local rc=$?
  trap - EXIT
  set +e
  if [ "$rc" -ne 0 ] && [ -n "$CHANGING" ]; then
    off
    for d in app plop.app; do
      if [ -d "$OLD/$d" ]; then rm -rf "${ROOT:?}/$d"; mv "$OLD/$d" "$ROOT/$d"
      elif [ -z "$KNEW" ]; then rm -rf "${ROOT:?}/$d"; fi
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
KNEW=""                                # 깔린 plop 이 있었나
if [ -d "$RUN" ] || [ -d "$APP" ]; then KNEW=1; fi
recover() {   # 지난번에 바꾸다 Mac 이 꺼졌으면 앞 판부터 제자리로
  for d in app plop.app; do if [ -d "$OLD/$d" ] && [ ! -d "$ROOT/$d" ]; then mv "$OLD/$d" "$ROOT/$d"; KNEW=1; fi; done
}
swap() {   # $1 에 갖춘 것을 제자리에, 쓰던 것은 $OLD 에
  for d in app plop.app; do
    if [ -d "$ROOT/$d" ]; then mv "$ROOT/$d" "$OLD/$d"; fi
    if [ -d "$1/$d" ]; then mv "$1/$d" "$ROOT/$d"; fi
  done
}

# ---------------------------------------------------------------- plop 의 앱(응용 프로그램 폴더)
MINE="app.sungdong.hub.mac app.plop.mac"   # plop 의 Mac 앱이 쓰는 묶음 이름들
SETUP=app.plop.setup                       # 받은 디스크 이미지 속의 plop.app. Mac 앱이 돌지 않는 Mac 에서는 이것이 그대로 앱이다
TEAM=""                                    # 새 앱을 서명했어야 할 팀. 되돌릴 때는 비워 둔다: 이 Mac 에서 쓰던 앱을 제자리에 놓을 뿐이다
RELEASED=100000000000                      # 공개한 앱의 판 번호는 지은 때(202612211436)다. 이보다 작으면 직접 지은 앱
id_of() { fact "$1/Contents/Info.plist" CFBundleIdentifier; }
build_of() { fact "$1/Contents/Info.plist" CFBundleVersion; }
known() { case " $MINE $2 " in *" $(id_of "$1") "*) return 0 ;; esac; return 1; }
lower() { /usr/bin/awk -v a="$1" -v b="$2" 'BEGIN { split(a, x, "."); split(b, y, "."); for (i = 1; i <= 4; i++) if (x[i] + 0 != y[i] + 0) exit !(x[i] + 0 < y[i] + 0); exit 1 }'; }
places() { if [ -n "${PLOP_APPS:-}" ]; then echo "$PLOP_APPS"; else echo /Applications; echo "$HOME/Applications"; fi; }
the_app() {
  local p
  while read -r p; do if [ -d "$p/plop.app" ] && [ ! -L "$p/plop.app" ] && known "$p/plop.app" $SETUP; then echo "$p/plop.app"; return 0; fi; done < <(places)
  return 1
}
signed() {   # 서명이 온전하고 같은 팀인가. 말을 다 받아 두고 찾는다: 바로 이으면 grep 이 먼저 끝나 codesign 이 끊기고, 맞는 서명도 틀렸다고 나온다
  local said
  [ -n "$TEAM" ] && /usr/bin/codesign --verify --deep --strict "$1" 2>/dev/null && said="$(/usr/bin/codesign -dv --verbose=2 "$1" 2>&1)" &&
    /usr/bin/grep -qx "TeamIdentifier=$TEAM" <<<"$said"
}
runs_here() { local low; low="$(fact "$1/Contents/Info.plist" LSMinimumSystemVersion)" || return 0; ! lower "$(/usr/bin/sw_vers -productVersion)" "$low"; }
speaks() {   # 쓰는 말로 된 화면이 있나. 처음 여는 창에서 고른 말이 있으면 그것으로 본다
  local lang
  lang="$(/usr/bin/defaults read $SETUP AppleLanguages 2>/dev/null | /usr/bin/grep -oE '[a-z]{2}' | /usr/bin/head -n 1)" || true
  if [ -z "$lang" ]; then lang=en; [ "$IS_KO" -eq 0 ] || lang=ko; fi
  case "$(fact "$1/Contents/Info.plist" CFBundleDevelopmentRegion)" in "$lang"*) return 0 ;; esac
  [ -d "$1/Contents/Resources/$lang.lproj" ]
}
opened() {   # 그 자리의 앱이 몇 개 켜져 있나. quit 이면 정상 종료를 부탁한다. 애플 이벤트를 보내지 않아 허용을 묻는 창이 뜨지 않는다
  /usr/bin/osascript -l JavaScript - "$1" "${2:-}" 2>/dev/null <<'JXA' || echo 1
ObjC.import('AppKit');
function run(argv) {
  var want = $(argv[0]).stringByResolvingSymlinksInPath.js, all = $.NSWorkspace.sharedWorkspace.runningApplications, n = 0;
  for (var i = 0; i < all.count; i++) {
    var app = all.objectAtIndex(i), url = app.bundleURL;
    if (!url.isNil() && url.path.stringByResolvingSymlinksInPath.js === want) { n++; if (argv[1] === 'quit') app.terminate; }
  }
  return String(n);
}
JXA
}
exchange() {   # 새 앱, 앱 자리, 옛 앱을 남길 자리
  local folder new old was
  folder="$(dirname "$2")"; new="$folder/.plop-new-$$.app"; old="$folder/.plop-old-$$.app"
  [ -w "$folder" ] || { msg "  $folder 폴더에 쓸 수 없어서 앱은 그대로 뒀어요." "  Can't write to $folder, so the app was left as is."; return 1; }
  /usr/bin/ditto "$1" "$new" 2>/dev/null && { [ -z "$TEAM" ] || signed "$new"; } || { rm -rf "$new"; msg "  앱은 바꾸지 못했어요." "  Couldn't update the app."; return 1; }
  was="$(opened "$2")"
  if [ "$was" != 0 ]; then
    opened "$2" quit >/dev/null
    for _ in $(seq 1 40); do [ "$(opened "$2")" != 0 ] || break; sleep 0.5; done
    if [ "$(opened "$2")" != 0 ]; then rm -rf "$new"; msg "  plop 앱이 켜져 있어서 앱은 다음에 바꿔요." "  The plop app is still open, so it will be updated next time."; return 1; fi
  fi
  mv "$2" "$old" 2>/dev/null || { rm -rf "$new"; msg "  앱은 바꾸지 못했어요." "  Couldn't update the app."; return 1; }
  mv "$new" "$2" || { mv "$old" "$2"; rm -rf "$new"; return 1; }
  mkdir -p "$3" && rm -rf "$3/plop.app" && mv "$old" "$3/plop.app" || rm -rf "$old"
  [ "$was" = 0 ] || /usr/bin/open -g "$2" || true
}
update_app() {   # 앱을 쓰는 사람만. 없는 사람에게 새로 깔지 않고, 직접 지은 앱은 덮지 않는다
  local at src="$HERE/mac/plop.app" from to
  rm -rf "$UPDATES/mac-app"
  at="$(the_app)" || return 0
  [ "$at" != "$(cd "$HERE/../.." && pwd -P)" ] || return 0   # 지금 이 설치를 돌리는 앱. 끝나면 스스로 자리를 내준다
  if [ "$(id_of "$at")" = $SETUP ]; then
    if [ ! -d "$src" ] || ! runs_here "$src" || ! speaks "$src"; then
      src="$(cd "$HERE/../.." && pwd -P)"
      [ "$(id_of "$src")" = $SETUP ] && lower "$(build_of "$at")" "$(build_of "$src")" || return 0
    fi
  else
    [ -d "$src" ] && known "$src" "" && [ "$(build_of "$at" | cut -d. -f1)" -ge $RELEASED ] 2>/dev/null || return 0
    lower "$(build_of "$at")" "$(build_of "$src")" || return 0
    runs_here "$src" || { msg "  새 plop 앱은 더 새 macOS 가 필요해서 앱은 그대로 뒀어요." "  The new plop app needs a newer macOS, so the app was left as is."; return 0; }
  fi
  signed "$src" || { msg "  새 앱의 서명을 확인하지 못해 앱은 그대로 뒀어요." "  Couldn't verify the new app's signature, so the app was left as is."; return 0; }
  from="$(build_of "$at")"; to="$(build_of "$src")"
  exchange "$src" "$at" "$UPDATES/mac-app" || return 0
  printf '%s' "$at" > "$UPDATES/mac-app/path"; printf '%s' "$to" > "$UPDATES/mac-app/to"
  msg "  앱도 새 판으로 바꿨어요($from → $to)." "  Updated the app too ($from → $to)."
}
restore_app() {   # 함께 바꾼 앱도 되돌린다. 그 뒤 사람이 앱을 지웠거나 다른 판을 넣었으면 두고 간다
  local kept="$UPDATES/mac-app" at
  at="$(cat "$kept/path" 2>/dev/null)" && [ -d "$kept/plop.app" ] && [ -d "$at" ] && [ "$(build_of "$at")" = "$(cat "$kept/to")" ] || return 0
  exchange "$kept/plop.app" "$at" "$UPDATES/mac-app-undone" && rm -rf "$kept" "$UPDATES/mac-app-undone" &&
    msg "  앱도 앞 판으로 되돌렸어요." "  Restored the previous app too."
}

# ---------------------------------------------------------------- 되돌리기
undo() {
  local was gone data db ai d one
  was="$(cat "$BEFORE/version" 2>/dev/null)" && [ -f "$BEFORE/server.plist" ] && [ -d "$BEFORE/app" ] || stop undo "되돌릴 앞 판이 없어요." "There's no previous version to go back to."
  msg "plop $was 으로 되돌릴게요." "Going back to plop $was."
  gone="$(fact "$APP/release.json" version)" || gone=""
  data="$(set_env "$BEFORE/server.plist" DATA)"; [ -n "$data" ] || data="$ROOT/data"
  recover; rm -rf "$NEW" "$OLD"; mkdir -p "$OLD"
  trap finish EXIT
  CHANGING=1
  cp "$PLIST" "$OLD/server.plist" 2>/dev/null || true
  off
  ai=""
  if is_python "$BEFORE/app"; then
    ai="$("$RUN/$BIN" hook off 2>/dev/null)" || ai=""     # 터미널의 AI 에 건 고리는 판마다 부르는 말이 다르다
    db="$data/plop.db"                                    # 되돌린 판이 밤에 저절로 다시 올라오지 않게
    if [ -n "$gone" ] && [ -f "$db" ]; then /usr/bin/sqlite3 "$db" "INSERT OR REPLACE INTO kv(k, v) VALUES ('selfupdate:auto_tried', '\"$gone\"')" 2>/dev/null || true; fi
  fi
  mkdir -p "$NEW"
  for d in app plop.app; do [ ! -d "$BEFORE/$d" ] || copy "$BEFORE/$d" "$NEW/$d"; done
  swap "$NEW"
  cp "$BEFORE/server.plist" "$PLIST"
  rm -f "$data/port"
  on || stop register "시스템 설정 > 일반 > 로그인 항목 및 확장 프로그램에서 plop 이 꺼져 있으면 켜 주세요." "If plop is turned off in System Settings > General > Login Items & Extensions, turn it on."
  up "$data" || stop start "앞 판이 켜지지 않았어요." "The previous version didn't start."
  CHANGING=""
  for one in $ai; do "$(fact "$PLIST" ProgramArguments.0)" "$APP/tools/ai_hook.py" install "$one" >/dev/null 2>&1 || true; done
  rm -rf "$BEFORE"
  restore_app || true
  mark "done $(cat "$data/port")"
  msg "plop $was 으로 되돌렸어요." "plop $was is back."
}

mkdir -p "$ROOT"
trap 'exit 130' INT
trap 'exit 143' TERM HUP
if [ "${1:-}" = undo ]; then undo; exit 0; fi

# ---------------------------------------------------------------- 깔기
trap finish EXIT
if [ -f "$PLIST" ]; then msg "plop 을 새 판으로 바꿀게요." "Updating plop."; else msg "plop 을 설치할게요." "Installing plop."; fi
mark step files
TEAM="$(fact "$HERE/app/release.json" team)" || TEAM=""
"$HERE/plop.app/$BIN" version >/dev/null 2>&1 || stop mac "이 Mac 에서는 plop 이 돌지 않아요. macOS 13 이상이 필요해요." "plop doesn't run on this Mac. It needs macOS 13 or later."

# 1. 늘 켜 두기 폴더에 쓸 수 있는지. 다른 앱이 관리자 권한으로 만들어 주인이 root 인 Mac 이 있다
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

# 2. 새 판을 옆에 갖춘다. 쓰던 plop 은 아직 켜져 있다
recover
rm -rf "$NEW" "$OLD"
mkdir -p "$LOGS" "$UPDATES" "$NEW/app" "$OLD"
copy "$HERE/plop.app" "$NEW/plop.app"
for f in install.command uninstall.command app/release.json; do cp "$HERE/$f" "$NEW/app/" || stop copy "파일을 넣지 못했어요." "Couldn't copy the files."; done

# 3. 1.18.0 까지의 자료가 있으면 어디 있나
WAS_DATA=""; WAS_PORT=""; WAS_PATH=""
if [ -f "$PLIST" ]; then
  WAS_DATA="$(set_env "$PLIST" DATA)"; WAS_PORT="$(set_env "$PLIST" SERVER_PORT)"; WAS_PATH="$(fact "$PLIST" EnvironmentVariables.PATH)" || WAS_PATH=""
  cp "$PLIST" "$OLD/server.plist"
fi
if [ -z "$WAS_DATA" ] || [ "$WAS_DATA" = "$ROOT" ]; then WAS_DATA="$ROOT/data"; fi
BRING=""
if [ -n "$(/usr/bin/find "$WAS_DATA" -maxdepth 1 -name '*.db' -size +0 2>/dev/null)" ]; then
  if is_python "$APP" || [ ! -s "$ROOT/plop.db" ]; then BRING=1; fi
fi

# 4. 백업하고, 끄고, 바꿔 끼운다
if [ -z "${PLOP_BACKED:-}" ] && [ -s "$ROOT/plop.db" ] && ! is_python "$APP" && heard "$ROOT"; then
  mark step backup
  U="http://127.0.0.1:$(cat "$ROOT/port")"
  /usr/bin/curl -fsS -m 300 -o /dev/null -H 'Content-Type: application/json' -H "Origin: $U" -d '{"why":"새 판으로 바꾸기 전"}' "$U/backup" 2>/dev/null || true
fi
CHANGING=1
off
/usr/bin/pkill -f "$ROOT/data/run/" >/dev/null 2>&1 || true   # 1.18.0 까지는 다시 켜도 이어 가도록 AI 를 따로 띄워 두었다
if [ -n "$BRING" ]; then
  mark step backup
  msg "  설정과 기록을 옮기고 있어요." "  Moving your settings and history."
  set -- "$WAS_DATA" --instead
  if [ -s "$ROOT/plop.db" ]; then set -- "$@" --over; fi       # 되돌아갔다가 다시 올라오는 길. 그때 것은 backups 에 따로 남는다
  if ! PLOP_DATA="$ROOT" "$NEW/plop.app/$BIN" import "$@" > "$LOGS/import.log" 2>&1; then
    /usr/bin/tail -n 5 "$LOGS/import.log"
    stop import "쓰던 기록을 옮기지 못했어요." "Couldn't move your history."
  fi
fi
swap "$NEW"
msg "  파일을 넣었어요." "  Files are in place."

# 5. 늘 켜 두기 등록
mark step start
tool_path() {   # AI 도구가 보이는 PATH. 앞 판의 것을 이어받고, nvm 처럼 판마다 자리가 다른 것은 가장 새 것 하나
  local d out=""
  {
    printf '%s' "$WAS_PATH" | /usr/bin/tr ':' '\n'; echo
    printf '%s\n' "$HOME/.local/bin" "$HOME/.claude/local" /opt/homebrew/bin /usr/local/bin "$HOME/.npm-global/bin" "$HOME/.bun/bin" "$HOME/.volta/bin"
    /bin/ls -d "$HOME"/.nvm/versions/node/*/bin 2>/dev/null | /usr/bin/sort -V | /usr/bin/tail -n 1
    printf '%s\n' /usr/bin /bin /usr/sbin /sbin
  } | while read -r d; do
    case ":$out:" in *":$d:"*) continue ;; esac
    if [ -n "$d" ] && [ -d "$d" ]; then out="$out${out:+:}$d"; printf '%s%s' "${sep:-}" "$d"; sep=":"; fi
  done
}
agent() {
  local p="$1" n=0 one lang=en_US.UTF-8
  [ "$IS_KO" -eq 0 ] || lang=ko_KR.UTF-8
  put() { /usr/bin/plutil -insert "$1" "$2" "$3" "$p"; }
  /usr/bin/plutil -create xml1 "$p"
  put Label -string "$LABEL"
  /usr/bin/plutil -insert ProgramArguments -array "$p"
  put ProgramArguments.0 -string "$RUN/$BIN"
  /usr/bin/plutil -insert AssociatedBundleIdentifiers -array "$p"   # 시스템 설정의 백그라운드 목록에 앱과 한 묶음으로 보이게
  for one in $MINE $SETUP app.plop.server; do put "AssociatedBundleIdentifiers.$n" -string "$one"; n=$((n+1)); done
  put WorkingDirectory -string "$APP"                               # 설치 창이 여기서 판 번호를 읽는다(setup/Page.swift)
  /usr/bin/plutil -insert EnvironmentVariables -dictionary "$p"
  put EnvironmentVariables.PATH -string "$(tool_path)"
  put EnvironmentVariables.PLOP_DATA -string "$ROOT"
  put EnvironmentVariables.PLOP_SERVER_PORT -string "${PLOP_PORT:-${WAS_PORT:-8787}}"
  put EnvironmentVariables.LANG -string "$lang"
  put RunAtLoad -bool true
  put KeepAlive -bool true
  put ThrottleInterval -integer 10
  put ProcessType -string Interactive
  put StandardOutPath -string "$LOGS/server.log"
  put StandardErrorPath -string "$LOGS/server.log"
}
rm -f "$PLIST.tmp" "$ROOT/port"
agent "$PLIST.tmp" || { rm -f "$PLIST.tmp"; stop copy "등록 파일을 만들지 못했어요." "Couldn't write the startup file."; }
mv "$PLIST.tmp" "$PLIST"
on || stop register "시스템 설정 > 일반 > 로그인 항목 및 확장 프로그램에서 plop 이 꺼져 있으면 켜 주세요." "If plop is turned off in System Settings > General > Login Items & Extensions, turn it on."
up "$ROOT" || { /usr/bin/tail -n 15 "$LOGS/server.log" 2>/dev/null || true; stop start "plop 이 켜지지 않았어요." "plop didn't start."; }
CHANGING=""
msg "  plop 을 켰어요." "  plop is running."

# 6. 앞 판을 남긴다. 켜지는 것을 본 뒤라 여기부터는 어긋나도 새 판을 그대로 쓴다
keep_before() {
  local was
  [ -f "$OLD/server.plist" ] && [ -d "$OLD/app" ] || return 0
  was="$(fact "$OLD/app/release.json" version)" || was="$(/usr/bin/sed -n 's/^VERSION = "\([^"]*\)".*/\1/p' "$OLD/app/server.py" 2>/dev/null)"
  [ -n "$was" ] || return 0
  rm -rf "$BEFORE"; mv "$OLD" "$BEFORE" && printf '%s' "$was" > "$BEFORE/version"
}
keep_before || true
"$RUN/$BIN" hook renew >/dev/null 2>&1 || true   # 터미널의 AI 에 건 고리가 있으면 새 본체를 부르게

# 7. 쓰던 앱도 새 판으로. 다른 자리(PLOP_ROOT)에 깐 plop 은 응용 프로그램의 앱을 건드리지 않는다
if [ "$ROOT" = "$HOME/Library/Application Support/plop" ] || [ -n "${PLOP_APPS:-}" ]; then
  mark step app
  update_app || true
fi
P="$(cat "$ROOT/port")"
mark "done $P"
msg "다 됐어요. 이 Mac 을 다시 켜도 plop 은 저절로 켜져요." "All done. plop starts by itself when you log in."
if [ -z "${PLOP_NO_OPEN:-}" ]; then /usr/bin/open "http://127.0.0.1:$P" || true; fi
