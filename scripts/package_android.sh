#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

ANDROID_VERSION_CODE="${ANDROID_VERSION_CODE:-2}"
if ! [[ "$ANDROID_VERSION_CODE" =~ ^[1-9][0-9]*$ ]] \
    || (( ANDROID_VERSION_CODE > 2100000000 )); then
    echo "ANDROID_VERSION_CODE must be an integer between 1 and 2100000000." >&2
    exit 1
fi

command -v sips >/dev/null || {
    echo "sips is required to generate Android launcher icon sizes." >&2
    exit 1
}

PROJECT="$ROOT/target/dx/breve/release/android/app"
RES="$PROJECT/app/src/main/res"
ICON="$ROOT/assets/app-icon.png"

# dx restores the WebP defaults but leaves PNG overrides from prior runs behind.
for directory in mipmap-mdpi mipmap-hdpi mipmap-xhdpi mipmap-xxhdpi mipmap-xxxhdpi; do
    rm -f "$RES/$directory/ic_launcher.png"
    rm -f "$RES/$directory/ic_launcher_bg.png"
done

dx build --platform android --release

if [[ ! -d "$RES" ]]; then
    echo "Android resources were not generated at $RES" >&2
    exit 1
fi

GRADLE_FILE="$PROJECT/app/build.gradle.kts"
if ! grep -Eq '^[[:space:]]*versionCode = [0-9]+$' "$GRADLE_FILE"; then
    echo "Could not find versionCode in $GRADLE_FILE" >&2
    exit 1
fi
sed -i '' -E "s/(versionCode = )[0-9]+/\\1$ANDROID_VERSION_CODE/" "$GRADLE_FILE"

for spec in "mipmap-mdpi:48" "mipmap-hdpi:72" "mipmap-xhdpi:96" "mipmap-xxhdpi:144" "mipmap-xxxhdpi:192"; do
    directory="${spec%%:*}"
    size="${spec##*:}"
    sips -s format png -z "$size" "$size" "$ICON" \
        --out "$RES/$directory/ic_launcher.png" >/dev/null
    sips -s format png -z "$size" "$size" "$ICON" \
        --out "$RES/$directory/ic_launcher_bg.png" >/dev/null
    rm -f "$RES/$directory/ic_launcher.webp"
done

cp "$ROOT/assets/android/ic_launcher.xml" "$RES/mipmap-anydpi-v26/ic_launcher.xml"
cp "$ROOT/assets/android/ic_launcher_foreground.xml" \
    "$RES/drawable-v24/ic_launcher_foreground.xml"

(
    cd "$PROJECT"
    ./gradlew bundleRelease
)

AAB="$PROJECT/app/build/outputs/bundle/release/app-release.aab"
if [[ ! -f "$AAB" ]]; then
    echo "Android App Bundle was not generated at $AAB" >&2
    exit 1
fi

printf 'Created unsigned Android App Bundle: %s\n' "$AAB"
