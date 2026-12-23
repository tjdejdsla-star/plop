#!/bin/bash
# plop 지우기 — 늘 켜 두기를 끄고 plop 을 휴지통으로 옮깁니다. 작업 폴더(~/plop)의 결과물은 남겨 둡니다.
# 설정·기록·맡긴 키도 지울지는 물어봅니다. 같은 값: PLOP_ROOT PLOP_LABEL PLOP_AGENTS PLOP_YES=1(모두 예)
#   PLOP_KEEP_APP=<앱 자리>: 이 스크립트를 돌리고 있는 앱. 끄지도 옮기지도 않는다(창을 닫을 때 스스로 치운다)
#   PLOP_APPS=<폴더>: Mac 앱을 찾을 폴더(시험용, install.command 와 같은 값)
set -uo pipefail
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
PLIST="$AGENTS/$LABEL.plist"
PY="$ROOT/plop.app/Contents/MacOS/plop"   # 없으면(인텔 Mac, 앞 판) Apple 명령어 도구의 파이썬
[ -x "$PY" ] || PY=/usr/bin/python3

IS_KO=0
SYS_LANG="${PLOP_LANG:-$(/usr/bin/defaults read -g AppleLanguages 2>/dev/null | /usr/bin/head -n 2 | /usr/bin/tr -d ' \n\"()' || echo "${LANG:-en}")}"
case "$SYS_LANG" in *ko*|*KO*) IS_KO=1 ;; esac
msg() { if [ "$IS_KO" -eq 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }
say() { printf '%s\n' "$*"; }
ask() {
  [ -n "${PLOP_YES:-}" ] && return 0
  if [ "$IS_KO" -eq 1 ]; then printf '%s [y/N] ' "$1"; else printf '%s [y/N] ' "$2"; fi
  read -r a
  [ "$a" = "y" ] || [ "$a" = "Y" ]
}
want() { local v="${!1:-}"; [ -n "$v" ] && { [ "$v" = "1" ]; return; }; ask "$2" "$3"; }   # 설치 앱이 미리 물어 둔 답(PLOP_DEL_DATA·PLOP_DEL_KEYS)이 있으면 그것
LEFT=""
to_trash() {   # 바로 지우지 않고 휴지통으로(되살릴 수 있게)
  [ -e "$1" ] || return 0
  local name; name="$(basename "$1")-$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$HOME/.Trash" 2>/dev/null
  if mv "$1" "$HOME/.Trash/$name" 2>/dev/null || ask_trash "$1"; then msg "  휴지통으로: $1" "  Moved to Trash: $1"
  else LEFT=1; msg "  옮기지 못했어요: $1" "  Couldn't move to Trash: $1"; fi
}
ask_trash() {   # 휴지통 폴더에 바로 쓰는 것이 막힌 Mac 에서는 시스템에 부탁한다
  /usr/bin/osascript -l JavaScript - "$1" >/dev/null 2>&1 <<'JXA'
ObjC.import('Foundation');
function run(argv) {
  if (!$.NSFileManager.defaultManager.trashItemAtURLResultingItemURLError($.NSURL.fileURLWithPath(argv[0]), null, null)) throw new Error('휴지통');
}
JXA
}
quit_app() {   # 그 자리의 앱에 정상 종료를 부탁한다. 이름으로 찾으면 서버를 돌리는 plop.app 과 헷갈리고, 애플 이벤트로 부탁하면 '제어 허용' 창이 뜬다
  /usr/bin/osascript -l JavaScript - "$1" >/dev/null 2>&1 <<'JXA' || true
ObjC.import('AppKit');
function run(argv) {
  var all = $.NSWorkspace.sharedWorkspace.runningApplications;
  for (var i = 0; i < all.count; i++) {
    var app = all.objectAtIndex(i), url = app.bundleURL;
    if (!url.isNil() && url.path.js === argv[0]) app.terminate;
  }
}
JXA
}

msg "plop 을 지울게요." "Removing plop..."
/bin/launchctl bootout "gui/$(id -u)/$LABEL" >/dev/null 2>&1 && msg "  plop 을 껐어요." "  Stopped plop."
# plop 을 다시 켜도 이어 가도록 따로 돌던 AI 일도 멈춤
/usr/bin/pkill -f "$ROOT/data/run/" >/dev/null 2>&1 && msg "  돌던 AI 일을 멈췄어요." "  Stopped running AI tasks."
/usr/bin/pkill -f "$ROOT/app/" >/dev/null 2>&1
# purge1-1211: Claude·Codex 설정에 넣어 둔 'plop 으로 권한 묻기' 고리를 뺀다(plop 이 넣은 줄만, 나머지 설정은 그대로)
if [ -f "$ROOT/app/tools/ai_hook.py" ]; then
  for ai in claude codex; do
    "$PY" "$ROOT/app/tools/ai_hook.py" status "$ai" >/dev/null 2>&1 && \
      "$PY" "$ROOT/app/tools/ai_hook.py" uninstall "$ai" 2>/dev/null | sed 's/^/  /'
  done
fi
to_trash "$PLIST"
to_trash "$ROOT/app"
to_trash "$ROOT/plop.app"
to_trash "$ROOT/logs"
# 응용 프로그램 폴더에 복사해 둔 Mac 앱도 함께 정리. 다른 자리(PLOP_ROOT)에 깐 plop 을 지울 때는 두고 간다: 그 앱은 기본 자리 plop 의 것(firstuse-1222)
# 집(HOME)을 바꿔 돌리는 것은 시험이다. 그때 /Applications 를 보면 쓰고 있는 진짜 앱이 사라진다(appsafe-1223)
APPS=("/Applications/plop.app" "$HOME/Applications/plop.app")
if [ -n "${PLOP_APPS:-}" ]; then APPS=("$PLOP_APPS/plop.app")
elif [ "$ROOT" != "$HOME/Library/Application Support/plop" ] || [ "$HOME" != "$(eval echo "~$(id -un)")" ]; then APPS=(); fi
for app_path in ${APPS[@]+"${APPS[@]}"}; do
  if [ -d "$app_path" ] && [ "$app_path" != "${PLOP_KEEP_APP:-}" ]; then
    quit_app "$app_path"
    to_trash "$app_path"
  fi
done
if want PLOP_DEL_DATA "설정과 기록(대화·일 기록)도 지울까요?" "Also remove settings and history?"; then
  to_trash "$ROOT/data"
  # 일마다 쓰던 자리가 비었으면(자물쇠 파일만 남음) 함께 치운다. 하던 것이 남아 있으면 rmdir 가 그대로 둔다(firstuse-1222)
  rm -f "$ROOT/plop-일자리/.site.lock"
  rmdir "$ROOT/plop-일자리" 2>/dev/null
  rmdir "$ROOT" 2>/dev/null
else
  msg "  설정과 기록은 남겼어요: $ROOT/data (다시 설치하면 이어서 써요)" "  Kept settings and history at $ROOT/data (reinstalling resumes from here)."
fi
if want PLOP_DEL_KEYS "맡겨 둔 AI 키도 Mac 키체인에서 지울까요?" "Also remove stored AI keys from macOS Keychain?"; then
  n=0
  while /usr/bin/security delete-generic-password -s plop.keybox >/dev/null 2>&1; do n=$((n+1)); done
  msg "  키체인에서 키 ${n}개를 지웠어요." "  Removed ${n} key(s) from Keychain."
else
  msg "  키는 키체인에 남겼어요('키체인 접근' 앱에서 plop 으로 찾을 수 있어요)." "  Kept keys in Keychain (search for 'plop' in Keychain Access)."
fi
if [ -n "$LEFT" ]; then
  msg "plop 은 껐지만 옮기지 못한 것이 있어요. 다시 해 주세요." "plop is off, but some items couldn't be moved. Please try again."
  exit 1
fi
msg "다 됐어요. 작업 폴더(${PLOP_WORK:-~/plop})의 결과물은 그대로예요." "Done. Your work folder (${PLOP_WORK:-~/plop}) was left untouched."
