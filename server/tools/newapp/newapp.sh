#!/bin/bash
# 새 아이폰 앱을 이 Mac 에서 처음부터 끝까지: 틀 만들기 → 빌드(서명) → 시뮬레이터 화면 찍기 → 아이폰에 넣기 → GitHub 비공개 저장소 → TestFlight
#
#   bash newapp.sh create  <slug> "<보이는 이름>" [--caps homekit,push,...] [--dir 폴더]
#   bash newapp.sh build   [폴더]      실기기용 Release 빌드(자동 서명, 새 App ID·프로파일도 알아서)
#   bash newapp.sh shot    [폴더] [<drafts>/플롭-번호]   가상 아이폰에서 켜고 화면을 찍음 → 폴더/build/shots/*.png
#                                     (plop 일 번호를 주면 plop 화면 찍기로 '후' 사진도 만들어 결과에 저절로 붙음)
#   bash newapp.sh clip    [폴더] <drafts>/플롭-번호 ["걸음; 걸음"]   켜지는 모습부터 짧은 영상(SECS=6) → 결과에 저절로 붙음
#   bash newapp.sh install [폴더]      이 Mac 에서 보이는 아이폰(케이블·같은 와이파이)에 넣고 켬
#   bash newapp.sh repo    [폴더]      GitHub 비공개 저장소를 만들고 올림(이미 있으면 push)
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
case "$cmd" in
create)
  slug="${1:-}"; name="${2:-}"; shift 2 2>/dev/null || true
  [ -n "$slug" ] && [ -n "$name" ] || die "쓰는 법: create <slug> \"보이는 이름\" [--caps a,b] [--dir 폴더]"
  [[ "$slug" =~ ^[a-z][a-z0-9-]*$ ]] || die "slug 는 소문자 영문으로 시작하는 영문·숫자·- 만 돼요: $slug"
  caps=""; dir="$APPS_DIR/$slug"
  while [ $# -gt 0 ]; do case "$1" in --caps) caps="$2"; shift 2;; --dir) dir="$2"; shift 2;; *) shift;; esac; done
  target="$(/usr/bin/python3 -c 'import sys;print("".join(p[:1].upper()+p[1:] for p in sys.argv[1].split("-")))' "$slug")"
  bundle="$BUNDLE_PREFIX.$(echo "$slug" | tr -d '-')"
  team="$(find_team)"
  [ -z "$team" ] && say "알림: Xcode 에 로그인된 개발자 팀을 못 찾았어요. 빌드 전에 Xcode > 설정 > 계정에서 로그인이 필요해요."
  if [ -e "$dir/.newapp.json" ]; then say "이미 있는 앱이에요: $dir"; else
    [ -e "$dir" ] && [ -n "$(ls -A "$dir" 2>/dev/null)" ] && die "폴더가 이미 있고 비어 있지 않아요: $dir (다른 slug 나 --dir 을 쓰세요)"
  fi
  mkdir -p "$dir"
  /usr/bin/python3 "$KIT/gen_project.py" --dir "$dir" --target "$target" --name "$name" --bundle "$bundle" --team "$team" --caps "$caps" || die "틀 만들기 실패"
  cd "$dir" || exit 1
  if [ ! -d .git ]; then git init -q -b main && git add -A && git commit -qm "새 앱 틀: $name" && say "git 저장소를 만들었어요."; fi
  say "결과: 틀 완성 $dir (타깃 $target, 번들 $bundle, 팀 ${team:-없음})"
  say "다음: $dir/$target/ 안에 .swift 파일을 더하면 저절로 빌드에 들어가요. 그다음 build → shot → install."
  ;;
build)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  T="$(meta "$d" target)"; mkdir -p build
  ram_gate
  stamp="$(date +%Y%m%d%H%M)"
  say "빌드 중… (처음엔 새 App ID·프로파일을 만드느라 1~3분)"
  if ! xcodebuild -project "$T.xcodeproj" -scheme "$T" -configuration Release -destination 'generic/platform=iOS' \
       -derivedDataPath build/dd -allowProvisioningUpdates CURRENT_PROJECT_VERSION="$stamp" build > build/build.log 2>&1; then
    grep -E "error:|Signing|provision" build/build.log | grep -v "^\s*$" | head -12
    if grep -q "No Accounts\|No account for team\|Signing for .* requires a development team" build/build.log; then
      die "서명할 계정이 없어요. 이 Mac 의 Xcode > 설정 > 계정에 Apple 계정 로그인이 필요해요."
    fi
    die "빌드 실패(자세히: $d/build/build.log)"
  fi
  app="$d/build/dd/Build/Products/Release-iphoneos/$T.app"
  [ -d "$app" ] || die "빌드는 끝났는데 앱 파일이 없어요: $app"
  signer="$(codesign -dvv "$app" 2>&1 | sed -n 's/^Authority=//p' | head -1)"
  say "결과: 빌드 성공 $app (판 $stamp, 서명 $signer)"
  ;;
shot|clip)
  # capture-1210: 찍기는 plop 화면 찍기(tools/appshot.mjs) 하나로. 가상 아이폰은 새로 만들지 않는다(처음 켤 때 10분 넘게 CPU 를 다 씀).
  mode="$cmd"; d="$(appdir "${1:-}")"; cd "$d" || exit 1
  prefix="${2:-}"; steps="${3:-}"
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
  xcrun simctl launch "$sim" "$B" >/dev/null 2>&1
  sleep 4
  out="build/shots/$(date +%m%d-%H%M%S).png"
  xcrun simctl io "$sim" screenshot "$out" >/dev/null 2>&1
  [ -f "$out" ] || { off_mine; die "화면을 못 찍었어요"; }
  [ -n "$prefix" ] && node "$shoot" "$prefix" 후 "첫 화면" file "$d/$out" >/dev/null
  off_mine
  say "결과: 화면 $d/$out"
  ;;
install)
  d="$(appdir "${1:-}")"; cd "$d" || exit 1
  T="$(meta "$d" target)"; B="$(meta "$d" bundle)"
  app="$d/build/dd/Build/Products/Release-iphoneos/$T.app"
  [ -d "$app" ] || { "$0" build "$d" | tail -3; [ -d "$app" ] || exit 1; }
  dev="$(find_iphone)"
  [ -n "$dev" ] || die "아이폰이 이 Mac 에서 안 보여요. 아이폰이 집 와이파이에 있고 잠금이 풀려 있으면 다시 하면 돼요(밖이면 testflight)."
  udid="${dev%%	*}"; dname="${dev#*	}"
  [ "${NEWAPP_DRY:-}" = 1 ] && { say "결과: (시험 모드) $dname 이 보여 넣을 수 있어요. 실제로 넣지는 않았어요."; exit 0; }
  xcrun devicectl device install app --device "$udid" "$app" > build/install.log 2>&1 || { tail -5 build/install.log; die "아이폰에 넣기 실패(build/install.log). 개발자 모드가 꺼져 있거나 잠겨 있을 수 있어요."; }
  if xcrun devicectl device process launch --device "$udid" "$B" >> build/install.log 2>&1; then opened="켰어요"; else opened="잠겨 있어 켜지는 못했어요(홈 화면에 있어요)"; fi
  say "결과: $dname 에 넣었어요, $opened"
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
  sed -n '2,12p' "$0"; exit 2;;
esac
