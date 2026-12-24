#!/bin/sh
# 화면 찍기. 창을 보이지 않는 층에 띄워 찍으므로 일하는 화면을 가리지 않고 초점도 가져가지 않는다.
#   tools/shot.sh mac [쪽…]      갤러리를 Mac 에서. 쪽을 안 적으면 모두
#   tools/shot.sh phone [쪽…]    갤러리를 아이폰 시뮬레이터에서. 다른 자리가 쓰고 있으면 차례를 기다린다
#   tools/shot.sh check [phone]  한글 조합, 자라는 높이, 치는 빠르기, 대화가 맨 아래에 머무는지를 살핀다
#   tools/shot.sh press          Mac 에서 메뉴, 되묻기, 되돌리기, 너비 끌기를 실제로 눌러 살핀다
#   tools/shot.sh clean          이 도구가 만든 시뮬레이터를 모두 지운다
# 바꿀 수 있는 것: LOOK="light dark"  TEXT=large(또는 xxxLarge, accessibility1…)  SIZE=1180x800  WAIT=2  WORDS=ko(또는 en)
#   EXTRA="-focus YES -typed 글" 은 대화 쪽의 입력칸에 초점과 글을 준다. 아이폰은 글자판이 올라온다.
#   LIVELY=9 는 물이 돌게 두었다가 그 초 뒤에 찍는다(Mac). home 은 저절로, 옆에 결과를 연 홈(result/N)은 이것을 준다.
#   NOBUILD=1 은 새로 짓지 않는다. APP=…/plop.app 은 갤러리 대신 그 앱을 찍는다.
#   그때 쪽은 화면의 주소다(home, turns, thread/3, settings/ai — PlopScreens 의 Place). EXTRA="-port 8901" 이면 연습용
#   plop(tools/demo.sh)의 자료로, 아니면 지어낸 자료(Plop.sample)로 찍는다.
# 사진은 apple/build/shots/<mac|phone>/<쪽>-<모습>.png
#
# 이 Mac 에서 확인한 것
#   유리는 화면 서버가 그려서 cacheDisplay 는 빈 그림을 준다. ImageRenderer 는 유리는 그리지만 글 상자와
#   도는 고리처럼 AppKit 으로 만든 것을 그리지 못한다. 그래서 진짜 창을 찍는다.
#   화면 밖(x=-9000)에 둔 창은 이 macOS 에서 찍히지 않는다("could not create image from window").
#   그래서 배경 그림보다도 아래 층에 깐다. 눈에는 보이지 않고, 눌리지도 않고, 창 번호로는 온전히 찍힌다.
#   screencapture 는 부른 쪽에 화면 기록 허용이 있어야 한다. 없으면 허용을 묻는 창이 뜨므로 먼저 확인하고 멈춘다.
#   유리는 앱이 앞에 있을 때와 물러나 있을 때(납작한 회색) 다르게 그려진다. 찍는 앱은 언제나 앞에 있는 모습으로
#   맞춰 두었고, 물러난 모습은 EXTRA="-front NO" 로 찍는다. 앱은 앞에 나설 수 없게 켜서 초점을 가져갈 길이 없다.
#   시뮬레이터는 Simulator 앱을 열지 않고 뒤에서만 켠다. 화면이 뜨지 않고 다른 시뮬레이터도 건드리지 않는다.
cd "$(dirname "$0")/.." || exit 1
kind=$1
# 시뮬레이터는 한 대가 2GB 를 쓴다. 자리마다 만들지 않고 둘을 돌려 쓴다
if [ -z "$SLOT" ] && { [ "$kind" = phone ] || [ "$1 $2" = "check phone" ]; }; then
    GATE=sim PLOP_GATE=${SIMS:-2} exec tools/gate.sh tools/shot.sh "$@"
