#!/bin/sh
# Installs resinote for this user; --remove takes it out again.
set -eu
cd "$(dirname "$0")"
bin=$HOME/.local/bin/resinote
data=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$data/applications/resinote.desktop
icon=$data/icons/hicolor/scalable/apps/resinote.svg
if [ "${1:-}" = --remove ]; then
  rm -f "$bin" "$entry" "$icon"
  exit
fi
install -Dm755 resinote "$bin"
install -Dm644 resinote.svg "$icon"
mkdir -p "${entry%/*}"
sed "s|@BIN@|$bin|" resinote.desktop > "$entry"
echo "resinote is installed; open it from the app launcher."
