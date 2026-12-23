# Breve

Breve is a local-first AI chat app built with Rust and Dioxus. Models run on-device, conversations are stored in SQLite, and the same codebase targets desktop and mobile platforms.

## Why Breve?

- Run models locally
- Use device-aware context limits
- Persist and manage conversations locally
- Build for desktop and mobile with Dioxus

## Features

- Local model execution and inference configuration
- Conversation creation, editing, and deletion
- Persistent chat history
- Cross-platform desktop and mobile UI
- Device-aware model and context configuration
- Fast local development with hot reloading

## Tech Stack

- Rust
- Dioxus for the UI
- SQLite for local storage
- Rust-backed service layer for configuration, inference, and conversation management

## Getting Started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable)
- [Dioxus CLI](https://dioxuslabs.com/learn/0.6/cli)

### Install

```bash
git clone https://github.com/divy-sh/breve.git
cd breve
```

### Run the app

On macOS:

```bash
dx serve --macos
```

Use `dx serve --help` to view other supported targets.

To package the desktop app with its native icon:

```bash
dx bundle --platform macos --release
```

The `[bundle].icon` PNG is used for macOS/Linux; `[bundle.windows].icon_path` points Windows to the ICO. These native icons are separate from the web favicon.

## Android release (Google Play)

### Prerequisites

- Rust stable
- Dioxus CLI 0.7.10 (the version resolved in `Cargo.lock`)

```bash
cargo install dioxus-cli --version 0.7.10 --locked
```

- Android Studio with SDK Platform 36, Build-Tools, Command-line Tools, NDK (Side by side), and CMake
- Java 17 (Android Studio's bundled runtime works)
- Rust Android targets:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

On macOS, set the Android environment variables (replace `<installed-ndk-version>` with the installed NDK version):

```bash
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export NDK_HOME="$ANDROID_HOME/ndk/<installed-ndk-version>"
export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/cmdline-tools/latest/bin"
```

### Build

From the repository root:

```bash
bash scripts/package_android.sh
```

The script builds the Android project, replaces Dioxus's generated launcher icons, and creates the unsigned App Bundle at `target/dx/breve/release/android/app/app/build/outputs/bundle/release/app-release.aab`. Use this script instead of `dx bundle` so the custom icons are applied before Gradle packages the app.
The application ID is `com.breve.ai`, as configured in `Dioxus.toml`. Keep it unchanged after publishing.
The packaging script also includes the Android NDK's `libc++_shared.so`, required by the native inference libraries at app startup.

### Sign the bundle with your upload key

Dioxus produces an unsigned bundle. Sign it with the alias for your existing upload key:

```bash
jarsigner -keystore /secure/path/to/upload-key.jks \
  -signedjar dist/android/Breve-release.aab \
  target/dx/breve/release/android/app/app/build/outputs/bundle/release/app-release.aab <key-alias>
```

Keep the keystore and passwords outside the repository. `jarsigner` prompts for them when needed.

Verify the signed bundle:

```bash
jarsigner -verify -verbose -certs dist/android/Breve-release.aab
```

Upload `dist/android/Breve-release.aab` in the Google Play Console. Use the upload key registered for the app; Google Play manages the app-signing key for delivery.

To build a locally installable APK with the required native runtime, run the packaging script above, then build the generated debug variant:

```bash
cd target/dx/breve/release/android/app
./gradlew assembleDebug
```

The APK is at `app/build/outputs/apk/debug/app-debug.apk`.

## iOS app icon

Install full Xcode and the Rust iOS target, then run:

```bash
rustup target add aarch64-apple-ios
bash scripts/build_ios.sh
```

The script builds the iOS app, compiles the AppIcon asset catalog from `assets/app-icon.png`, and updates the app's `Info.plist`. The generated app is at `target/dx/breve/release/ios/Breve.app`. Sign it after running the script; rebuilding with `dx` regenerates the app bundle and removes the custom icon changes. For an Apple Silicon simulator build, install `aarch64-apple-ios-sim` with rustup and use `IOS_TARGET=aarch64-apple-ios-sim bash scripts/build_ios.sh`.

## Project Structure

```text
breve/
├── src/
│   ├── core/         # configuration, inference, conversation, and storage logic
│   ├── ui/           # Dioxus components and panels
│   ├── types/        # shared type definitions
│   └── main.rs       # application entry point
├── assets/           # static frontend assets
├── Cargo.toml        # Rust project configuration
├── Dioxus.toml       # Dioxus application configuration
├── README.md
├── tailwind.css
└── privacy_policy/
```

# TODO
- Compact conversations when they exceed the context window length