fi
unset GATE PLOP_GATE
[ $# -gt 0 ] && shift
name="plop-new-sim-${SLOT:-1}"
out="build/shots/$kind"
every="tones type icons buttons marks list settings inputs menu waiting talk long split"

# simctl 은 가끔 끝나지 않아 뒤에 선 사람까지 세운다. 적힌 초까지만 기다린다.
sim() {
    secs=$1
    shift
    perl -e 'alarm shift; exec @ARGV' "$secs" xcrun simctl "$@"
}

device() { xcrun simctl list devices | sed -n "s/^ *$name (\([0-9A-F-]*\)).*/\1/p" | head -1; }

build() { # 받을곳
    [ -n "$NOBUILD$APP" ] && return 0
    mkdir -p build
    tools/gate.sh xcodebuild -quiet -project tools/shot/Shot.xcodeproj -scheme shot -destination "$1" \
        -derivedDataPath build/dd-shot CODE_SIGNING_ALLOWED=NO build > build/shot.log 2>&1 && return 0
    grep -E "error:" build/shot.log | sort -u | head -40
    return 1
}

each() { # 찍는함수 쪽…
    snap=$1
    shift
    # shellcheck disable=SC2086
    [ $# -gt 0 ] || set -- $every
    for page; do
        for look in ${LOOK:-light dark}; do
            file="$out/$(echo "$page" | tr '/? ' '---')-$look${TEXT:+-$TEXT}${WORDS:+-$WORDS}.png"
            $snap "$page" "$look" "$file" && echo "apple/$file"
        done
    done
}

# 쪽의 이름에는 빈칸이 있을 수 있어(room/빵집 주문 페이지) 따로 준다
args() { echo "-look $1 -text ${TEXT:-large} -size ${SIZE:-1180x800} -AppleLanguages (${WORDS:-ko}) $EXTRA"; }

snap_mac() {
    log="build/shots/run.txt"
    # 첫 화면의 물방울은 돌아야 맺힌다. 그동안은 눈에 보이지 않게 비운 창으로 앞에 둔다(Shot.swift 의 live)
    lively=$LIVELY
    [ -z "$lively" ] && [ "$1" = home ] && lively=9
    # shellcheck disable=SC2046,SC2086
    "$bin" -shot "$1" $(args "$2") ${lively:+-lively $lively} > "$log" 2>&1 &
    pid=$!
    tries=0
    until grep -q "^window" "$log" || [ $tries -gt 50 ]; do sleep 0.1; tries=$((tries + 1)); done
    sleep "${WAIT:-1.5}"
    [ -n "$lively" ] && sleep "$lively"
    screencapture -o -x -l "$(sed -n 's/^window //p' "$log")" "$3"
    code=$?
    kill $pid 2>/dev/null
    wait $pid 2>/dev/null
    return $code
}

snap_phone() {
    # shellcheck disable=SC2046
    sim 60 launch --terminate-running-process "$phone" "$id" -shot "$1" $(args "$2") > /dev/null &&
        sleep "${WAIT:-2}" && sim 30 io "$phone" screenshot --type=png "$3" > /dev/null 2>&1
}

# 시뮬레이터를 켜고 앱을 넣는다. phone 과 id 를 채운다.
ready_phone() {
    build "generic/platform=iOS Simulator" || return 1
    app="${APP:-build/dd-shot/Build/Products/Debug-iphonesimulator/shot.app}"
    id=$(/usr/libexec/PlistBuddy -c "Print CFBundleIdentifier" "$app/Info.plist")
    phone=$(device)
    if [ -z "$phone" ]; then
        model=$(xcrun simctl list devicetypes | grep -E "iPhone [0-9]+ Pro \(" | sort -k2,2nr | head -1 | sed 's/.*(\(.*\))/\1/')
        phone=$(xcrun simctl create "$name" "$model" 2>/dev/null) || return 1
    fi
    # 멎어 있으면 한 번 껐다 켠다
    until sim 150 bootstatus "$phone" -b > /dev/null 2>&1 && sim 90 install "$phone" "$app"; do
        [ -n "$again" ] && {
            echo "시뮬레이터가 대답하지 않아요: $name" >&2
            return 1
        }
        again=1
        sim 60 shutdown "$phone" > /dev/null 2>&1
    done
    sim 20 status_bar "$phone" override --time 9:41 --batteryState charged --batteryLevel 100 --cellularBars 4 --wifiBars 3 2>/dev/null
    return 0
}

case "$kind" in
mac)
    swift -e 'import CoreGraphics; exit(CGPreflightScreenCaptureAccess() ? 0 : 1)' || {
        echo "이 셸을 켠 앱에 화면 기록 허용이 없어요. 허용을 묻는 창이 뜨지 않게 여기서 멈춰요."
        exit 1
    }
    build "platform=macOS,arch=arm64" || exit 1
    app="${APP:-build/dd-shot/Build/Products/Debug/shot.app}"
    bin="$app/Contents/MacOS/$(/usr/libexec/PlistBuddy -c "Print CFBundleExecutable" "$app/Contents/Info.plist")"
    mkdir -p "$out"
    each snap_mac "$@"
    ;;
phone)
    ready_phone || exit 1
    mkdir -p "$out"
    each snap_phone "$@"
    ;;
boot)
    # 누르는 도구(tools/press.sh)가 부른다. 시뮬레이터를 켜고 앱을 넣은 뒤 그 번호를 말한다
    APP=$1
    ready_phone || exit 1
    echo "$phone"
    ;;
check)
    if [ "$1" = phone ]; then
        ready_phone && xcrun simctl launch --console --terminate-running-process "$phone" "$id" -shot check
    else
        build "platform=macOS,arch=arm64" && build/dd-shot/Build/Products/Debug/shot.app/Contents/MacOS/shot -shot check -size 500x700
    fi
    ;;
press)
    build "platform=macOS,arch=arm64" && build/dd-shot/Build/Products/Debug/shot.app/Contents/MacOS/shot -shot press -size 900x600
    ;;
clean)
    xcrun simctl list devices | sed -n "s/^ *plop-new-sim-[0-9]* (\([0-9A-F-]*\)).*/\1/p" | while read -r phone; do
        xcrun simctl shutdown "$phone" 2>/dev/null
        xcrun simctl delete "$phone"
    done
    ;;
*) sed -n '2,12p' "$0" ;;
esac
