#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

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
done

dx build --platform android --release

if [[ ! -d "$RES" ]]; then
    echo "Android resources were not generated at $RES" >&2
    exit 1
fi

for spec in "mipmap-mdpi:48" "mipmap-hdpi:72" "mipmap-xhdpi:96" "mipmap-xxhdpi:144" "mipmap-xxxhdpi:192"; do
    directory="${spec%%:*}"
    size="${spec##*:}"
    sips -s format png -z "$size" "$size" "$ICON" \
        --out "$RES/$directory/ic_launcher.png" >/dev/null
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
