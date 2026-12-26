#!/bin/bash
# 새 아이폰·맥·웹 앱을 이 Mac 에서 처음부터 끝까지: 틀 → 빌드(서명) → 화면 찍어 보기 → 기기에 넣기 → GitHub 비공개 저장소 → TestFlight
#
#   bash newapp.sh create  <slug> "<보이는 이름>" [--mac | --menubar | --web] [--caps homekit,push,...] [--dir 폴더]   (아무것도 안 붙이면 아이폰)
#   bash newapp.sh build   [폴더]      Release 빌드(자동 서명, 아이폰은 새 App ID·프로파일도 알아서)
#   bash newapp.sh icon    [폴더] <그림.svg>   정사각형 그림 한 장으로 앱 아이콘을 크기마다 만들어 넣음(모서리·둘레는 알아서)
#   bash newapp.sh shot    [폴더] [<drafts>/플롭-번호] [--screens "목록,적기"]   화면마다 밝게·어둡게 찍고 한 장으로 모음 → 폴더/build/shots/모아보기.png
#                                     (plop 일 번호를 주면 plop 화면 찍기로 '후' 사진도 만들어 결과에 저절로 붙음)
#   bash newapp.sh clip    [폴더] <drafts>/플롭-번호 ["걸음; 걸음"]   켜지는 모습부터 짧은 영상(SECS=6) → 결과에 저절로 붙음
#   bash newapp.sh install [폴더]      아이폰 앱은 이 Mac 에서 보이는 아이폰에, 맥 앱은 응용 프로그램 폴더에 넣음(메뉴 막대 앱만 뒤에서 켬)
#   bash newapp.sh repo    [폴더]      GitHub 비공개 저장소를 만들고 올림(이미 있으면 push)
#   bash newapp.sh publish [폴더]      웹 앱을 남도 여는 주소로 올림(다시 하면 새 판으로 바꿈). unpublish 는 내림. WEB_DIR·WEB_URL 을 정해 둔 Mac 에서만
#   bash newapp.sh testflight [폴더]   TestFlight 로 올림(App Store Connect 에 앱이 먼저 있어야 함)
#   bash newapp.sh status  [폴더]
#
# 폴더를 안 주면 지금 폴더. 설정(APPS_DIR, BUNDLE_PREFIX, TEAM)은 plop 의 data/newapp.env, 없으면 같은 자리 config.env.
# TEAM 이 비면 Xcode 에 로그인된 계정에서, BUNDLE_PREFIX 가 비면 GitHub 계정 이름으로 정한다.
# 결과 줄은 "결과: ..." 로 시작한다(플롭 일이 그대로 옮겨 적기 좋게).
set -uo pipefail
KIT="$(cd "$(dirname "$0")" && pwd)"
for f in "$KIT/config.env" "$KIT/../../data/newapp.env" "${NEWAPP_CONFIG:-}"; do [ -n "$f" ] && [ -f "$f" ] && . "$f"; done
export PATH="$HOME/.local/bin:/usr/local/bin:/opt/homebrew/bin:$PATH"
APPS_DIR="${APPS_DIR:-$HOME/Projects}"
if [ -z "${BUNDLE_PREFIX:-}" ]; then
  gl="$(gh api user -q .login 2>/dev/null | tr 'A-Z' 'a-z' | tr -cd 'a-z0-9')"
  BUNDLE_PREFIX="app.${gl:-local}"
fi

say() { echo "$*"; }
die() { echo "결과: 실패 - $*"; exit 1; }

