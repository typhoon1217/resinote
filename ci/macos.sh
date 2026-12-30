#!/bin/bash
# The macOS app, in dist/: a .dmg for Apple and Intel processors. Needs a Mac with Xcode and Rust.
# Signed ad hoc, not by a developer known to Apple: the user has to allow it once (see README.md).
set -euo pipefail
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
export MACOSX_DEPLOYMENT_TARGET=12.0
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --locked --release -p resinote --target aarch64-apple-darwin --target x86_64-apple-darwin

work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
app=$work/dmg/resinote.app/Contents
mkdir -p "$app/MacOS" "$app/Resources" "$work/resinote.iconset" dist
lipo -create -output "$app/MacOS/resinote" "$target"/{aarch64,x86_64}-apple-darwin/release/resinote
sed "s/@VERSION@/$version/" packaging/apple/macos.plist > "$app/Info.plist"
cp crates/desktop/fonts/LICENSE.txt "$app/Resources/Pretendard-LICENSE.txt"
for size in 16 32 128 256 512; do
  sips -z $size $size packaging/apple/macos-1024.png --out "$work/resinote.iconset/icon_${size}x$size.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) packaging/apple/macos-1024.png --out "$work/resinote.iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns -o "$app/Resources/resinote.icns" "$work/resinote.iconset"
codesign --force --sign - "$work/dmg/resinote.app"
codesign --verify --strict "$work/dmg/resinote.app"

ln -s /Applications "$work/dmg/Applications"
dmg=dist/resinote-$version-macos-universal.dmg
# now and then the disk image is still busy
for try in 1 2 3; do
  hdiutil create -quiet -ov -volname resinote -srcfolder "$work/dmg" -format UDZO "$dmg" && break
  [[ $try != 3 ]] || exit 1
  sleep 5
done
ls -l dist
