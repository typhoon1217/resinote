#!/bin/bash
# Windows packages, in dist/: an installer and a .zip. Cross-compiled in rust:1-trixie with
# cargo-xwin, which downloads Microsoft's headers and libraries: running this accepts the licence
# of the Windows SDK (https://go.microsoft.com/fwlink/?LinkId=2086102).
set -euo pipefail
cd "$(dirname "$0")/.."
cache=${CI_CACHE:-$PWD/.ci-cache}
target=${CARGO_TARGET_DIR:-target}
xwin=0.25.0
apt-get update -qq
apt-get install -y -qq --no-install-recommends clang librsvg2-bin icoutils lld llvm nsis python3 wine wine64 zip >/dev/null
rustup target add x86_64-pc-windows-msvc
mkdir -p "$cache" dist
if [[ ! -x $cache/cargo-xwin-$xwin ]]; then
  file=cargo-xwin-v$xwin.x86_64-unknown-linux-musl.tar.gz
  url=https://github.com/rust-cross/cargo-xwin/releases/download/v$xwin/$file
  tmp=$(mktemp -d)
  (cd "$tmp" && curl -sSfLO "$url" && curl -sSfLO "$url.sha256" && echo "$(cut -d' ' -f1 "$file.sha256")  $file" | sha256sum -c - && tar xzf "$file")
  install -m755 "$tmp/cargo-xwin" "$cache/cargo-xwin-$xwin"
fi
install -m755 "$cache/cargo-xwin-$xwin" /usr/local/bin/cargo-xwin
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)

# gpui wants its shaders compiled by Microsoft's fxc, which runs in Wine
cargo fetch --locked --target x86_64-pc-windows-msvc
python3 ci/fxc.py "$cache/fxc"
GPUI_SHADERS_DIR=$(ci/shaders.sh "$cache/fxc")
export GPUI_SHADERS_DIR XWIN_CACHE_DIR=$cache/xwin
cargo xwin build --locked --release -p resinote --target x86_64-pc-windows-msvc

name=resinote-$version-windows-x86_64
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
install -D "$target/x86_64-pc-windows-msvc/release/resinote.exe" "$work/$name/resinote.exe"
install -m644 crates/desktop/fonts/LICENSE.txt "$work/$name/Pretendard-LICENSE.txt"
for size in 16 32 48 256; do rsvg-convert -w $size packaging/resinote.svg -o "$work/$size.png"; done
icotool -c -o "$work/$name/resinote.ico" "$work"/{16,32,48,256}.png
(cd "$work" && zip -qr - "$name") > "dist/$name.zip"
makensis -V2 -DVERSION="$version" -DFILES="$work/$name" -DOUT="$PWD/dist/$name-setup.exe" packaging/windows/installer.nsi
ls -l dist
