#!/bin/bash
# The APK, in dist/. Runs in rust:1-trixie. Using the SDK accepts Google's Android SDK licence.
# To sign it, set ANDROID_KEYSTORE_BASE64, ANDROID_KEYSTORE_PASSWORD and ANDROID_KEY_ALIAS
# (tools/android-key.sh makes them); without them it is signed with a throwaway key.
set -euo pipefail
cd "$(dirname "$0")/.."
cache=${CI_CACHE:-$PWD/.ci-cache}
target=${CARGO_TARGET_DIR:-$PWD/target}
ndk=29.0.14206865
gradle=9.9.4
apt-get update -qq
apt-get install -y -qq --no-install-recommends openjdk-21-jdk-headless unzip >/dev/null
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
mkdir -p "$cache" dist

fetch() { # url, checksum program, checksum, folder
  local tmp; tmp=$(mktemp -d)
  curl -sSfL -o "$tmp/file.zip" "$1"
  echo "$3  $tmp/file.zip" | "$2" -c - >/dev/null
  mkdir -p "$4"
  unzip -q "$tmp/file.zip" -d "$4"
  rm -rf "$tmp"
}
export ANDROID_HOME=${ANDROID_SDK_DIR:-$cache/android-sdk} GRADLE_USER_HOME=$cache/gradle-home
if [[ ! -x $ANDROID_HOME/tools-17093898/cmdline-tools/bin/sdkmanager ]]; then
  fetch https://dl.google.com/android/repository/commandlinetools-linux-17093898_latest.zip \
    sha1sum 004febf4fc1c08a429c3a8bb9811ce5b48c69652 "$ANDROID_HOME/tools-17093898"
fi
if [[ ! -x $cache/gradle-$gradle/bin/gradle ]]; then
  fetch https://services.gradle.org/distributions/gradle-$gradle-bin.zip \
    sha256sum b2e9488498a2495d12f499d55c9a16fc48b1961ef051d384e13276e333de9f9b "$cache"
fi
sdk() { "$ANDROID_HOME/tools-17093898/cmdline-tools/bin/sdkmanager" --sdk_root="$ANDROID_HOME" "$@"; }
(yes || true) | sdk --licenses >/dev/null
sdk "platforms;android-37.2" "build-tools;37.0.0" "platform-tools" "ndk;$ndk" >/dev/null

bin=$ANDROID_HOME/ndk/$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
libs=android/app/src/main/jniLibs
rm -rf "$libs"
build() { # rust target, clang target, Android's name
  local v=${1//-/_}
  export "CC_$v=$bin/$2-clang" "AR_$v=$bin/llvm-ar" "CARGO_TARGET_${v^^}_LINKER=$bin/$2-clang"
  cargo build --locked --release -p resinote-android --target "$1"
  install -D "$target/$1/release/libresinote.so" "$libs/$3/libresinote.so"
}
build aarch64-linux-android aarch64-linux-android26 arm64-v8a
build armv7-linux-androideabi armv7a-linux-androideabi26 armeabi-v7a
build x86_64-linux-android x86_64-linux-android26 x86_64

kind=-testkey
if [[ -n ${ANDROID_KEYSTORE_BASE64:-} ]]; then
  ANDROID_KEYSTORE=$(mktemp)
  export ANDROID_KEYSTORE
  trap 'rm -f "$ANDROID_KEYSTORE"' EXIT
  base64 -d <<<"$ANDROID_KEYSTORE_BASE64" > "$ANDROID_KEYSTORE"
  kind=
fi
"$cache/gradle-$gradle/bin/gradle" -p android --no-daemon --console=plain :app:assembleRelease
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
apk=dist/resinote-$version-android$kind.apk
cp android/app/build/outputs/apk/release/app-release.apk "$apk"
"$ANDROID_HOME/build-tools/37.0.0/apksigner" verify --print-certs "$apk" | head -2
ls -l dist
