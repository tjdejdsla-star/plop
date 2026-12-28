#!/bin/bash
# 깨끗한 Mac(GitHub 의 macOS)에서 진짜 디스크 이미지로 plop 을 처음 깔아 보고, 앞 판에서 올려 보고, 되돌리고, 지워 본다.
# 처음 깔기·올리기·지우기는 사람이 하는 대로 창의 단추를 눌러서(mac-window.py), 나머지는 스크립트로 한다.
# 자료 폴더와 등록 파일을 만들고 지우고 Apple 개발자 도구까지 치워 보므로 사람이 쓰는 Mac 에서는 돌지 않는다.
#   bash .github/scripts/mac-install.sh <plop-*.dmg> <앞 판 태그, 예: v1.18.0> [<다음 판 plop-*.dmg>]
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = "true" ] || { echo "GitHub 의 시험용 Mac 에서만 돌려요."; exit 1; }
DMG="$1"; OLD_TAG="$2"; NEXT="${3:-}"
ROOT="$HOME/Library/Application Support/plop"
PLIST="$HOME/Library/LaunchAgents/app.plop.server.plist"
JOB="gui/$(id -u)/app.plop.server"
RUN="$ROOT/plop.app/Contents/MacOS/plop"
APP=/Applications/plop.app
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${RUNNER_TEMP:-/tmp}/mac-install"
mkdir -p "$OUT"
export PLOP_NO_OPEN=1 PLOP_LANG=ko
WAS="hu""b"; WAS_ENV="HU""B_"   # 1.17.1 까지 쓰던 이름(server/oldnames.py)

N=0; BAD=0
ok() { N=$((N+1)); echo "  통과  $1"; }
no() { BAD=$((BAD+1)); echo "::error::$1"; echo "  실패  $1"; }
want() { local name="$1"; shift; if "$@" >/dev/null 2>&1; then ok "$name"; else no "$name"; fi; }
deny() { local name="$1"; shift; if "$@" >/dev/null 2>&1; then no "$name"; else ok "$name"; fi; }
must() { local was=$BAD; want "$@"; [ "$BAD" -eq "$was" ] || { tail -40 "$ROOT/logs/server.log" 2>/dev/null || true; exit 1; }; }   # 이것이 안 되면 뒤는 볼 것도 없다
url() { local d="$ROOT"; [ ! -f "$ROOT/app/server.py" ] || d="$ROOT/data"; echo "http://127.0.0.1:$(cat "$d/port")"; }   # 1.18.0 까지는 자료가 data 에 따로 있었다
get() { curl -fsS --max-time 30 "$(url)$1"; }
post() { curl -fsS --max-time 60 -H 'Content-Type: application/json' -H "Origin: $(url)" -H 'X-Plop-Settings: direct' -d "$2" "$(url)$1"; }
memo() { get /memos | grep "$1" >/dev/null; }
env_of() { /usr/bin/plutil -extract "EnvironmentVariables.$1" raw "$PLIST"; }
runs() { [ "$(/usr/bin/plutil -extract ProgramArguments.0 raw "$PLIST")" = "$1" ]; }
is_new() { [ ! -e "$ROOT/app/server.py" ] && [ "$("$RUN" version)" = "$1" ]; }
new_is_up() { is_new "$VERSION" && runs "$RUN" && get /health; }
old_is_up() { [ -e "$ROOT/app/server.py" ] && get /health; }
hooks() { cat "$HOME/.codex/hooks.json" 2>/dev/null; }
soon() { local end=$((SECONDS+90)); until "$@" >/dev/null 2>&1; do [ "$SECONDS" -lt "$end" ] || return 1; sleep 0.5; done; }
shot() { /usr/sbin/screencapture -x ${2:+"-R$2"} "$OUT/$1.png" || true; }
mount() { mkdir -p "$2"; /usr/bin/hdiutil attach -nobrowse -readonly -mountpoint "$2" "$1" >/dev/null; }
installer() { bash "$1/plop 설치.app/Contents/Resources/install.command"; }   # 1.17.1 까지의 plop 이 새 판을 받을 때 찾는 이름. 새 판에서는 plop.app 을 가리킨다
is_app() { [ "$(/usr/bin/plutil -extract CFBundleIdentifier raw "$APP/Contents/Info.plist")" = "$1" ]; }
allow() {   # 사람이 시스템 설정에서 켜는 일. 시험용 Mac 이라 권한 기록에 바로 적는다
  sudo /usr/bin/sqlite3 -cmd ".timeout 5000" "/Library/Application Support/com.apple.TCC/TCC.db" \
    "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('$1', 'app.plop.server', 0, 2, 4, 1, 0)"
}

