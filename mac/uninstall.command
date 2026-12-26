#!/bin/bash
# plop 지우기: 늘 켜 두기를 끄고 plop 을 휴지통으로 옮긴다. 작업 폴더(~/plop)의 결과물은 남겨 둔다.
# 설정·기록·맡긴 키도 지울지는 물어본다. 미리 정해 둔 답: PLOP_DEL_DATA=1/0 PLOP_DEL_KEYS=1/0 PLOP_YES=1(모두 예)
#   PLOP_KEEP_APP=<앱 자리>: 이 스크립트를 돌리는 앱. 끄지도 옮기지도 않는다(창을 닫을 때 스스로 치운다)
#   PLOP_ROOT PLOP_LABEL PLOP_AGENTS PLOP_APPS: install.command 와 같은 값
set -uo pipefail
cd /
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
JOB="gui/$(id -u)/$LABEL"
CORE="$ROOT/plop.app/Contents/MacOS/plop"

IS_KO=0
SYS_LANG="${PLOP_LANG:-$(/usr/bin/defaults read -g AppleLanguages 2>/dev/null | /usr/bin/head -n 2 | /usr/bin/tr -d ' \n\"()' || echo "${LANG:-en}")}"
case "$SYS_LANG" in *ko*|*KO*) IS_KO=1 ;; esac
msg() { if [ "$IS_KO" -eq 1 ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }
want() {   # 답을 적어 둔 값의 이름, 한국어, 영어
  local v="${!1:-${PLOP_YES:-}}" a=""
  if [ -n "$v" ]; then [ "$v" = 1 ]; return; fi
  if [ "$IS_KO" -eq 1 ]; then printf '%s [y/N] ' "$2"; else printf '%s [y/N] ' "$3"; fi
  read -r a
  [ "$a" = y ] || [ "$a" = Y ]
}
LEFT=""
to_trash() {   # 바로 지우지 않고 휴지통으로(되살릴 수 있게)
  local name
  [ -e "$1" ] || return 0
  name="$(basename "$1")-$(date +%Y%m%d-%H%M%S)"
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
quit_app() {   # 그 자리의 앱에 정상 종료를 부탁한다. 이름으로 찾으면 본체와 헷갈리고, 애플 이벤트로 부탁하면 허용을 묻는 창이 뜬다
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
if /bin/launchctl bootout "$JOB" >/dev/null 2>&1; then
  for _ in $(seq 1 100); do /bin/launchctl print "$JOB" >/dev/null 2>&1 || break; sleep 0.25; done
  msg "  plop 을 껐어요." "  Stopped plop."
fi
"$CORE" hook off >/dev/null 2>&1   # Claude·Codex 의 설정에 건 고리를 푼다(plop 이 넣은 줄만)
if want PLOP_DEL_KEYS "맡겨 둔 AI 키도 Mac 키체인에서 지울까요?" "Also remove stored AI keys from macOS Keychain?"; then
  PLOP_DATA="$ROOT" "$CORE" forget-keys >/dev/null 2>&1
  while /usr/bin/security delete-generic-password -s plop.keybox >/dev/null 2>&1; do :; done   # 1.18.0 까지의 키
  msg "  키체인에서 키를 지웠어요." "  Removed the keys from Keychain."
else
  msg "  키는 키체인에 남겼어요('키체인 접근' 앱에서 plop 으로 찾을 수 있어요)." "  Kept keys in Keychain (search for 'plop' in Keychain Access)."
fi
to_trash "$AGENTS/$LABEL.plist"
if want PLOP_DEL_DATA "설정과 기록(대화·일 기록)도 지울까요?" "Also remove settings and history?"; then
  to_trash "$ROOT"
else
  for d in app plop.app logs updates; do to_trash "$ROOT/$d"; done
  msg "  설정과 기록은 남겼어요: $ROOT (다시 설치하면 이어서 써요)" "  Kept settings and history at $ROOT (reinstalling resumes from here)."
fi
# 집(HOME)을 바꿔 돌리는 것은 시험이다. 그때 /Applications 를 보면 쓰고 있는 진짜 앱이 사라진다
APPS=("/Applications/plop.app" "$HOME/Applications/plop.app")
if [ -n "${PLOP_APPS:-}" ]; then APPS=("$PLOP_APPS/plop.app")
elif [ "$ROOT" != "$HOME/Library/Application Support/plop" ] || [ "$HOME" != "$(eval echo "~$(id -un)")" ]; then APPS=(); fi
for app in ${APPS[@]+"${APPS[@]}"}; do
  if [ -d "$app" ] && [ "$app" != "${PLOP_KEEP_APP:-}" ]; then quit_app "$app"; to_trash "$app"; fi
done
[ "$ROOT" != "$HOME/Library/Application Support/plop" ] || to_trash "$HOME/Library/Logs/plop"
if [ -n "$LEFT" ]; then
  msg "plop 은 껐지만 옮기지 못한 것이 있어요. 다시 해 주세요." "plop is off, but some items couldn't be moved. Please try again."
  exit 1
fi
msg "다 됐어요. 작업 폴더(~/plop)의 결과물은 그대로예요." "Done. Your work folder (~/plop) was left untouched."
