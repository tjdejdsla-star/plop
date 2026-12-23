#!/bin/bash
# 이미 공개된 앞 판이 진짜 새 판(서명하고 공증한 디스크 이미지)으로 바뀌는지 깨끗한 Mac 에서 본다: 사람이 업데이트를 눌러서, 그리고 새벽에 저절로.
# 앞 판의 코드는 그대로 돌리고, 새 판을 묻는 곳만 GitHub 대신 이 Mac 의 흉내 릴리스로 돌린다. 사람이 쓰는 Mac 에서는 돌지 않는다.
#   bash .github/scripts/mac-update.sh <새 plop-*.dmg> <앞 판 태그, 예: v1.17.1>
set -euo pipefail
[ "${GITHUB_ACTIONS:-}" = "true" ] || { echo "GitHub 의 시험용 Mac 에서만 돌려요."; exit 1; }
DMG="$1"; OLD_TAG="$2"; OLD_V="${OLD_TAG#v}"
NEW_V="$(basename "$DMG" .dmg)"; NEW_V="${NEW_V#plop-}"
ROOT="$HOME/Library/Application Support/plop"
PLIST="$HOME/Library/LaunchAgents/app.plop.server.plist"
JOB="gui/$(id -u)/app.plop.server"
APP=/Applications/plop.app
OUT="${RUNNER_TEMP:-/tmp}/mac-update"; FEED="$OUT/feed"; PORT=18999
mkdir -p "$FEED/repos/$GITHUB_REPOSITORY/releases"
export PLOP_NO_OPEN=1 PLOP_LANG=ko

N=0; BAD=0
ok() { N=$((N+1)); echo "  통과  $1"; }
no() { BAD=$((BAD+1)); echo "::error::$1"; echo "  실패  $1"; }
want() { local name="$1"; shift; if "$@" >/dev/null 2>&1; then ok "$name"; else no "$name"; fi; }
must() { local was=$BAD; want "$@"; [ "$BAD" -eq "$was" ] || { tail -40 "$ROOT/logs/server.log" "$ROOT/data/updates/run.log" 2>/dev/null || true; exit 1; }; }
url() { echo "http://127.0.0.1:$(cat "$ROOT/data/port")"; }
get() { curl -fsS --max-time 30 "$(url)$1"; }
post() { curl -fsS --max-time 60 -H 'Content-Type: application/json' -H "Origin: $(url)" -H 'X-Plop-Settings: direct' -d "$2" "$(url)$1"; }
memo() { get /memos | grep "$1" >/dev/null; }
is_up() { get /health | grep -q "\"version\": *\"$1\""; }
soon() { local end=$((SECONDS+$1)); shift; until "$@" >/dev/null 2>&1; do [ "$SECONDS" -lt "$end" ] || return 1; sleep 1; done; }
info() { /usr/bin/plutil -extract "$1" raw "$APP/Contents/Info.plist" 2>/dev/null || echo 없음; }
is_build() { [ "$(info CFBundleVersion)" = "$1" ]; }
app_runs() { pgrep -f "^$APP/Contents/MacOS/$1"; }
says() { get /update | grep -q "$1"; }
win() { /usr/bin/python3 -I "$(dirname "$0")/mac-window.py" "$@"; }
shot() { /usr/sbin/screencapture -x "$OUT/$1.png" || true; }
mount() { mkdir -p "$2"; /usr/bin/hdiutil attach -nobrowse -readonly -mountpoint "$2" "$1" >/dev/null; }
at() {   # 이 Mac 을 지금이 그 시각인 곳으로 옮긴다. 저절로 올리는 일은 새벽 2시부터 4시 사이에만 한다
  local h z
  for h in "$@"; do for z in Asia/Seoul Asia/Shanghai Asia/Bangkok Asia/Dhaka Asia/Karachi Asia/Dubai Europe/Moscow Africa/Cairo Europe/Paris Europe/London Atlantic/Azores America/Noronha America/Sao_Paulo \
    America/Halifax America/New_York America/Chicago America/Denver America/Los_Angeles America/Anchorage Pacific/Honolulu Pacific/Midway Pacific/Auckland Pacific/Noumea Australia/Sydney; do
    [ "$(TZ="$z" date +%H)" = "$h" ] || continue
    sudo /usr/sbin/systemsetup -settimezone "$z" >/dev/null 2>&1 || sudo /bin/ln -sf "/usr/share/zoneinfo/$z" /etc/localtime
    return 0
  done; done
  return 1
}
trap 'cp "$ROOT/logs/server.log" "$ROOT/data/updates/run.log" "$OUT/" 2>/dev/null || true; kill ${SERVE:-} 2>/dev/null || true' EXIT

