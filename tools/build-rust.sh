#!/usr/bin/env bash
# Builds the Rust library for the emulator (x86_64 only), so the shared screen and household checks (plenty-apps'
# workflows, which run one Gradle task) build the Rust app: android/'s `:app:checkDebug` and
# `:app:checkRelease` run this first. On GitHub it fetches Slint with its screen-reader changes, as build.yml does.
set -euo pipefail
cd "$(dirname "$0")/.."
SLINT=/home/plentydev/plenty/trial-deps/slint-a11y-a7e339888
if [ ! -d "$SLINT" ]; then
  dest="${RUNNER_TEMP:-/tmp}/slint"
  if [ ! -d "$dest/api" ]; then
    curl -sSL -o "${RUNNER_TEMP:-/tmp}/slint.tgz" https://codeload.github.com/fidderr/slint/tar.gz/a7e339888d0b4067f283789df3dc60b3f446e124
    echo "db4cfb48af49db3b717be18ac5c778db4ca66bc21262413992828c5fe4abf79b  ${RUNNER_TEMP:-/tmp}/slint.tgz" | sha256sum -c -
    mkdir -p "$dest" && tar -xzf "${RUNNER_TEMP:-/tmp}/slint.tgz" -C "$dest" --strip-components=1
  fi
  sed -i "s#$SLINT#$dest#g" crates/app/Cargo.toml
fi
rustup target add x86_64-linux-android
command -v cargo-ndk >/dev/null || cargo install cargo-ndk --locked
if [ -n "${ANDROID_HOME:-}" ] && [ ! -d "$ANDROID_HOME/platforms/android-36" ]; then
  yes | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "platforms;android-36" > /dev/null
fi
export ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
export ANDROID_NDK_HOME="${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-}}"
sh plenty-core/tools/ocr-models.sh android/app/src/main/assets
cd crates/app
rm -rf jniLibs
cargo ndk --platform 26 -t x86_64 -o jniLibs build --release
