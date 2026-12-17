#!/bin/bash
# plop 지우기 — 늘 켜 두기를 끄고 plop 을 휴지통으로 옮깁니다. 작업 폴더(~/plop)의 결과물은 남겨 둡니다.
# 설정·기록·맡긴 키도 지울지는 물어봅니다. 같은 값: PLOP_ROOT PLOP_LABEL PLOP_AGENTS PLOP_YES=1(모두 예)
set -uo pipefail
LABEL="${PLOP_LABEL:-app.plop.server}"
ROOT="${PLOP_ROOT:-$HOME/Library/Application Support/plop}"
AGENTS="${PLOP_AGENTS:-$HOME/Library/LaunchAgents}"
PLIST="$AGENTS/$LABEL.plist"
say() { printf '%s\n' "$*"; }
ask() { [ -n "${PLOP_YES:-}" ] && return 0; printf '%s [y/N] ' "$1"; read -r a; [ "$a" = "y" ] || [ "$a" = "Y" ]; }
want() { local v="${!1:-}"; [ -n "$v" ] && { [ "$v" = "1" ]; return; }; ask "$2"; }   # 설치 앱이 미리 물어 둔 답(PLOP_DEL_DATA·PLOP_DEL_KEYS)이 있으면 그것
to_trash() {   # 바로 지우지 않고 휴지통으로(되살릴 수 있게)
  [ -e "$1" ] || return 0
  local name; name="$(basename "$1")-$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$HOME/.Trash" && mv "$1" "$HOME/.Trash/$name" && say "  휴지통으로: $1"
}

say "plop 을 지울게요."
/bin/launchctl bootout "gui/$(id -u)/$LABEL" >/dev/null 2>&1 && say "  plop 을 껐어요."
# plop 을 다시 켜도 이어 가도록 따로 돌던 AI 일도 멈춤
/usr/bin/pkill -f "$ROOT/data/run/" >/dev/null 2>&1 && say "  돌던 AI 일을 멈췄어요."
/usr/bin/pkill -f "$ROOT/app/" >/dev/null 2>&1
# purge1-1211: Claude·Codex 설정에 넣어 둔 'plop 으로 권한 묻기' 고리를 뺀다(plop 이 넣은 줄만, 나머지 설정은 그대로)
if [ -f "$ROOT/app/tools/ai_hook.py" ]; then
  for ai in claude codex; do
    /usr/bin/python3 "$ROOT/app/tools/ai_hook.py" status "$ai" >/dev/null 2>&1 && \
      /usr/bin/python3 "$ROOT/app/tools/ai_hook.py" uninstall "$ai" 2>/dev/null | sed 's/^/  /'
  done
fi
to_trash "$PLIST"
to_trash "$ROOT/app"
to_trash "$ROOT/logs"
if want PLOP_DEL_DATA "설정과 기록(대화·일 기록)도 지울까요?"; then
  to_trash "$ROOT/data"
  rmdir "$ROOT" 2>/dev/null
else
  say "  설정과 기록은 남겼어요: $ROOT/data (다시 설치하면 이어서 써요)"
fi
if want PLOP_DEL_KEYS "맡겨 둔 AI 키도 Mac 키체인에서 지울까요?"; then
  n=0
  while /usr/bin/security delete-generic-password -s plop.keybox >/dev/null 2>&1; do n=$((n+1)); done
  say "  키체인에서 키 ${n}개를 지웠어요."
else
  say "  키는 키체인에 남겼어요('키체인 접근' 앱에서 plop 으로 찾을 수 있어요)."
fi
say "다 됐어요. 작업 폴더(${PLOP_WORK:-~/plop})의 결과물은 그대로예요."