find_team() {
  [ -n "${TEAM:-}" ] && { echo "$TEAM"; return; }
  # Xcode 설정에 저장된 계정의 팀 → 키체인의 개발 인증서 순서
  local t
  t="$(/usr/bin/defaults export com.apple.dt.Xcode - 2>/dev/null | /usr/bin/python3 -c '
import plistlib,re,sys
try: p=plistlib.loads(sys.stdin.buffer.read())
except Exception: sys.exit(0)
f=[]
def w(n):
  if isinstance(n,dict):
    for k,v in n.items():
      if isinstance(v,str) and re.fullmatch(r"[A-Z0-9]{10}",v) and "team" in k.lower(): f.append(v)
      w(v)
  elif isinstance(n,list):
    for v in n: w(v)
w(p); print(f[0] if f else "")' 2>/dev/null)"
  [ -z "$t" ] && t="$(security find-certificate -a -c "Apple Development" -p 2>/dev/null | openssl x509 -noout -subject 2>/dev/null | sed -nE 's/.*OU ?= ?([A-Z0-9]{10}).*/\1/p' | head -1)"
  echo "$t"
}

meta() { /usr/bin/python3 -c 'import json,sys;print(json.load(open(sys.argv[1])).get(sys.argv[2],""))' "$1/.newapp.json" "$2" 2>/dev/null; }

appdir() {
  local d="${1:-$PWD}"
  d="$(cd "$d" 2>/dev/null && pwd)" || die "폴더가 없어요: ${1:-}"
  [ -f "$d/.newapp.json" ] || die "newapp 으로 만든 앱 폴더가 아니에요(.newapp.json 없음): $d"
  echo "$d"
}

kind_of() { local k; k="$(meta "$1" platform)"; echo "${k:-ios}"; }

