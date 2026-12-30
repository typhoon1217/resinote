#!/bin/bash
# Compiles the shaders of the gpui version in Cargo.lock and prints the folder they are in.
#   ci/shaders.sh <folder with fxc.exe and d3dcompiler_47.dll>
# The names and options are those of gpui_renderer_d3d11's build.rs.
set -euo pipefail
version=$(grep -A1 '^name = "gpui_renderer_d3d11"' Cargo.lock | sed -n 's/^version = "\(.*\)"/\1/p')
source=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/gpui_renderer_d3d11-"$version"/src/shaders.hlsl | head -1)
work=$(mktemp -d)
cp "$source" "$1/fxc.exe" "$1/d3dcompiler_47.dll" "$work/"
cd "$work"
# fxc needs its own DLL, not Wine's
export WINEDEBUG=-all WINEDLLOVERRIDES="d3dcompiler_47=n;mscoree,mshtml=" WINEPREFIX=$work/wine
for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
  for stage in vertex:vs fragment:ps; do
    if ! wine fxc.exe /nologo /T "${stage#*:}_4_1" /E "${module}_${stage%:*}" /Fo "${module}_${stage#*:}.cso" /O3 shaders.hlsl >log 2>&1; then
      cat log >&2
      exit 1
    fi
  done
done
echo "$work"
