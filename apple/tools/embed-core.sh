#!/bin/sh
# Mac 앱 안에 본체(plop-core)를 넣는다. 앱은 이것을 늘 켜 두는 부속으로 등록한다.
# 본체를 짓는 데는 시간이 걸리므로, 화면만 고칠 때는 PLOP_CORE=파일 로 이미 지은 것을 주거나 PLOP_CORE=none 으로 건너뛴다.
set -e
to="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
if [ "$PLOP_CORE" = none ] || { [ -z "$PLOP_CORE" ] && [ "$CONFIGURATION" = Debug ]; }; then
    exit 0
fi
if [ -z "$PLOP_CORE" ]; then
    root="$SRCROOT/.."
    PATH="$HOME/.cargo/bin:$PATH"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$SRCROOT/build/core}"
    unset SDKROOT MACOSX_DEPLOYMENT_TARGET
    cargo build --release --manifest-path "$root/windows/Cargo.toml" -p plop-core --bin plop-core --bin plop-cli
    PLOP_CORE="$CARGO_TARGET_DIR/release/plop-core"
fi
mkdir -p "$to"
cp -f "$PLOP_CORE" "$to/plop-core"
cp -f "$(dirname "$PLOP_CORE")/plop-cli" "$to/plop"
if [ "$CODE_SIGNING_ALLOWED" != NO ] && [ -n "$EXPANDED_CODE_SIGN_IDENTITY" ]; then
    codesign --force --options runtime --timestamp=none --sign "$EXPANDED_CODE_SIGN_IDENTITY" "$to/plop-core" "$to/plop"
fi