# 찍은 화면들을 한 장으로 모으고(모아보기), plop 일이면 밝은 화면만 '후' 사진으로 붙인다.  finish_shots <사진 폴더> <prefix>
finish_shots() {
  local dir="$1" prefix="$2" f n
  xcrun swift "$KIT/pics.swift" sheet "$dir/../모아보기.png" "$dir"/*.png || die "찍은 화면을 모으지 못했어요($dir)"
  if [ -n "$prefix" ]; then
    n=0; for f in "$dir"/*.png; do
      case "$f" in *" 어둡게.png"|*" 큰 글씨.png"|*" 넓은 화면.png") continue;; esac
      n=$((n+1)); [ $n -gt 4 ] && break
      f2="$(basename "$f" .png)"; node "$KIT/../appshot.mjs" "$prefix" 후 "${f2#*. }" file "$f" >/dev/null || say "알림: 결과에 붙일 사진을 못 만들었어요: $f2"
    done
  fi
  say "결과: 화면 $(ls "$dir"/*.png | wc -l | tr -d ' ')장 → $(cd "$dir/.." && pwd)/모아보기.png (Read 로 열어 보고, 어색한 곳을 고친 뒤 다시 찍기)"
}

ram_gate() {
  local tidy="$HOME/Work/_AI작업실/projects/mac-cleanup/tidy.py"
  [ -f "$tidy" ] && /usr/bin/python3 "$tidy" gate --wait 900 >/dev/null 2>&1
  return 0
}

find_iphone() {
  local tmp; tmp="$(mktemp -t newapp-dev)"
  xcrun devicectl list devices --json-output "$tmp" >/dev/null 2>&1 || { rm -f "$tmp"; return; }
  /usr/bin/python3 - "$tmp" <<'PY'
import json,sys
try: ds=json.load(open(sys.argv[1]))["result"]["devices"]
except Exception: sys.exit(0)
best=[]
for d in ds:
    h=d.get("hardwareProperties") or {}; c=d.get("connectionProperties") or {}; i=d.get("deviceProperties") or {}
    if h.get("reality")!="physical" or h.get("deviceType")!="iPhone" or not h.get("udid"): continue
    st=c.get("tunnelState") or ""
    rank=0 if st=="connected" else (1 if c.get("pairingState")=="paired" else 2)
    best.append((rank,h["udid"],i.get("name") or "iPhone"))
best.sort()
if best and best[0][0]<2: print(best[0][1]+"\t"+best[0][2])
PY
  rm -f "$tmp"
}

cmd="${1:-}"; shift || true
# Swift 도 브라우저도 git 저장소 만들기도 막힌다. 까닭을 찾아 헤매지 않게 다시 부르는 법을 말한다
[ -n "$cmd" ] && [ -n "${CODEX_SANDBOX:-}" ] && die "Codex 의 샌드박스 안에서는 할 수 없어요. 같은 명령을 sandbox_permissions \"require_escalated\" 로 다시 부르세요. 이 도구를 또 부를 때도 처음부터 그렇게 부르면 돼요"
case "$cmd" in
create)
  slug="${1:-}"; name="${2:-}"; shift 2 2>/dev/null || true
  [ -n "$slug" ] && [ -n "$name" ] || die "쓰는 법: create <slug> \"보이는 이름\" [--caps a,b] [--dir 폴더]"
  [[ "$slug" =~ ^[a-z][a-z0-9-]*$ ]] || die "slug 는 소문자 영문으로 시작하는 영문·숫자·- 만 돼요: $slug"
  caps=""; dir="$APPS_DIR/$slug"; kind=ios; more=""
  while [ $# -gt 0 ]; do case "$1" in --mac) kind=mac; shift;; --menubar) kind=mac; more="--menubar"; shift;; --web) kind=web; shift;; --caps) caps="$2"; shift 2;; --dir) dir="$2"; shift 2;; *) shift;; esac; done
  target="$(/usr/bin/python3 -c 'import sys;print("".join(p[:1].upper()+p[1:] for p in sys.argv[1].split("-")))' "$slug")"
  bundle="$BUNDLE_PREFIX.$(echo "$slug" | tr -d '-')"
  team=""; [ $kind = web ] || team="$(find_team)"
  [ -z "$team" ] && [ $kind = ios ] && say "알림: Xcode 에 로그인된 개발자 팀을 못 찾았어요. 빌드 전에 Xcode > 설정 > 계정에서 로그인이 필요해요."
  if [ -e "$dir/.newapp.json" ]; then say "이미 있는 앱이에요: $dir"; else
    [ -e "$dir" ] && [ -n "$(ls -A "$dir" 2>/dev/null)" ] && die "폴더가 이미 있고 비어 있지 않아요: $dir (다른 slug 나 --dir 을 쓰세요)"
  fi
  mkdir -p "$dir"
  if [ $kind = web ]; then /usr/bin/python3 "$KIT/gen_web.py" "$dir" "$name" || die "틀 만들기 실패"
  else /usr/bin/python3 "$KIT/gen_project.py" --dir "$dir" --target "$target" --name "$name" --bundle "$bundle" --team "$team" --caps "$caps" --platform $kind $more || die "틀 만들기 실패"; fi
  cd "$dir" || exit 1
  if [ ! -d .git ]; then git init -q -b main && git add -A && git commit -qm "새 앱 틀: $name" && say "git 저장소를 만들었어요."; fi
  if [ $kind = web ]; then say "결과: 틀 완성 $dir"; say "다음: index.html 한 파일에 화면·모양·동작을 다 담는다. 그다음 icon → shot(보고 고치기) → repo."; exit 0; fi
  say "결과: 틀 완성 $dir (타깃 $target, 번들 $bundle, 팀 ${team:-없음})"
  say "다음: $dir/$target/ 안에 .swift 파일을 더하면 저절로 빌드에 들어가요. 그다음 icon → shot(보고 고치기) → build → install → repo."
  ;;
build)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  T="$(meta "$d" target)"; K="$(kind_of "$d")"; mkdir -p build
  [ "$K" = web ] && { say "결과: 웹 앱은 빌드할 것이 없어요. shot 으로 화면을 보면 돼요."; exit 0; }
  dest='generic/platform=iOS'; out=Release-iphoneos; [ "$K" = mac ] && { dest='generic/platform=macOS'; out=Release; }
  ram_gate
  stamp="$(date +%Y%m%d%H%M)"
  say "빌드 중… (처음엔 1~3분)"
  if ! xcodebuild -project "$T.xcodeproj" -scheme "$T" -configuration Release -destination "$dest" \
       -derivedDataPath build/dd -allowProvisioningUpdates CURRENT_PROJECT_VERSION="$stamp" build > build/build.log 2>&1; then
    grep -E "error:|Signing|provision" build/build.log | grep -v "^\s*$" | head -12
    if grep -q "No Accounts\|No account for team\|Signing for .* requires a development team" build/build.log; then
      die "서명할 계정이 없어요. 이 Mac 의 Xcode > 설정 > 계정에 Apple 계정 로그인이 필요해요."
    fi
    die "빌드 실패(자세히: $d/build/build.log)"
  fi
  app="$d/build/dd/Build/Products/$out/$T.app"
  [ -d "$app" ] || die "빌드는 끝났는데 앱 파일이 없어요: $app"
  signer="$(codesign -dvv "$app" 2>&1 | sed -n 's/^Authority=//p' | head -1)"
  say "결과: 빌드 성공 $app (판 $stamp, 서명 $signer)"
  ;;
shot|clip)
  # capture-1210: 찍기는 plop 화면 찍기(tools/appshot.mjs) 하나로. 가상 아이폰은 새로 만들지 않는다(처음 켤 때 10분 넘게 CPU 를 다 씀).
  mode="$cmd"; d="$(appdir "${1:-}")"; cd "$d" || exit 1; shift || true
  screens=""; rest=()
  while [ $# -gt 0 ]; do case "$1" in --screens) screens="${2:-}"; shift 2 || shift;; *) rest+=("$1"); shift;; esac; done
  prefix="${rest[0]:-}"; steps="${rest[1]:-}"; K="$(kind_of "$d")"
  IFS=',' read -r -a names <<< "${screens:-첫 화면}"
  shots="$d/build/shots/$(date +%m%d-%H%M%S)"
  if [ "$K" != ios ]; then [ "$mode" = clip ] && die "clip 은 아이폰 앱만 돼요. 웹·맥 앱 영상은 appshot.mjs 로 찍어요"; fi
  if [ "$K" = web ]; then
    mkdir -p "$shots"; i=0; bad=""
    for n in "${names[@]}"; do
      n="$(echo "$n" | sed 's/^ *//;s/ *$//')"; i=$((i+1))
      hash="demo"; [ -n "$screens" ] && hash="demo&screen=$(/usr/bin/python3 -c 'import sys,urllib.parse;print(urllib.parse.quote(sys.argv[1]))' "$n")"
      for v in "|390|844|light" " 어둡게|390|844|dark" " 넓은 화면|1280|800|light"; do
        IFS='|' read -r tag w h th <<< "$v"
        log="$(node "$KIT/../appshot.mjs" 보기 "$d/index.html#$hash" --w "$w" --h "$h" --dpr 2 --theme "$th" --png "$shots/$i. $n$tag.png" \
              --js "document.documentElement.scrollWidth>innerWidth?'옆으로 넘침 '+document.documentElement.scrollWidth+'>'+innerWidth:'폭 맞음'" 2>&1)" || { echo "$log" | tail -3; die "웹 화면을 못 찍었어요"; }
        echo "$log" | grep -q "옆으로 넘침" && bad="$bad$n$tag: 옆으로 넘침. "
        echo "$log" | grep -q "^오류 없음" || bad="$bad$n$tag: $(echo "$log" | sed -n '/^오류 /,$p' | head -3 | tr '\n' ' ')"
      done
    done
    finish_shots "$shots" "$prefix"
    [ -n "$bad" ] && say "고칠 것: $bad"
    exit 0
  fi
  if [ "$K" = mac ]; then
    T="$(meta "$d" target)"; mkdir -p "$shots"; ram_gate
    if ! xcodebuild -project "$T.xcodeproj" -scheme "$T" -configuration Debug -destination 'platform=macOS' -derivedDataPath build/dd-debug build > build/sim-build.log 2>&1; then
      grep -m8 "error:" build/sim-build.log; die "빌드 실패(build/sim-build.log)"
    fi
    "build/dd-debug/Build/Products/Debug/$T.app/Contents/MacOS/$T" -shots "$shots" -demo > build/shots.log 2>&1 & app=$!
    ( sleep 90; kill $app ) >/dev/null 2>&1 & guard=$!   # 안 끝나는 앱
    wait $app; rc=$?; kill $guard 2>/dev/null; wait $guard 2>/dev/null
    ls "$shots"/*.png >/dev/null 2>&1 || { tail -3 build/shots.log; die "앱이 화면을 못 남겼어요(끝난 값 $rc). App 의 init 에 Shots.runIfAsked() 가 있는지, Shots.screens 에 화면이 있는지 보세요"; }
    finish_shots "$shots" "$prefix"
    exit 0
  fi
  [ "$mode" = clip ] && [ -z "$prefix" ] && die "clip 은 plop 일 자리가 필요해요: newapp.sh clip <폴더> <drafts>/플롭-번호"
  T="$(meta "$d" target)"; B="$(meta "$d" bundle)"; mkdir -p build/shots
  ram_gate
  # 쓸 기기: 이름이 newapp-shot 인 것 → 아무도 안 쓰는 꺼진 아이폰(기본 기종 먼저). 켜진 남의 기기는 쓰지 않는다.
  sim="$(xcrun simctl list devices available -j | /usr/bin/python3 -c '
import json,sys
d=[x for k,v in json.load(sys.stdin)["devices"].items() if "iOS" in k for x in v]
own=[x for x in d if x["name"]=="newapp-shot"]
off=[x for x in d if x["state"]=="Shutdown" and x["name"].startswith("iPhone")]
plain=[x for x in off if not any(w in x["name"] for w in ("Pro","Plus","Max","mini","SE","Air")) and not x["name"].endswith("e")]
pick=(own or plain or off or [{"udid":""}])[0]
print(pick["udid"])')"
  [ -n "$sim" ] || die "쓸 수 있는 꺼진 아이폰 가상 기기가 없어요(새로 만들지 않아요). Xcode 에서 하나 받아 두면 돼요."
  booted_by_me=0
  if ! xcrun simctl list devices | grep "$sim" | grep -q Booted; then xcrun simctl boot "$sim" >/dev/null 2>&1; booted_by_me=1; fi
  off_mine() { [ $booted_by_me = 1 ] && xcrun simctl shutdown "$sim" >/dev/null 2>&1; true; }
  if ! xcodebuild -project "$T.xcodeproj" -scheme "$T" -configuration Debug -destination "id=$sim" \
       -derivedDataPath build/dd-sim build > build/sim-build.log 2>&1; then
    grep -m8 "error:" build/sim-build.log; off_mine; die "시뮬레이터 빌드 실패(build/sim-build.log)"
  fi
  xcrun simctl install "$sim" "build/dd-sim/Build/Products/Debug-iphonesimulator/$T.app" || { off_mine; die "시뮬레이터에 넣기 실패"; }
  shoot="$KIT/../appshot.mjs"
  if [ "$mode" = clip ]; then
    node "$shoot" "$prefix" 영상 "첫 화면" sim "$sim" --secs "${SECS:-6}" --steps "launch $B; wait 2500${steps:+; $steps}" | sed 's/^찍음:/결과: 영상/'
    rc=${PIPESTATUS[0]}; off_mine; [ "$rc" = 0 ] || die "영상을 찍지 못했어요"
    exit 0
  fi
  mkdir -p "$shots"; i=0
  was="$(xcrun simctl ui "$sim" appearance 2>/dev/null)"; size="$(xcrun simctl ui "$sim" content_size 2>/dev/null)"
  snap() {   # snap <화면 이름> <꼬리표>
    local a=(-demo); [ -n "$screens" ] && a+=(-screen "$1")
    xcrun simctl launch --terminate-running-process "$sim" "$B" "${a[@]}" >/dev/null 2>&1; sleep "${WAIT:-3}"
    xcrun simctl io "$sim" screenshot "$shots/$i. $1$2.png" >/dev/null 2>&1
  }
  for n in "${names[@]}"; do
    n="$(echo "$n" | sed 's/^ *//;s/ *$//')"; i=$((i+1))
    xcrun simctl ui "$sim" appearance light; snap "$n" ""
    xcrun simctl ui "$sim" appearance dark; snap "$n" " 어둡게"
    if [ $i = 1 ]; then xcrun simctl ui "$sim" appearance light; xcrun simctl ui "$sim" content_size accessibility-large; snap "$n" " 큰 글씨"; xcrun simctl ui "$sim" content_size "${size:-large}"; fi
  done
  xcrun simctl ui "$sim" appearance "${was:-light}"
  off_mine
  ls "$shots"/*.png >/dev/null 2>&1 || die "화면을 못 찍었어요"
  finish_shots "$shots" "$prefix"
  ;;
icon)
  d="$(appdir "${1:-}")"; art="${2:-}"; [ -f "$art" ] || die "아이콘 그림 파일이 없어요: ${art:-(빠짐)}"
  K="$(kind_of "$d")"; if [ "$K" = web ]; then to="$d"; else to="$d/$(meta "$d" target)/Assets.xcassets/AppIcon.appiconset"; fi
  xcrun swift "$KIT/pics.swift" icon "$art" "$to" "$K" || die "아이콘을 못 만들었어요"
  say "결과: 아이콘을 넣었어요 $to"
  ;;
install)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  T="$(meta "$d" target)"; B="$(meta "$d" bundle)"; K="$(kind_of "$d")"
  [ "$K" = web ] && die "웹 앱은 넣을 기기가 없어요. 결과에 index.html 을 '보여 줄 것' 으로 적으면 plop 화면에서 바로 열려요"
  if [ "$K" = mac ]; then
    bash "$KIT/newapp.sh" build "$d" | tail -2; app="$d/build/dd/Build/Products/Release/$T.app"; [ -d "$app" ] || exit 1
    to="/Applications/$(meta "$d" name | tr '/:' '--').app"
    [ "${NEWAPP_DRY:-}" = 1 ] && { say "결과: (시험 모드) $to 에 넣을 수 있어요. 실제로 넣지는 않았어요."; exit 0; }
    if [ -e "$to" ]; then
      [ "$(/usr/bin/defaults read "$to/Contents/Info" CFBundleIdentifier 2>/dev/null)" = "$B" ] || die "같은 이름의 다른 앱이 이미 있어요: $to"
      for pid in $(pgrep -f "^$to/Contents/MacOS/"); do kill "$pid"; done; sleep 1
    fi
    mkdir -p build/old; [ -e "$to" ] && mv "$to" "build/old/$(date +%m%d-%H%M%S).app"
    ditto "$app" "$to" || die "응용 프로그램 폴더에 넣지 못했어요: $to"
    # 사용자 화면에 창이 갑자기 뜨지 않게, 저절로 켜는 것은 메뉴 막대 앱만(뒤에서)
    if [ "$(/usr/bin/defaults read "$to/Contents/Info" LSUIElement 2>/dev/null)" = 1 ]; then open -g "$to"; say "결과: 응용 프로그램에 넣고 메뉴 막대에 켜 두었어요 $to"
    else say "결과: 응용 프로그램에 넣었어요(켜지는 않음) $to"; fi
    exit 0
  fi
  app="$d/build/dd/Build/Products/Release-iphoneos/$T.app"
  [ -d "$app" ] || { bash "$KIT/newapp.sh" build "$d" | tail -3; [ -d "$app" ] || exit 1; }
  dev="$(find_iphone)"
  [ -n "$dev" ] || die "아이폰이 이 Mac 에서 안 보여요. 아이폰이 집 와이파이에 있고 잠금이 풀려 있으면 다시 하면 돼요(밖이면 testflight)."
  udid="${dev%%	*}"; dname="${dev#*	}"
  [ "${NEWAPP_DRY:-}" = 1 ] && { say "결과: (시험 모드) $dname 이 보여 넣을 수 있어요. 실제로 넣지는 않았어요."; exit 0; }
  xcrun devicectl device install app --device "$udid" "$app" > build/install.log 2>&1 || { tail -5 build/install.log; die "아이폰에 넣기 실패(build/install.log). 개발자 모드가 꺼져 있거나 잠겨 있을 수 있어요."; }
  if xcrun devicectl device process launch --device "$udid" "$B" >> build/install.log 2>&1; then opened="켰어요"; else opened="잠겨 있어 켜지는 못했어요(홈 화면에 있어요)"; fi
  say "결과: $dname 에 넣었어요, $opened"
  ;;
publish|unpublish)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  [ "$(kind_of "$d")" = web ] || die "주소로 올리는 것은 웹 앱만 돼요"
  [ -n "${WEB_DIR:-}" ] && [ -n "${WEB_URL:-}" ] || die "웹 앱을 올릴 곳이 아직 없어요. data/newapp.env 에 WEB_DIR(올릴 폴더)와 WEB_URL(그 폴더가 열리는 https 주소)을 적으면 돼요"
  slug="$(basename "$d" | tr 'A-Z' 'a-z')"; printf '%s' "$slug" | grep -qE '^[a-z0-9][a-z0-9-]{0,40}$' || die "폴더 이름이 주소가 돼요. 영어 소문자·숫자·- 로만 지어 주세요: $slug"
  to="$WEB_DIR/$slug"; url="${WEB_URL%/}/$slug/"
  [ ! -e "$to" ] || [ "$(cat "$to/.from" 2>/dev/null)" = "$d" ] || die "같은 주소를 다른 앱이 쓰고 있어요: $url"
  if [ "$cmd" = unpublish ]; then
    [ -e "$to" ] || die "올라가 있지 않아요: $url"
    [ "${NEWAPP_DRY:-}" = 1 ] && { say "결과: (시험 모드) 내릴 수 있어요 $url"; exit 0; }
    mkdir -p build/old; mv "$to" "build/old/web-$(date +%m%d-%H%M%S)" || die "내리지 못했어요"
    say "결과: 내렸어요. 이제 $url 은 열리지 않아요"; exit 0
  fi
  [ -f index.html ] || die "index.html 이 없어요"
  rm -rf build/web; mkdir -p build/web; /usr/bin/python3 "$KIT/webcopy.py" "$d" build/web || die "파일을 모으지 못했어요"
  grep -rlE '/Users/|https?://(127\.0\.0\.1|localhost)' build/web | head -3 | grep . && die "이 Mac 안에서만 통하는 주소나 폴더 이름이 들어 있어요. 빼고 다시 올려 주세요"
  printf '%s' "$d" > build/web/.from
  [ "${NEWAPP_DRY:-}" = 1 ] && { say "결과: (시험 모드) $url 로 올릴 수 있어요. 실제로 올리지는 않았어요."; exit 0; }
  mkdir -p "$WEB_DIR" build/old; [ -e "$to" ] && mv "$to" "build/old/web-$(date +%m%d-%H%M%S)"
  mv build/web "$to" || die "올리지 못했어요"
  # 이 Mac 의 옛 주소 기억을 거치지 않고 바깥에서 열린 글을 견준다(Cloudflare 는 </body> 앞에 제 확인 글을 끼운다)
  for i in 1 2 3 4 5; do curl -fsSL -m 15 --doh-url https://1.1.1.1/dns-query "$url" 2>/dev/null | /usr/bin/python3 -c 'import sys; sys.exit(not sys.stdin.buffer.read().startswith(open(sys.argv[1],"rb").read().rsplit(b"</body>",1)[0]))' "$to/index.html" && { say "결과: 올렸어요. 주소를 아는 사람은 누구나 열 수 있어요 $url"; exit 0; }; sleep 2; done
  die "파일은 놓았는데 바깥 주소가 안 열려요: $url"
  ;;
repo)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  git add -A; git diff --cached --quiet || git commit -qm "$(meta "$d" name) 업데이트"
  if [ "${NEWAPP_DRY:-}" = 1 ]; then gh api user -q .login >/dev/null 2>&1 && say "결과: (시험 모드) GitHub 로그인 확인, 저장소는 만들지 않았어요." || die "GitHub 로그인이 안 돼 있어요"; exit 0; fi
  if git remote get-url origin >/dev/null 2>&1; then
    git push -q -u origin HEAD 2>&1 | tail -3; say "결과: 올림 $(git remote get-url origin)"
  else
    owner="$(gh api user -q .login 2>/dev/null)" || die "GitHub 로그인이 안 돼 있어요(gh auth login)"
    slug="$(basename "$d")"
    gh repo create "$owner/$slug" --private --source . --push >/dev/null 2>&1 || die "저장소 만들기 실패(이름이 이미 있을 수 있어요: $owner/$slug)"
    say "결과: 비공개 저장소 https://github.com/$owner/$slug"
  fi
  ;;
testflight)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  [ "$(kind_of "$d")" = ios ] || die "TestFlight 는 아이폰 앱만 돼요"
  T="$(meta "$d" target)"; team="$(meta "$d" team)"; mkdir -p build/tf
  ram_gate
  stamp="$(date +%Y%m%d%H%M)"
  cat > build/tf/export.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>upload</string>
<key>teamID</key><string>$team</string>
<key>signingStyle</key><string>automatic</string>
<key>manageAppVersionAndBuildNumber</key><false/>
</dict></plist>
EOF
  rm -rf build/tf/app.xcarchive build/tf/export
  xcodebuild -project "$T.xcodeproj" -scheme "$T" -configuration Release -destination 'generic/platform=iOS' \
    -derivedDataPath build/tf/dd -archivePath build/tf/app.xcarchive -allowProvisioningUpdates \
    CURRENT_PROJECT_VERSION="$stamp" archive > build/tf/archive.log 2>&1 || { grep -m6 "error:" build/tf/archive.log; die "묶기(archive) 실패"; }
  if ! xcodebuild -exportArchive -archivePath build/tf/app.xcarchive -exportOptionsPlist build/tf/export.plist \
       -exportPath build/tf/export -allowProvisioningUpdates > build/tf/export.log 2>&1; then
    if grep -qiE "no suitable application records|app record|Could not find .*App Store Connect" build/tf/export.log; then
      die "App Store Connect 에 이 앱($(meta "$d" bundle))이 아직 없어요. 앱을 한 번 등록해야 TestFlight 로 올라가요."
    fi
    grep -m6 -i "error" build/tf/export.log; die "올리기 실패(build/tf/export.log)"
  fi
  say "결과: TestFlight 에 올렸어요(빌드 $stamp). 10~20분 뒤 아이폰 TestFlight 앱에 떠요."
  ;;
status)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  cat .newapp.json; echo
  echo "원격: $(git remote get-url origin 2>/dev/null || echo 없음)"
  echo "아이폰: $(find_iphone | cut -f2 | sed 's/^$/안 보임/')"
  ;;
*)
  sed -n '2,14p' "$0"; exit 2;;
esac