echo "== 이 Mac"; sw_vers; csrutil status || true; spctl --status || true
MAJOR="$(sw_vers -productVersion | cut -d. -f1)"
mount "$DMG" "$OUT/new"
MAC="$OUT/new/plop.app/Contents/Resources/mac/plop.app"
[ -d "$MAC" ] || MAC="$(find "$OUT/new/plop.app/Contents/Resources" -maxdepth 3 -name plop.app -print0 | xargs -0 -I{} sh -c '/usr/bin/plutil -extract CFBundleIdentifier raw "{}/Contents/Info.plist" | grep -qx app.sungdong.hub.mac && echo "{}"' | head -1)"
want "디스크 이미지를 Apple 이 공증했다" /usr/sbin/spctl -a -t open --context context:primary-signature "$DMG"
want "plop.app 을 Apple 이 공증했다" /usr/sbin/spctl -a -t exec "$OUT/new/plop.app"
want "그 안의 Mac 앱도 Apple 이 공증했다" /usr/sbin/spctl -a -t exec "$MAC"
want "공증 표를 함께 담았다" sh -c "xcrun stapler validate '$DMG' && xcrun stapler validate '$OUT/new/plop.app' && xcrun stapler validate '$MAC'"
NEW_B="$(/usr/bin/plutil -extract CFBundleVersion raw "$MAC/Contents/Info.plist")"

echo "== 1. 앞 판($OLD_TAG)을 깔고 쓰던 Mac"
must "낮에 시작한다" at 11 12 10 13 09 14   # 시험용 Mac 의 시각이 마침 새벽이면 아무도 누르지 않아도 올라간다
echo "  이 Mac 의 시각: $(date)"
curl -fsSL -o "$OUT/old.dmg" "https://github.com/$GITHUB_REPOSITORY/releases/download/$OLD_TAG/plop-$OLD_V.dmg"
mount "$OUT/old.dmg" "$OUT/old"
[ "$MAJOR" -lt 26 ] || /usr/bin/ditto "$OUT/old/plop.app" "$APP"
bash "$OUT/old/plop 설치.app/Contents/Resources/install.command" > "$OUT/1-old.txt"
must "앞 판이 켜졌다" is_up "$OLD_V"
post /memos '{"text":"앞 판에서 적은 메모"}' >/dev/null
OLD_B="$(info CFBundleVersion)"; echo "  앞 판의 Mac 앱: $(info CFBundleShortVersionString) ($OLD_B), 새 판의 Mac 앱: $NEW_B"

echo "== 2. 흉내 릴리스"
cp "$DMG" "$FEED/plop-$NEW_V.dmg"
SUM="$(shasum -a 256 "$DMG" | cut -d' ' -f1)" V="$NEW_V" AT="$(date -u -v-3d +%Y-%m-%dT%H:%M:%SZ)" P="$PORT" /usr/bin/python3 - > "$FEED/repos/$GITHUB_REPOSITORY/releases/latest" <<'PY'
import json, os
e = os.environ
print(json.dumps({"tag_name": "v" + e["V"], "draft": False, "prerelease": False, "published_at": e["AT"], "body": "새 판", "assets": [
    {"name": "plop-%s.dmg" % e["V"], "state": "uploaded", "digest": "sha256:" + e["SUM"], "browser_download_url": "http://127.0.0.1:%s/plop-%s.dmg" % (e["P"], e["V"])}]}))
PY
/usr/bin/python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$FEED" > "$OUT/feed.log" 2>&1 & SERVE=$!
to_feed() { /usr/bin/sed -i '' "s#https://api.github.com/#http://127.0.0.1:$PORT/#g" "$ROOT/app/selfupdate.py"; /bin/launchctl kickstart -k "$JOB"; sleep 2; soon 60 is_up "$OLD_V"; }
want "묻는 곳을 이 Mac 으로 돌렸다" to_feed

after() {   # 새 판으로 바뀐 뒤 볼 것
  want "$1: 새 판이 켜졌다" soon 240 is_up "$NEW_V"
  want "$1: 제 이름의 plop.app 이 서버를 돌린다" test "$(/usr/bin/plutil -extract ProgramArguments.0 raw "$PLIST")" = "$ROOT/plop.app/Contents/MacOS/plop"
  want "$1: 메모가 그대로" soon 20 memo "앞 판에서 적은 메모"   # 서버의 말은 영어다. 적은 글까지 옮기면 여기서 걸린다
  memo "앞 판에서 적은 메모" || get /memos | head -c 600 || true
  want "$1: 더 바꿀 것이 없다고 한다" says '"can": *false'
  want "$1: 앞 판으로 되돌릴 수 있다" says "\"undo\": *\"$OLD_V\""
  if [ "$MAJOR" -ge 26 ]; then
    want "$1: Mac 앱도 새 판이 됐다" soon 60 is_build "$NEW_B"
    cat "$ROOT/data/updates/mac-app.json" 2>/dev/null || true; echo
    want "$1: 켜져 있던 Mac 앱이 다시 열렸다" soon 30 app_runs plop
    want "$1: 옛 Mac 앱은 돌고 있지 않다" sh -c "! pgrep -x HubMac"
    want "$1: 바뀐 앱의 서명이 온전하다" /usr/bin/codesign --verify --strict --deep "$APP"
  fi
  tail -n 12 "$ROOT/data/updates/run.log" || true
}
open_mac() { [ "$MAJOR" -ge 26 ] || return 0; /usr/bin/open "$APP"; want "Mac 앱을 켜 뒀다" soon 30 app_runs ""; sleep 5; shot "$1"; }

