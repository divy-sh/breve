#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

IOS_TARGET="${IOS_TARGET:-aarch64-apple-ios}"
if ! xcrun --find actool >/dev/null 2>&1; then
    echo "Full Xcode is required. Install Xcode and select it with xcode-select." >&2
    exit 1
fi
if ! rustup target list --installed | grep -Fxq "$IOS_TARGET"; then
    echo "Rust target $IOS_TARGET is not installed. Run: rustup target add $IOS_TARGET" >&2
    exit 1
fi

dx build --platform ios --release --target "$IOS_TARGET"

APP="$ROOT/target/dx/breve/release/ios/Breve.app"
if [[ ! -d "$APP" ]]; then
    echo "iOS app bundle was not generated at $APP" >&2
    exit 1
fi

if [[ "$IOS_TARGET" == *sim* ]]; then
    APPLE_PLATFORM="iphonesimulator"
else
    APPLE_PLATFORM="iphoneos"
fi

python3 "$ROOT/scripts/prepare_ios_icons.py" \
    "$APP" "$ROOT/assets/app-icon.png" "$APPLE_PLATFORM"

printf 'Built iOS app with icon assets: %s\n' "$APP"
printf 'Sign the app after this step before installing or distributing it.\n'
