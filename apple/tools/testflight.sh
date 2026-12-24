#!/bin/sh
# 아이폰 앱을 서명해 지어 TestFlight 에 올린다. App Store Connect 에 그 이름표(PLOP_ID)의 앱이 있어야 한다.
#   tools/testflight.sh [이름=값 …]      보기: tools/testflight.sh DEVELOPMENT_TEAM=ABCDE12345 PLOP_NAME="plop 3"
#   KEEP=1 이면 올리지 않고 짓기만       BUILD=202610151420 이면 그 번호로(없으면 지금 때)
# 이름표와 팀은 Config/Local.xcconfig 에 적어 두어도 된다. 내부 시험용으로만 올라간다.
cd "$(dirname "$0")/.." || exit 1
out="build/flight"
log="$out/log.txt"
mkdir -p "$out"
rm -rf "$out/plop.xcarchive" "$out/export"
number="${BUILD:-$(date +%Y%m%d%H%M)}"

fail() { # 말
    grep -E "error:|error " "$log" | sort -u | head -20
    echo "$1 전체 기록: apple/$log"
    exit 1
}

tools/words.py check || exit 1
tools/gate.sh xcodebuild -quiet -project Plop.xcodeproj -scheme phone -configuration Release -destination "generic/platform=iOS" \
    -derivedDataPath "$out/dd" -archivePath "$out/plop.xcarchive" -skipMacroValidation -skipPackagePluginValidation \
    -allowProvisioningUpdates COMPILER_INDEX_STORE_ENABLE=NO CURRENT_PROJECT_VERSION="$number" "$@" archive > "$log" 2>&1 || fail "짓지 못했어요."
app=$(ls -d "$out"/plop.xcarchive/Products/Applications/*.app | head -1)
echo "지음: $number, $(du -sh "$app" | cut -f1)"
[ -n "$KEEP" ] && exit 0

cat > "$out/export.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>method</key><string>app-store-connect</string>
<key>destination</key><string>upload</string>
<key>signingStyle</key><string>automatic</string>
<key>manageAppVersionAndBuildNumber</key><false/>
<key>testFlightInternalTestingOnly</key><true/>
</dict></plist>
PLIST
xcodebuild -exportArchive -archivePath "$out/plop.xcarchive" -exportOptionsPlist "$out/export.plist" -exportPath "$out/export" \
    -allowProvisioningUpdates > "$log" 2>&1 || fail "올리지 못했어요."
echo "올림: $number. 10~20분 뒤 TestFlight 앱에 떠요."