echo "== 3. 사람이 업데이트를 누르면"
open_mac 3-before
post /update/check '{}' | tee "$OUT/3-check.json"; echo
want "새 판이 있다고 알린다" grep -q '"can": *true' "$OUT/3-check.json"
post /update/apply '{}'; echo
after "누르기"
sleep 4; shot 3-after

echo "== 4. 앞 판으로 되돌리기"
pkill -f "^$APP/Contents/MacOS/" || true
post /update/undo '{}'; echo
must "되돌리기: 앞 판이 다시 켜졌다" soon 90 is_up "$OLD_V"
[ "$MAJOR" -lt 26 ] || want "되돌리기: Mac 앱도 앞 판으로" soon 30 is_build "$OLD_B"
want "되돌리기: 메모가 그대로" soon 20 memo "앞 판에서 적은 메모"

echo "== 5. 되돌린 판은 밤에 다시 올라오지 않고, 되돌린 적 없는 Mac 은 아무도 누르지 않아도 새벽에"
open_mac 5-before
must "이 Mac 을 새벽으로 옮긴다" at 03 02 04
echo "  이 Mac 의 시각: $(date)"
again() { /bin/launchctl kickstart -k "$JOB"; sleep 2; soon 60 is_up "$OLD_V"; }   # 한 시간마다 보는 것을 기다리지 않게 다시 켠다. 켜질 때 한 번 본다
nightly() { post /update/check '{}' > "$OUT/$1.json"; grep -Eq "저절로 올려요|by itself" "$OUT/$1.json"; }
must "밤에 앞 판을 다시 켠다" again; sleep 20
want "되돌린 판은 밤에 저절로 다시 올라오지 않는다" is_up "$OLD_V"
if nightly 5-undone; then no "되돌린 판을 저절로 올린다고 알리지 않는다"; else ok "되돌린 판을 저절로 올린다고 알리지 않는다"; fi
cat "$OUT/5-undone.json"; echo
for DB in "$ROOT/data/plop.db" "$ROOT/data/hub.db"; do [ ! -s "$DB" ] || break; done
/usr/bin/sqlite3 -cmd ".timeout 5000" "$DB" "delete from kv where k = 'selfupdate:auto_tried'; select 'kv', count(*) from kv"   # 되돌린 적이 없는 Mac 으로
want "오늘 밤 저절로 올린다고 알린다" nightly 5-plan   # 되돌리기 전에 새 판이 진짜 GitHub 에 물어 둔 답이 남아 있어 다시 묻는다
cat "$OUT/5-plan.json"; echo
/bin/launchctl kickstart -k "$JOB"
after "새벽"
sleep 4; shot 5-after

if [ "$MAJOR" -ge 26 ]; then
  echo "== 6. 새 Mac 앱의 도움말에서 처음 안내와 지우기 열기"
  /usr/bin/open "$APP"; sleep 4
  WHO="$(app_runs plop | head -1)"
  tap() { local name; for name in "$@"; do ! win click "$WHO" "$name" 5 || return 0; done; return 1; }
  web() { win windows | grep -E '"(Safari|Google Chrome|Microsoft Edge|Firefox)"' | grep -q '"layer": 0'; }
  tap "AI 없이 둘러보기" "Look around without an AI" || true   # AI 가 하나도 없는 Mac 이라 연결하라는 장이 먼저 덮는다
  win comma; sleep 3; shot 6-settings; win texts "$WHO" > "$OUT/6-settings.txt" || true
  want "설정의 도움말을 연다" tap "도움말" "Help"
  sleep 2; shot 6-help; win texts "$WHO" > "$OUT/6-help.txt" || true
  want "도움말: 처음 안내 다시 보기를 누른다" tap "처음 안내 다시 보기" "Show the intro again" "intro"
  want "처음 안내가 브라우저에 열린다" soon 30 web
  sleep 6; shot 6-intro; win windows | tee "$OUT/6-intro.txt"
  pkill -x Safari || true; sleep 2; /usr/bin/open "$APP"; sleep 2
  want "도움말: plop 지우기를 누른다" tap "plop 지우기" "Remove plop"
  want "지우는 화면이 브라우저에 열린다" soon 30 web
  sleep 6; shot 6-remove
  want "누르기만 해서는 지워지지 않는다" is_up "$NEW_V"
fi
echo "통과 $N, 실패 $BAD"
[ "$BAD" -eq 0 ]