# 창: 앱을 한국어로 열고, 글이 보이기를 기다리고, 단추를 마우스로 누른다
win() { "$PY" -I "$HERE/mac-window.py" "$@"; }
SEAT="$APP"; DISK=/Volumes/plop   # 앱을 여는 자리, 받은 파일을 열면 붙는 자리
open_app() { /usr/bin/open -n "$SEAT" --args ${1+"$@"} -AppleLanguages "(ko)" -AppleLocale ko_KR; soon app_pid; WIN="$(app_pid)"; }
app_pid() { pgrep -f "^$SEAT/Contents/MacOS/" | tail -1 | grep .; }
open_disk() { /usr/bin/open "$DMG"; soon test -d "$DISK"; sleep 4; }
disk_gone() { ! test -d "$DISK" && ! pgrep -f "^$DISK/"; }
app_gone() { ! app_pid; }
see() { win see "$WIN" "$1" "${2:-20}"; }
click() { win click "$WIN" "$1" "${2:-20}"; }
around() { local x y w h; IFS=, read -r x y w h <<< "$(win frame "$WIN")"; echo "$((x > 40 ? x-40 : 0)),$((y > 40 ? y-40 : 0)),$((w+80)),$((h+80))"; }
pic() {   # 창을 찍고, 빈 종이가 아니라 정말 그려져 보이는지 본다. GitHub 의 macOS 27 가상 Mac 에서는 Safari 도 빈 화면이라 거기서는 세지 않는다
  sleep "${2:-1}"; shot "$1" "$(around)"
  if [ "$MAJOR" = 27 ]; then win drawn "$WIN" 0 || true; else want "창이 그려져 보인다: $1" win drawn "$WIN"; fi
}
in_front() { win windows | grep '"layer": 0,' | head -1 | grep -q "\"pid\": $WIN,"; }
say_window() { win texts "$WIN" || true; win windows || true; }
app_is_mac() { pgrep -f "^$APP/Contents/MacOS/" >/dev/null && is_app app.sungdong.hub.mac; }
quit_app() { pkill -f "^$APP/Contents/MacOS/" || true; soon app_gone || true; }
tools_window() { pgrep -f "Install Command Line Developer Tools"; }
asker() { pgrep -f universalAccessAuthWarn | tail -1 | grep .; }   # macOS 가 손쉬운 사용과 화면 기록을 묻는 창
asks() { win windows | grep -q '"universalAccessAuthWarn"'; }
listed() { sudo /usr/bin/sqlite3 -cmd ".timeout 5000" "/Library/Application Support/com.apple.TCC/TCC.db" "select auth_value from access where service = '$1' and client = 'app.plop.server'" | grep .; }
answer() {   # 묻는 창이 뜨면 사람이 하는 대로 "시스템 설정 열기"를 누른다(시스템의 말은 영어)
  for _ in $(seq 1 12); do ! asks || break; sleep 0.5; done
  sleep 1; win windows | tee "$OUT/$1.txt"; shot "$1"
  if asks; then win click "$(asker)" "Open System Settings" 5 || win texts "$(asker)" || true; else echo "  (묻는 창 없음)"; fi
  sleep 4; win windows | tee "$OUT/$1-list.txt"; shot "$1-list"
  want "시스템 설정이 열려 있다: $1" pgrep -x "System Settings"
  deny "묻는 창이 뒤에 남지 않는다: $1" asks
  want "시스템 설정의 목록에 plop 이 올랐다: $1" listed "$2"
}

