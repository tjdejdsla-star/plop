#!/bin/sh
# 짓고 시험하기. 잘못된 줄만 추려 보여 준다.
#   tools/build.sh mac            Mac 앱
#   tools/build.sh phone          아이폰 앱(시뮬레이터)
#   tools/build.sh pkg            함께 쓰는 꾸러미를 Mac 과 아이폰 둘 다로
#   tools/build.sh test [이름]    꾸러미 시험(이름을 주면 그것만: PlopWaterTests, PlopDataTests/JSONTests)
# RELEASE=1 이면 배포할 때처럼 짓는다. 지은 것은 apple/build/ 아래에.
cd "$(dirname "$0")/.." || exit 1
out="build"
mkdir -p "$out"
conf=$([ -n "$RELEASE" ] && echo Release || echo Debug)
log="$out/$1.log"

# 시스템 모듈을 미리 지어 둔 것은 자리마다 똑같다. 한 벌만 두고 나눠 쓴다(자리 하나에 1GB 가 준다)
share() { # 지은 것을 둘 곳
    for part in SDKExplicitPrecompiledModules ModuleCache.noindex SDKStatCaches.noindex; do
        kept="${TMPDIR:-/tmp}/plop-modules/$part"
        mkdir -p "$1" "$kept"
        [ -e "$1/$part" ] || ln -s "$kept" "$1/$part"
    done
}

run() {
    tools/gate.sh tools/watch.sh "$@" > "$log" 2>&1
    code=$?
    # 멎어서 끝냈으면 한 번 더. 지어 둔 것이 남아 있어 금방이다
    [ $code -eq 75 ] && { tools/gate.sh tools/watch.sh "$@" > "$log" 2>&1; code=$?; }
    if [ $code -ne 0 ]; then
        grep -E "(error|fatal error):|✘|\*\* .* FAILED|xcodebuild: error|recorded an issue" "$log" | sort -u | head -60
        echo "실패($code). 전체 기록: apple/$log"
    fi
    return $code
}

app() { # 이름표 받을곳
    run xcodebuild -quiet -project Plop.xcodeproj -scheme "$1" -configuration "$conf" -destination "$2" \
        -derivedDataPath "$out/dd" -skipMacroValidation -skipPackagePluginValidation CODE_SIGNING_ALLOWED="${SIGN:-NO}" COMPILER_INDEX_STORE_ENABLE=NO build
}

share "$out/dd"
share "$out/dd-pkg"
sim="generic/platform=iOS Simulator"
tools/words.py
case "$1" in
mac) app mac "platform=macOS,arch=arm64" && echo "됨: apple/$out/dd/Build/Products/$conf/plop.app" ;;
phone) app phone "$sim" && echo "됨: apple/$out/dd/Build/Products/$conf-iphonesimulator/plop phone.app" ;;
pkg)
    cd Plop || exit 1
    log="../$out/pkg.log"
    for to in "platform=macOS,arch=arm64" "$sim"; do
        ../tools/gate.sh ../tools/watch.sh xcodebuild -quiet -scheme PlopScreens -destination "$to" -derivedDataPath "../$out/dd-pkg" CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=NO build > "$log" 2>&1 || {
            grep -E "error:" "$log" | sort -u | head -60
            echo "실패: $to"
            exit 1
        }
    done
    echo "됨"
    ;;
test)
    cd Plop || exit 1
    log="../$out/test.log"
    only=$([ -n "$2" ] && echo "-only-testing:$2")
    ../tools/gate.sh xcodebuild -quiet -scheme Plop-Package -destination "platform=macOS,arch=arm64" -derivedDataPath "../$out/dd-pkg" ${only:+"$only"} COMPILER_INDEX_STORE_ENABLE=NO test > "$log" 2>&1
    code=$?
    grep -E "error:" "$log" | sort -u | head -60
    counted=$(ls -td "../$out"/dd-pkg/Logs/Test/*.xcresult 2>/dev/null | head -1)
    [ -n "$counted" ] && xcrun xcresulttool get test-results summary --path "$counted" 2>/dev/null | python3 -c '
import json, sys
all = json.load(sys.stdin)
print("시험", all["totalTestCount"], "통과", all["passedTests"], "실패", all["failedTests"], "건너뜀", all["skippedTests"])
for bad in all.get("testFailures", []):
    print("✘", bad.get("targetName"), bad.get("testName"), "—", bad.get("failureText", "")[:300])'
    [ $code -eq 0 ] && echo "됨" || echo "실패($code). 전체 기록: apple/$out/test.log"
    exit $code
    ;;
*) sed -n '2,9p' "$0" ;;
esac
