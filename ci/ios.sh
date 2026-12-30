#!/bin/bash
# The iOS app, in dist/: an .ipa without a signature by Apple, for the user to sign and install
# with AltStore, Sideloadly or the like. Needs a Mac with Xcode and Rust.
# ci/ios.sh simulator: instead, target/ios-sim/resinote.app for the simulator.
set -euo pipefail
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
export IPHONEOS_DEPLOYMENT_TARGET=16.0
if [[ ${1:-} == simulator ]]; then
  rust=aarch64-apple-ios-sim swift=arm64-apple-ios16.0-simulator sdk=iphonesimulator platform=iPhoneSimulator
  out=$target/ios-sim
else
  rust=aarch64-apple-ios swift=arm64-apple-ios16.0 sdk=iphoneos platform=iPhoneOS
  out=$target/ios/Payload
fi
rustup target add $rust
cargo build --locked --release -p resinote-ios --target $rust

app=$out/resinote.app
rm -rf "$app"
mkdir -p "$app" dist
xcrun -sdk $sdk swiftc -O -whole-module-optimization -parse-as-library -swift-version 5 -target $swift \
  -module-name resinote -import-objc-header ios/resinote.h ios/*.swift \
  -L "$target/$rust/release" -lresinote_ios -Xlinker -dead_strip -o "$app/resinote"
xcrun -sdk $sdk strip -x "$app/resinote"
sed "s/@VERSION@/$version/; s/@PLATFORM@/$platform/" packaging/apple/ios.plist > "$app/Info.plist"
plutil -convert binary1 "$app/Info.plist"
printf 'APPL????' > "$app/PkgInfo"
icon() { cp "packaging/apple/ios-$1.png" "$app/AppIcon$2.png"; }
icon 120 60x60@2x
icon 180 60x60@3x
icon 152 76x76@2x~ipad
icon 167 83.5x83.5@2x~ipad
codesign --force --sign - "$app"

if [[ $sdk == iphoneos ]]; then
  ipa=$PWD/dist/resinote-$version-ios-unsigned.ipa
  rm -f "$ipa"
  (cd "$target/ios" && zip -qry "$ipa" Payload)
  ls -l dist
fi