mount "$DMG" "$OUT/new"
NEW="$OUT/new/plop.app/Contents/Resources"
PY="$(python3 -c 'import os, sys; print(os.path.realpath(sys.executable))')"   # 창을 누르는 도구를 돌릴 파이썬. 개발자 도구를 치워도 남는 것이어야 한다
case "$PY" in *Xcode*|*CommandLineTools*|/usr/*|/opt/*) echo "따로 깐 파이썬이 있어야 해요: $PY"; exit 1 ;; esac
VERSION="$(/usr/bin/plutil -extract version raw -o - "$NEW/app/release.json")"
MAJOR="$(sw_vers -productVersion | cut -d. -f1)"
QUICK="$(sw_vers -productVersion | awk -F. '{print ($1 + $2 / 100 < 27.03)}')"   # 앱을 다루는 권한을 켜기 한 번으로 켤 수 있는 macOS (server/direct_mac.py 의 control)
echo "== 이 Mac"
sw_vers; win panes || true
echo "동작 줄이기: $(defaults read com.apple.universalaccess reduceMotion 2>&1 || true)"
defaults write com.apple.universalaccess reduceMotion -bool false || true   # 사람들이 쓰는 대로. 시험용 Mac 은 켜 둔 채로 온다
echo "== 설치 파일"
du -sh "$DMG" "$NEW/app" "$NEW/plop.app"; ls -laO "$OUT/new"
want "plop.app 의 서명이 온전하다" /usr/bin/codesign --verify --strict --deep "$OUT/new/plop.app"
want "서버를 돌리는 묶음의 서명이 온전하다" /usr/bin/codesign --verify --strict --deep "$NEW/plop.app"
want "앞 판이 찾는 이름이 plop.app 을 가리킨다" test "$(readlink "$OUT/new/plop 설치.app")" = plop.app
want "디스크 창에는 plop 하나만 보인다" test "$(ls "$OUT/new")" = "$(printf 'plop 설치.app\nplop.app')"   # 앞의 것은 숨긴 이름
want "본체가 제 번호를 안다" test "$("$NEW/plop.app/Contents/MacOS/plop" version)" = "$VERSION"
both() { local said; said="$(/usr/bin/file "$1")"; case "$said" in *x86_64*) case "$said" in *arm64*) return 0 ;; esac ;; esac; echo "$said"; return 1; }   # lipo 는 개발자 도구라 새 macOS 에서 돌지 않을 수 있다
for f in plop plop-hwp plop-listen plop-places bin/plop; do want "두 칩에서 모두 돈다: $f" both "$NEW/plop.app/Contents/MacOS/$f"; done
open_disk; shot 0-dmg
/usr/bin/osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to true' || true; sleep 3; shot 0-dmg-dark
/usr/bin/osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to false' || true

echo "== 1. Apple 개발자 도구가 없는 Mac 에 처음 깔기"
DEV="$(xcode-select -p)"; HIDDEN=()
save_log() { cp "$ROOT/logs/server.log" "$ROOT/logs/import.log" "$ROOT/updates/run.log" "$HOME/Library/Logs/plop/plop.log" "$OUT/" 2>/dev/null || true; }
hide() { for p in "$@"; do if [ -e "$p" ] || [ -L "$p" ]; then sudo mv "$p" "$p.off"; HIDDEN+=("$p"); fi; done; }
bring_back() { for p in ${HIDDEN[@]+"${HIDDEN[@]}"}; do sudo mv "$p.off" "$p"; done; HIDDEN=(); sudo xcode-select -s "$DEV"; hash -r; }
trap 'save_log; bring_back' EXIT
unset DEVELOPER_DIR
sudo rm -f /var/db/xcode_select_link
hide /Library/Developer/CommandLineTools /Applications/Xcode*.app /opt/homebrew/bin /usr/local/bin
hash -r
deny "개발자 도구를 치웠다" xcode-select -p
SEAT="$DISK/plop.app"
defaults write app.plop.setup AppleLanguages -array ko   # 두 번 눌러 열 때는 말을 함께 넘길 수 없다
/usr/bin/open "$DISK"; sleep 1; win double Finder || true
want "디스크 창에서 plop 을 두 번 누르면 열린다" soon app_pid
app_pid >/dev/null && WIN="$(app_pid)" || open_app
must "창이 뜬다" see "시작하기" 30
pic 1-hello 3
click "시작하기" || say_window
pic 1-install 1.2
must "준비가 끝나면 AI 연결로 넘어간다" see "연결해 주세요" 90
pic 1-ai 2
must "plop.app 이 서버를 돌리고 있다" new_is_up
want "깔자마자 응용 프로그램 폴더에 들어간다" is_app app.plop.setup
SEAT="$APP"; FIRST="$WIN"; open_app   # 설정을 하다 말고 거기서 다시 연 셈
want "거기서 열어도 하던 데서 이어진다" see "연결해 주세요" 30
quit_app
SEAT="$DISK/plop.app"; WIN="$FIRST"; /usr/bin/open "$SEAT"; sleep 1   # 먼저 열어 둔 창을 다시 앞으로
/bin/launchctl print "$JOB" > "$OUT/1-launchd.txt"
want "프로그램 이름도 plop" sh -c "ps -axo comm= | grep -qxF '$RUN'"
want "자료 파일은 plop.db" test -s "$ROOT/plop.db"
want "등록 파일: PLOP_DATA" env_of PLOP_DATA
deny "등록 파일에 옛 이름이 없다" grep -q "$WAS_ENV" "$PLIST"
want "키 보관소에 넣는다" post /keybox '{"action":"put","name":"sample","value":"sk-sample-0000-1111"}'
want "켠 뒤에도 plop.app 의 서명이 온전하다" /usr/bin/codesign --verify --strict --deep "$ROOT/plop.app"
post /memos '{"text":"처음 깐 plop 에 적은 메모"}' >/dev/null

echo "== 2. 권한을 물을 때 보이는 이름"
get /internal/direct/access | tee "$OUT/2-access.json"; echo
want "서버가 스스로 아는 이름도 plop" sh -c "grep -q '\"name\": *\"plop\"' '$OUT/2-access.json'"
click "나중에" || say_window
want "권한 장" see "Mac 권한을 켜 주세요"
pic 2-mac 1.5
click "켜기" || say_window   # 이 시험용 Mac 은 폴더를 지키지 않아(SIP 꺼짐) 파일 및 폴더는 처음부터 켜져 있다
if [ "$QUICK" = 1 ]; then answer 2-accessibility kTCCServiceAccessibility; allow kTCCServiceAccessibility || true; sleep 3; fi
answer 2-screen kTCCServiceScreenCapture; allow kTCCServiceScreenCapture || true
want "켠 것을 저절로 알아챈다" see "권한을 모두 켰어요" 30
want "다 켜면 plop 창이 앞으로 온다" soon in_front
want "우리가 연 시스템 설정은 저절로 닫힌다" soon sh -c '! pgrep -x "System Settings"'
get /internal/direct/access; echo
pic 2-done 1
{ sudo /usr/bin/sqlite3 -cmd ".timeout 5000" "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, client_type, auth_value from access where client like '%plop%' or client like '%ython%'" || true
  sudo /usr/bin/sqlite3 -cmd ".timeout 5000" "/Library/Application Support/com.apple.TCC/TCC.db" "select service, client, client_type, auth_value from access where client like '%plop%' or client like '%ython%'" || true; } | tee "$OUT/2-tcc.txt"
want "시스템이 권한을 plop 앞으로 적는다" grep -q "|app.plop.server|0|" "$OUT/2-tcc.txt"
{ sudo /usr/bin/sfltool dumpbtm || true; } > "$OUT/2-login-items.txt" 2>&1
want "로그인할 때 켜지는 목록에도 plop" grep -q "app.plop.server" "$OUT/2-login-items.txt"
grep -B8 -A12 "Identifier:.*app.plop.server" "$OUT/2-login-items.txt" | head -40 || true
click "계속" || say_window
if [ -d "/Applications/Google Chrome.app" ]; then   # Chrome 이 있는 Mac 에서만 나오는 장
  want "Chrome 장" see "Chrome 을 연결해 주세요"
  pic 2-chrome 2
  click "나중에" || say_window
fi
want "얼마나 알아서 할까요" see "얼마나 알아서"
click "Auto" || say_window
pic 2-level 1
click "계속" || say_window
want "iPhone 연결" see "iPhone"
pic 2-phone 3
click "나중에" || say_window
want "고른 것이 저장됐다" soon sh -c "curl -fsS '$(url)/firstrun' | grep -q done_at"
sleep 6; shot 2-home; win windows
if [ "$MAJOR" -ge 26 ]; then
  want "Mac 앱이 제자리에 놓였다" is_app app.sungdong.hub.mac
  want "처음 깔기 창은 물러났다" app_is_mac
else
  want "제자리의 앱이 plop 화면을 열었다" pgrep -f "^$APP/Contents/MacOS/"
  want "그 앱이 그대로 plop 이다" is_app app.plop.setup
fi
want "디스크에서 연 앱은 물러나고 디스크도 스스로 꺼냈다" soon disk_gone
SEAT="$APP"
want "제자리에 놓인 앱의 서명이 온전하다" /usr/bin/codesign --verify --strict --deep "$APP"
/usr/bin/osascript -e 'tell application "System Settings" to quit' >/dev/null 2>&1 || true
quit_app

echo "== 3. 다시 깔기, 지우기"
CHROME="$HOME/Library/Application Support/Google/Chrome"; CARD="$CHROME/NativeMessagingHosts/app.plop.chrome.json"
mkdir -p "$CHROME"   # Chrome 을 한 번이라도 켠 Mac
installer "$OUT/new" | tee "$OUT/3-again.txt"
card() { /usr/bin/plutil -extract "$1" raw -o - "$CARD"; }
want "Chrome 에 plop 의 자리를 적어 둔다" soon test -s "$CARD"
want "적어 둔 자리가 깔린 본체다" test "$(card path)" = "$RUN"
# Chrome 이 부르는 대로 불러 본다. 연결을 누르지 않았으므로 plop 까지 닿고 거절(409)이 와야 한다
"$PY" -I - "$RUN" "$(card allowed_origins.0)" > "$OUT/3-chrome.txt" 2>&1 <<'EOF' || true
import json, struct, subprocess, sys
said = json.dumps({"key": "A" * 43 + "="}).encode()
got = subprocess.run(sys.argv[1:], input=struct.pack("=I", len(said)) + said, capture_output=True, timeout=30)
print(got.returncode, got.stdout[4:].decode(), got.stderr.decode())
EOF
cat "$OUT/3-chrome.txt"
want "Chrome 이 부른 본체가 도는 plop 에 닿는다" grep -q '"no": *409' "$OUT/3-chrome.txt"
want "다시 깔아도 메모가 그대로" memo "처음 깐 plop 에 적은 메모"
want "키도 그대로" sh -c "curl -fsS '$(url)/keybox' | grep -q sample"
deny "여기까지 개발자 도구를 받으라는 창이 한 번도 뜨지 않았다" tools_window
PLOP_YES=1 bash "$NEW/uninstall.command" | tee "$OUT/3-uninstall.txt"
deny "늘 켜 두기 등록이 없다" test -e "$PLIST"
deny "plop 폴더가 없다" test -e "$ROOT"
deny "응용 프로그램의 plop.app 도 없다" test -e "$APP"
/usr/bin/git --version >/dev/null 2>&1 & sleep 4   # 도구가 정말 없었는지: 진짜 /usr/bin/git 을 부르면 받기 창이 떠야 한다
want "(견주기) 진짜 git 을 부르면 받으라는 창이 뜬다" tools_window
shot 3-tools-window
pkill -f "Install Command Line Developer Tools" || true
bring_back
trap save_log EXIT

echo "== 4. 앞 판($OLD_TAG)을 깔고 새 판으로 올리기"
curl -fsSL -o "$OUT/old.dmg" "https://github.com/${GITHUB_REPOSITORY}/releases/download/$OLD_TAG/plop-${OLD_TAG#v}.dmg"
mount "$OUT/old.dmg" "$OUT/old"; rm -f "$OUT/old.dmg"
installer "$OUT/old" | tee "$OUT/4-old.txt"
must "앞 판이 켜졌다" old_is_up
post /memos '{"text":"앞 판에서 적은 메모"}' >/dev/null
OLD_PY="$(/usr/bin/plutil -extract ProgramArguments.0 raw "$PLIST")"
mkdir -p "$HOME/.codex"; "$OLD_PY" "$ROOT/app/tools/ai_hook.py" install codex || true
want "앞 판이 터미널의 Codex 에 고리를 걸었다" sh -c "grep -q ai_hook.py '$HOME/.codex/hooks.json'"
cp "$PLIST" "$OUT/4-old.plist"
OLD_DB="$ROOT/data/plop.db"; [ -s "$OLD_DB" ] || OLD_DB="$ROOT/data/$WAS.db"

echo "== 4-1. 새 판이 켜지지 않으면 쓰던 앞 판으로"
break_it() {   # 옮기기까지는 하고, 켜지다 멈추는 판
  local bin="$OUT/broken/plop.app/Contents/MacOS"
  /usr/bin/ditto "$NEW" "$OUT/broken"; chmod -R u+w "$OUT/broken"; mv "$bin/plop" "$bin/real"
  printf '#!/bin/bash\ncase "${1:-}" in version|import) exec "$(dirname "$0")/real" "$@" ;; esac\nexit 1\n' > "$bin/plop"; chmod +x "$bin/plop"
  /usr/bin/codesign --force --sign - "$bin/real"; /usr/bin/codesign --force --sign - "$OUT/broken/plop.app"   # 공증한 묶음을 이렇게 손대면 macOS 가 켜 주지 않는다
  if PLOP_PROGRESS=1 bash "$OUT/broken/install.command" > "$OUT/$1.txt" 2>&1; then no "실패라고 알린다"; else ok "실패라고 알린다"; fi
  cat "$OUT/$1.txt"; rm -rf "$OUT/broken"
  want "까닭을 한 낱말로 남긴다" grep -qx "@plop fail start" "$OUT/$1.txt"
}
break_it 4-broken
must "앞 판이 다시 켜졌다" soon old_is_up
want "등록 파일도 앞 판의 것" cmp "$PLIST" "$OUT/4-old.plist"
want "앞 판의 메모가 그대로" soon memo "앞 판에서 적은 메모"

echo "== 4-2. 창에서 올리기"
open_disk; SEAT="$DISK/plop.app"
open_app
want "새 판이 나왔다고 알린다" see "이 나왔어요" 30
pic 4-update 2
click "업데이트" || say_window
pic 4-updating 1.5
must "새 판이 켜졌다" soon new_is_up
want "다 바꾸면 디스크를 스스로 꺼낸다" soon disk_gone
SEAT="$APP"; sleep 3; shot 4-home
quit_app
if [ "$MAJOR" -lt 26 ]; then   # 막 켠 Mac 에서처럼 서버보다 먼저 열면
  /bin/launchctl bootout "$JOB" || true
  open_app
  want "서버를 기다리는 동안 물방울이 보인다" see "켜고 있어요" 6
  pic 4-wait 1.5
  soon /bin/launchctl bootstrap "gui/$(id -u)" "$PLIST" || true
  want "서버가 켜지면 저절로 넘어간다" see "연결해 주세요" 40   # 이 자료는 처음 설정을 마친 적이 없다
  quit_app
fi
want "앞 판의 메모가 그대로" memo "앞 판에서 적은 메모"
memo "앞 판에서 적은 메모" || { get /memos | head -c 600 || true; cat "$ROOT/logs/import.log"; }
want "기록은 새 자리에" test -s "$ROOT/plop.db"
want "앞 판의 자료는 그대로 남는다" test -s "$OLD_DB"
want "터미널의 Codex 에 건 고리가 새 본체를 부른다" sh -c "grep -q ' hook codex ask' '$HOME/.codex/hooks.json' && ! grep -q ai_hook.py '$HOME/.codex/hooks.json'"
want "앞 판으로 되돌릴 수 있다고 한다" sh -c "curl -fsS '$(url)/update' | tee '$OUT/4-update.json' | grep -q '\"undo\":\"${OLD_TAG#v}\"'"
cat "$OUT/4-update.json"; echo; cat "$ROOT/logs/import.log"
post /memos '{"text":"새 판에서 적은 메모"}' >/dev/null

echo "== 5. 새 판이 켜지지 않으면 쓰던 판으로"
break_it 5-broken
must "쓰던 판이 다시 켜졌다" soon memo "새 판에서 적은 메모"
want "그것이 새 판이다" new_is_up

echo "== 6. plop 안에서 앞 판으로 되돌리기"
post /update/undo '{}' >/dev/null
want "앞 판이 다시 켜졌다" soon old_is_up
want "등록 파일도 앞 판의 것" cmp "$PLIST" "$OUT/4-old.plist"
want "앞 판의 메모가 그대로" soon memo "앞 판에서 적은 메모"
want "Codex 에 건 고리도 앞 판의 것" soon sh -c "grep -q ai_hook.py '$HOME/.codex/hooks.json'"
want "되돌린 판이 밤에 저절로 올라오지 않게 적었다" sh -c "/usr/bin/sqlite3 '$OLD_DB' \"select v from kv where k = 'selfupdate:auto_tried'\" | grep -qF '\"$VERSION\"'"
post /memos '{"text":"되돌아간 동안 적은 메모"}' >/dev/null

echo "== 7. 앞 판이 스스로 새 판을 받고, 지우기"
# 시험용 디스크 이미지에는 없는 것(릴리스, 공증, 서명한 팀)만 있는 셈 치고 앞 판의 코드를 그대로 돌린다
(cd "$ROOT/app" && env PLOP_INSIDE=1 "${WAS_ENV}DATA=$ROOT/data" "$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$PLIST")" - "$DMG" <<'EOF'
import shutil, sys, time, types
import selfupdate as s
was = s.current()
s.release = lambda: {"repo": "a/b", "version": was, "team": "T"}
s._team = lambda path: "T"
kv = {"selfupdate:last": {"at": time.time(), "latest": "9.9.9", "url": "-", "digest": "sha256:" + s._sha256(sys.argv[1])}}
s.apply(types.SimpleNamespace(get=kv.get, set=kv.__setitem__, changed=lambda: None),
        fetch_file=lambda url, to: shutil.copy(sys.argv[1], to), run=lambda *a, **k: types.SimpleNamespace(returncode=0))
while s._S["busy"] == "받는 중":
    time.sleep(0.2)
time.sleep(1)
print(s._S["busy"], kv.get("selfupdate:fail"))
EOF
) || true
want "새 판이 켜졌다" soon new_is_up
tail -n 6 "$ROOT/data/updates/run.log" || true
want "되돌아간 동안 적은 것까지 옮겨 왔다" memo "되돌아간 동안 적은 메모"
want "앞서 새 판에 있던 기록은 따로 남겼다" sh -c "ls -d \"$ROOT\"/backups/plop-옮기기앞-*"
if [ -n "$NEXT" ]; then
  echo "== 7-1. 다음 판으로 올리고 되돌리기"
  mount "$NEXT" "$OUT/next"
  NEXT_V="$(/usr/bin/plutil -extract version raw -o - "$OUT/next/plop.app/Contents/Resources/app/release.json")"
  post /memos '{"text":"올리기 앞에 적은 메모"}' >/dev/null
  PLOP_PROGRESS=1 installer "$OUT/next" | tee "$OUT/7-next.txt"
  must "다음 판이 켜졌다" is_new "$NEXT_V"
  want "올리기 전에 백업했다" sh -c "ls \"$ROOT\"/backups/*.zip"
  want "메모가 그대로" memo "올리기 앞에 적은 메모"
  post /update/undo '{}' >/dev/null
  want "앞 판이 다시 켜졌다" soon new_is_up
  want "메모가 그대로" soon memo "올리기 앞에 적은 메모"
  want "앱도 앞 판으로 돌아왔다" soon test ! -e "$ROOT/updates/mac-app"   # 본체가 켜진 뒤에 앱을 되돌린다. 기다리지 않으면 아래에서 앱을 놓다가 서로 부딪힌다
  /usr/bin/hdiutil detach "$OUT/next" >/dev/null || true
fi
save_log
rm -rf "$APP"; /usr/bin/ditto "$OUT/new/plop.app" "$APP"
open_app --remove
want "지울지 묻는다" see "지울까요" 30
pic 7-remove 2
click "내 자료 남겨 두기" || say_window
click "지우기" || say_window
want "다 지웠다고 알린다" see "지웠어요" 60
pic 7-gone 1
deny "plop 폴더가 없다" test -e "$ROOT"
deny "늘 켜 두기 등록이 없다" test -e "$PLIST"
click "닫기" || say_window
want "창을 닫으면 앱도 스스로 치운다" soon test ! -e "$APP"

echo "== 8. 인터넷에서 받은 디스크에서 바로 열기, 영어로 끝까지"
# 받은 표시(quarantine)가 있는 앱을 바로 열면 macOS 는 임시 자리에서 돌린다. 00c1 은 "열어도 된다"고 답한 뒤의 표시
# 공증받은 진짜 판이면 받은 그대로(0081) 두고, 처음 열 때 macOS 가 묻는 창까지 사람처럼 지난다
FLAG=00c1
if xcrun stapler validate "$DMG" >/dev/null 2>&1; then FLAG=0081; sudo /usr/sbin/spctl --global-enable || true; fi
/usr/sbin/spctl --status || true
defaults delete app.plop.setup AppleLanguages 2>/dev/null || true   # 1 에서 한국어로 정해 둔 것을 지운다. 이 시험용 Mac 은 영어로 쓰는 Mac 이다
cp "$DMG" "$OUT/web.dmg"; /usr/bin/xattr -w com.apple.quarantine "$FLAG;$(printf '%x' "$(date +%s)");Safari;$(uuidgen)" "$OUT/web.dmg"
WAS_DMG="$DMG"; DMG="$OUT/web.dmg"; open_disk
/sbin/mount | grep -i plop || true
/usr/bin/xattr -l "$DISK/plop.app" || true
/usr/bin/open -n "$DISK/plop.app" --args -AppleLanguages "(en)" -AppleLocale en_US & sleep 6   # macOS 가 묻는 창에 답할 때까지 open 은 돌아오지 않는다
gate() {
  local who
  for _ in $(seq 1 20); do who="$(pgrep -x CoreServicesUIAgent | tail -1 || true)"; if [ -n "$who" ] && win windows | grep -q "\"pid\": $who,"; then break; fi; who=""; sleep 1; done
  [ -n "$who" ] || return 1
  win texts "$who" | tee "$OUT/8-gate.txt"; shot 8-gate; win click "$who" "Open" 5
}
if [ "$FLAG" = 0081 ]; then
  want "처음 열 때 묻는 창에서 열기를 누른다" gate
  want "Apple 이 확인한 앱이라고 적혀 있다" grep -qi "none was detected" "$OUT/8-gate.txt"
  sleep 6
fi
from_disk() { pgrep -f "/plop.app/Contents/MacOS/plop -AppleLanguages" | tail -1 | grep .; }
WIN="$(soon from_disk && from_disk || true)"
win windows; shot 8-web
if [ -n "$WIN" ] && see "Get started" 20; then
  click "Get started" || say_window
  want "임시 자리에서 열어도 깔린다" see "Connect one AI" 90
  want "응용 프로그램 폴더에도 들어간다" is_app app.plop.setup
  deny "거기 놓인 앱에는 받은 표시가 없다" /usr/bin/xattr -p com.apple.quarantine "$APP"
  pic 8-ai 1
  click "Later" || say_window
  if see "Turn on Mac permissions" 8; then pic 8-mac 1; click "Later" || say_window
  else want "영어: 권한 장" see "Permissions are on"; click "Continue" || say_window; fi
  if [ -d "/Applications/Google Chrome.app" ]; then want "영어: Chrome 장" see "Connect Chrome"; click "Later" || say_window; fi
  want "영어: 얼마나 물어볼지" see "How much should it ask?"
  pic 8-level 1
  click "Continue" || say_window
  want "영어: iPhone" see "Ask from your iPhone too"
  click "Later" || say_window
  SEAT="$APP"
  want "영어: 응용 프로그램 폴더의 plop 이 이어받는다" soon app_pid
  WIN="$(app_pid || true)"; sleep 8
  want "영어: Mac 앱에 아직 영어가 없어 그 창이 plop 화면이 된다" is_app app.plop.setup
  want "영어: plop 화면이 뜬다" see "Settings" 40
  pic 8-home 2
  win texts "$WIN" > "$OUT/8-home.txt" || true
  "$PY" -I -c 'import re,sys; t=[l.strip() for l in open(sys.argv[1],encoding="utf-8") if re.search("[가-힣]",l)]; print("\n".join(t[:20])); sys.exit(bool(t))' "$OUT/8-home.txt" | tee "$OUT/8-left.txt" || true
  deny "영어: plop 화면에 한국어가 남지 않는다" grep -q . "$OUT/8-left.txt"
  want "이때도 디스크를 스스로 꺼낸다" soon disk_gone
  deny "꺼낸 디스크가 붙은 채 남지 않는다" sh -c "/usr/bin/hdiutil info 2>/dev/null | grep -F web.dmg"
  quit_app; /usr/bin/open "$APP"
  want "다시 열어도 그대로 열린다" soon app_pid
  WIN="$(app_pid || true)"; want "다시 열어도 영어" see "Settings" 40
  # 영어 사전이 화면 스크립트보다 먼저 닿으면 창이 굳던 때가 있었다. 닿는 순서는 열 때마다 달라 여러 번 연다. 서버가 늦게 답해 기다리는 창이 먼저 뜨는 때도 섞는다
  STUCK=0
  for slow in 0 1.2 0 2 0 3 0 1; do
    quit_app; SERVER="$(/bin/launchctl print "$JOB" | awk '$1 == "pid" && !n++ {print $3}' || true)"
    [ "$slow" = 0 ] || kill -STOP "$SERVER" || true
    /usr/bin/open "$APP" & sleep "$slow"; [ "$slow" = 0 ] || kill -CONT "$SERVER" || true
    soon app_pid || true; WIN="$(app_pid || true)"
    see "Settings" 20 >/dev/null || { STUCK=$((STUCK+1)); echo "  $slow 초 늦은 서버: 화면이 안 보임"; say_window; shot "8-stuck-$STUCK"; }
  done
  want "영어: 서버를 늦춰 볼 수 있다" test -n "$SERVER"
  want "영어: 여덟 번 다시 열어도 그때마다 화면이 뜬다" test "$STUCK" -eq 0
  quit_app
  open_disk; /usr/sbin/diskutil eject "$DISK" || true   # hdiutil 로 못 꺼내면 이것이 꺼낸다(Home.swift 의 sweep)
  want "diskutil 로도 디스크를 꺼낸다" soon disk_gone
else
  no "인터넷에서 받은 앱의 창이 뜬다"; say_window
fi
DMG="$WAS_DMG"
rm -f "$OUT/web.dmg"
/usr/bin/hdiutil detach "$OUT/new" >/dev/null || true
/usr/bin/hdiutil detach "$OUT/old" >/dev/null || true
echo "통과 $N, 실패 $BAD"
[ "$BAD" -eq 0 ]
