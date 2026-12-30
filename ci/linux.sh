#!/bin/bash
# Linux packages, in dist/: a .deb and a .tar.gz. Runs in rust:1-bookworm (see .gitlab-ci.yml);
# building on an old system lets the program run on newer ones.
set -euo pipefail
cd "$(dirname "$0")/.."
apt-get update -qq
apt-get install -y -qq --no-install-recommends clang cmake libdbus-1-dev libfontconfig-dev libwayland-dev \
  libx11-xcb-dev libxcb1-dev libxcb-xkb-dev libxkbcommon-dev libxkbcommon-x11-dev pkg-config >/dev/null
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
cargo build --locked --release -p resinote

name=resinote-$version-linux-x86_64
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
mkdir -p dist

# .deb
root=$work/deb
install -Dm755 "$target/release/resinote" "$root/usr/bin/resinote"
install -Dm644 packaging/resinote.svg "$root/usr/share/icons/hicolor/scalable/apps/resinote.svg"
install -Dm644 crates/desktop/fonts/LICENSE.txt "$root/usr/share/doc/resinote/Pretendard-LICENSE.txt"
install -d "$root/usr/share/applications" "$root/DEBIAN"
sed 's|@BIN@|/usr/bin/resinote|' packaging/resinote.desktop > "$root/usr/share/applications/resinote.desktop"
cat > "$root/DEBIAN/control" <<CONTROL
Package: resinote
Version: $version
Architecture: amd64
Maintainer: typhoonplay <noreply@typhoonplay.com>
Section: utils
Priority: optional
Depends: libc6 (>= 2.36), libdbus-1-3, libfontconfig1, libxcb1, libxcb-xkb1, libxkbcommon0, libxkbcommon-x11-0
Recommends: gnome-keyring | kwalletmanager, libvulkan1
Description: Resin, expeditions and automatic promo codes for Genshin Impact
 Unofficial fan-made companion. Not affiliated with HoYoverse.
CONTROL
dpkg-deb --root-owner-group --build "$root" "dist/$name.deb" >/dev/null

# .tar.gz with an installer for one user
tar=$work/$name
install -Dm755 "$target/release/resinote" "$tar/resinote"
install -m644 packaging/resinote.svg packaging/resinote.desktop "$tar/"
install -m644 crates/desktop/fonts/LICENSE.txt "$tar/Pretendard-LICENSE.txt"
install -m755 packaging/linux-install.sh "$tar/install.sh"
tar -C "$work" --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"
ls -l dist
