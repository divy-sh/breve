#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

ANDROID_VERSION_CODE="${ANDROID_VERSION_CODE:-5}"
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

NDK_ROOT="${NDK_HOME:-${ANDROID_NDK_HOME:-}}"
if [[ -z "$NDK_ROOT" ]]; then
    SDK_ROOT="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-}}"
    if [[ -n "$SDK_ROOT" && -d "$SDK_ROOT/ndk" ]]; then
        NDK_ROOT="$(find "$SDK_ROOT/ndk" -mindepth 1 -maxdepth 1 -type d -print | sort | tail -n 1)"
    fi
fi

if [[ -z "$NDK_ROOT" || ! -d "$NDK_ROOT/toolchains/llvm/prebuilt" ]]; then
    echo "Android NDK not found; set NDK_HOME to the installed NDK directory." >&2
    exit 1
fi

JNI_LIBS="$PROJECT/app/src/main/jniLibs"
found_android_abi=false
for abi_directory in "$JNI_LIBS"/*; do
    [[ -d "$abi_directory" && -f "$abi_directory/libmain.so" ]] || continue

    case "${abi_directory##*/}" in
        arm64-v8a) ndk_triple="aarch64-linux-android" ;;
        armeabi-v7a) ndk_triple="arm-linux-androideabi" ;;
        x86) ndk_triple="i686-linux-android" ;;
        x86_64) ndk_triple="x86_64-linux-android" ;;
        *)
            echo "Unsupported Android ABI: ${abi_directory##*/}" >&2
            exit 1
            ;;
    esac

    cxx_runtime="$(find "$NDK_ROOT/toolchains/llvm/prebuilt" \
        -path "*/sysroot/usr/lib/$ndk_triple/libc++_shared.so" -print -quit)"
    if [[ -z "$cxx_runtime" ]]; then
        echo "Could not find libc++_shared.so in the NDK for ${abi_directory##*/}." >&2
        exit 1
    fi
    cp "$cxx_runtime" "$abi_directory/libc++_shared.so"
    found_android_abi=true
done

if [[ "$found_android_abi" != true ]]; then
    echo "No Android native libraries were generated in $JNI_LIBS" >&2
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
