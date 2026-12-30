#!/bin/bash
# Build resinote and install it for this user, with an entry in the app launcher.
#   tools/install.sh            install or update
#   tools/install.sh --remove   take it out again (settings and login stay)
set -euo pipefail
cd "$(dirname "$0")/.."
bin=$HOME/.local/bin/resinote
data=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$data/applications/resinote.desktop
icon=$data/icons/hicolor/scalable/apps/resinote.svg
if [[ ${1:-} == --remove ]]; then
  rm -f "$bin" "$entry" "$icon"
else
  # without link-time optimisation, which takes minutes and matters only for releases
  CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo build --release -p resinote
  # install replaces the file, so a running resinote is not disturbed
  install -Dm755 target/release/resinote "$bin"
  install -Dm644 packaging/resinote.svg "$icon"
  mkdir -p "${entry%/*}"
  sed "s|@BIN@|$bin|" packaging/resinote.desktop > "$entry"
fi
if command -v update-desktop-database >/dev/null; then update-desktop-database -q "$data/applications" || true; fi
if command -v gtk-update-icon-cache >/dev/null && [[ -f $data/icons/hicolor/index.theme ]]; then
  gtk-update-icon-cache -qf "$data/icons/hicolor" || true
fi
