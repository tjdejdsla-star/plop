#!/bin/sh
# Mac 앱 안에 본체(plop-core)와 그것을 늘 켜 두는 부속의 이름표(LaunchAgents)를 넣는다. 켜는 것은 앱이 한다(Mac/core.plist).
# 본체를 짓는 데는 시간이 걸리므로, 화면만 고칠 때는 PLOP_CORE=파일 로 이미 지은 것을 주거나 PLOP_CORE=none 으로 건너뛴다.
set -e
inside="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH"
if [ "$PLOP_CORE" = none ] || { [ -z "$PLOP_CORE" ] && [ "$CONFIGURATION" = Debug ]; }; then
    exit 0
fi
if [ -z "$PLOP_CORE" ]; then
    built="${CARGO_TARGET_DIR:-$SRCROOT/build/core}"
    # Xcode 가 물려주는 환경(SDK 자리, 도구 자리)은 앱의 것이라, 본체는 깨끗한 환경에서 짓는다
    env -i HOME="$HOME" PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" CARGO_TARGET_DIR="$built" PLOP_VERSION="$MARKETING_VERSION" \
        cargo build --release --manifest-path "$SRCROOT/../windows/Cargo.toml" -p plop-core --bin plop-core --bin plop-cli
    PLOP_CORE="$built/release/plop-core"
fi
# 터미널의 plop 명령은 본체 곁의 bin 에 있어야 본체가 찾아 잇는다(windows/core/src/cli)
mkdir -p "$inside/Helpers/bin" "$inside/Library/LaunchAgents"
cp -f "$PLOP_CORE" "$inside/Helpers/plop-core"
cp -f "$(dirname "$PLOP_CORE")/plop-cli" "$inside/Helpers/bin/plop"
sed "s/APP_ID/$PRODUCT_BUNDLE_IDENTIFIER/g; s/CORE_PORT/$PLOP_PORT/; s/CORE_LAN_PORT/$PLOP_LAN_PORT/; s/CORE_SCHEME/$PLOP_SCHEME/" "$SRCROOT/Mac/core.plist" >"$inside/Library/LaunchAgents/$PRODUCT_BUNDLE_IDENTIFIER.core.plist"

if [ "$CODE_SIGNING_ALLOWED" = NO ] || [ -z "$EXPANDED_CODE_SIGN_IDENTITY" ]; then
    exit 0
fi
# 맡긴 일이 다루는 앱과 자료를 macOS 는 본체가 다루는 것으로 본다. 여기 없는 것은 사람에게 묻지도 않고 막는다
may="$TARGET_TEMP_DIR/core.entitlements"
{
    echo '<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>'
    for name in automation.apple-events personal-information.calendars personal-information.addressbook personal-information.photos-library; do
        echo "<key>com.apple.security.$name</key><true/>"
    done
    echo '</dict></plist>'
} >"$may"
sign() {
    codesign --force --options runtime --timestamp=none --sign "$EXPANDED_CODE_SIGN_IDENTITY" "$@"
}
sign --entitlements "$may" "$inside/Helpers/plop-core"
sign "$inside/Helpers/bin/plop"
