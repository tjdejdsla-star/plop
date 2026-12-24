#!/bin/sh
# 화면의 단추를 모두 찾아 하나씩 세 번 눌러 보고, 무슨 일이 일어났는지 표로 남긴다. 연습용 plop 에만 붙는다.
#   tools/press.sh mac home thread/3        Mac 앱. 쓰는 사람의 마우스와 화면은 건드리지 않는다
#   tools/press.sh phone home settings/ai   아이폰 앱(시뮬레이터)
#   tools/press.sh trap                     도구가 믿을 만한지: 일부러 망가뜨린 단추들을 모두 잡아내는지
#   tools/press.sh trap-phone
# 결과: apple/build/press/<mac|phone>/<화면>.md, 이상한 것만 모은 나쁨.md
# 바꿀 수 있는 것: NOBUILD=1(짓지 않기)  ONLY=글,글(이름에 그 글이 든 것만. 앞의 표에서 그 줄만 바뀐다. "더 보기 › 고정"처럼 길로 적으면 거기까지 열고 그것만)  SKIP=글,글(그 글이 든 것은 빼고)  MORE=1(앞의 표에 이어서. 끊긴 화면을 마저 누른다)  ALL=1(똑같이 생긴 줄도 모두)  FRAME=1(왼쪽 메뉴와 아래 탭도)
#   ROUNDS=3  WORKERS=3(Mac 에서 함께 누르는 앱의 수)  LOOK=dark  SIMS=2(시뮬레이터 두 자리)  WORDS=en  SIZE=900x700  TEXT=accessibility1  WORLD="--many"(연습용 plop 의 인자)
#   EXTRA="-typed 멈추기"(앱의 인자. 찾기 화면에 그 말을 쳐 둔 채로 연다)
# PLOP_DEMO 에 연습용 plop 의 자리를 준다. 화면의 주소는 PlopScreens 의 Place 다.
#
# 누르는 법: 처음 모습으로 되돌리고, 가운데 · 왼쪽 끝 · 오른쪽 끝을 한 번씩 진짜로 누른다. 앱은 끄지 않고 화면만 새로 연다.
# 그래서 두 번째부터 안 되는 것, 가려진 것, 글자 위만 눌리는 것이 드러난다.
cd "$(dirname "$0")/.." || exit 1
kind=$1
here="tools/press"
out="${OUT:-$PWD/build/press}"  # OUT 을 달리 주면 돌고 있는 다른 누르기와 섞이지 않는다
case "$out" in /*) ;; *) out="$PWD/$out" ;; esac  # 시뮬레이터 안의 앱에 넣는 것은 온 길로 적어야 찾는다
demo="${PLOP_DEMO:-../windows/target/debug/examples/demo}"
[ -x "$demo" ] || { echo "연습용 plop 이 없어요. PLOP_DEMO 에 그 자리를 적어 주세요."; exit 1; }
mkdir -p "$out"
[ $# -gt 0 ] && shift

newer() { # 지은 것 소스… : 소스가 더 새것이면 참
    made=$1
    shift
    [ ! -e "$made" ] || [ -n "$(find "$@" -newer "$made" -type f | head -1)" ]
}

hand_mac() { # 앱에 끼울 손
    newer "$out/hand.dylib" $here/mac || return 0
    xcrun clang -c -fobjc-arc -Wall -target arm64-apple-macosx26.0 $here/mac/start.m -o "$out/start.o" &&
        xcrun swiftc -swift-version 5 -Onone -emit-library -target arm64-apple-macosx26.0 -module-name Hand -suppress-warnings \
            $here/mac/*.swift "$out/start.o" -framework AppKit -framework ApplicationServices -o "$out/hand.dylib"
}

ready_phone() { # 앱… : 시뮬레이터를 켜고 넣는다. phone, runner 를 채운다
    phone=$(tools/shot.sh boot "$@" | tail -1)
    [ -n "$phone" ] || { echo "시뮬레이터를 켜지 못했어요."; exit 1; }
    if newer "$out/ear.dylib" $here/ear; then
        xcrun -sdk iphonesimulator clang -dynamiclib -fobjc-arc -fmodules -Wall -target arm64-apple-ios26.0-simulator $here/ear/Ear.m \
            -framework UIKit -framework QuartzCore -o "$out/ear.dylib" || exit 1
    fi
}

build_runner() { # 누르는 쪽(XCUITest)과 함정 앱
    runner=$(ls build/dd-press/Build/Products/*.xctestrun 2>/dev/null | head -1)
    # 시뮬레이터 줄에 선 채로 지으면 짓는 줄과 서로 기다린다
    [ -z "$SLOT" ] || return 0
    newer "${runner:-없음}" $here/phone $here/trap $here/Press.xcodeproj || return 0
    rm -f build/dd-press/Build/Products/*.xctestrun
    tools/gate.sh xcodebuild -quiet -project $here/Press.xcodeproj -scheme press -configuration Debug -destination "generic/platform=iOS Simulator" \
        -derivedDataPath build/dd-press ARCHS=arm64 COMPILER_INDEX_STORE_ENABLE=NO build-for-testing > build/press.log 2>&1 || {
        grep -E "error:" build/press.log | cut -c1-250 | sort -u | head -20
        exit 1
    }
    runner=$(ls build/dd-press/Build/Products/*.xctestrun | head -1)
    # 그대로 두면 누르는 동안의 화면을 모두 찍어 시뮬레이터에 남긴다(한 번에 1GB 까지)
    for set in "PreferredScreenCaptureFormat screenshots" "SystemAttachmentLifetime keepNever"; do /usr/libexec/PlistBuddy -c "Set :press:$set" "$runner" || exit 1; done
}

name_of() { /usr/libexec/PlistBuddy -c "Print CFBundleIdentifier" "$1/Info.plist"; }

# 시뮬레이터는 사진 찍기(tools/shot.sh)와 같은 줄에 선다. 지을 것을 다 지어 놓고 서고, 화면 하나마다 줄을 놓는다
line_up() {
    if [ -z "$SLOT" ]; then
        for place in "${@:-trap}"; do
            GATE=sim PLOP_GATE=${SIMS:-1} BUILT=1 tools/gate.sh tools/press.sh "$kind" "$place" || bad=1
        done
        exit ${bad:-0}
    fi
    unset GATE PLOP_GATE
}

go() { # 갈래 앱 나머지…
    way=$1 app=$2
    shift 2
    python3 $here/press.py "$way" --app "$app" --demo "$demo" --out "$out" --rounds "${ROUNDS:-3}" --workers "${WORKERS:-3}" \
        ${ALL:+--all} ${FRAME:+--frame} ${ONLY:+--only "$ONLY"} ${MORE:+--more} ${SKIP:+--skip "$SKIP"} --look "${LOOK:-light}" --words "${WORDS:-ko}" --size "${SIZE:-1240x820}" \
        --text "${TEXT:-large}" ${WORLD:+"--world=$WORLD"} ${EXTRA:+"--extra=$EXTRA"} "$@"
}

case "$kind" in
mac)
    [ -n "$NOBUILD$APP" ] || tools/build.sh mac || exit 1
    hand_mac || exit 1
    go mac "${APP:-build/dd/Build/Products/Debug/plop.app}" --hand "$out/hand.dylib" "$@"
    ;;
trap)
    hand_mac || exit 1
    if newer "$out/trap-mac" $here/trap; then
        xcrun swiftc -swift-version 5 -parse-as-library -target arm64-apple-macosx26.0 $here/trap/Trap.swift $here/trap/TrapMac.swift -o "$out/trap-mac" || exit 1
    fi
    go trap "$out/trap-mac" --hand "$out/hand.dylib" --size 700x760 trap
    ;;
phone)
    [ -n "$NOBUILD$APP$BUILT" ] || tools/build.sh phone || exit 1
    app="${APP:-build/dd/Build/Products/Debug-iphonesimulator/plop phone.app}"
    build_runner
    line_up "$@"
    ready_phone "$app"
    go phone "$app" --app-id "$(name_of "$app")" --hand "$out/ear.dylib" --runner "$runner" --device "$phone" "$@"
    ;;
trap-phone)
    build_runner
    line_up
    app="build/dd-press/Build/Products/Debug-iphonesimulator/trap.app"
    ready_phone "$app"
    go trap-phone "$app" --app-id "$(name_of "$app")" --hand "$out/ear.dylib" --runner "$runner" --device "$phone" trap
    ;;
*) sed -n '2,15p' "$0" ;;
esac
