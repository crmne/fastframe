#!/usr/bin/env bash
# Builds the gallery for the browser into the given directory (default:
# docs/gallery, which the documentation serves at /gallery/).
#
# Needs the wasm32-unknown-unknown target and wasm-bindgen-cli at the
# version Cargo.lock pins. On CI (or with FASTFRAME_GALLERY_INSTALL=1) the
# script installs whichever is missing; elsewhere it says what to run.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/docs/gallery}"
cd "$root"

bindgen_version="$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
install="${FASTFRAME_GALLERY_INSTALL:-${CI:-}}"

if ! rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
  if [ -n "$install" ]; then
    rustup target add wasm32-unknown-unknown
  else
    echo "Missing the wasm32 target: rustup target add wasm32-unknown-unknown" >&2
    exit 1
  fi
fi
if [ "$(wasm-bindgen --version 2>/dev/null | cut -d' ' -f2)" != "$bindgen_version" ]; then
  if [ -n "$install" ]; then
    cargo install --locked wasm-bindgen-cli --version "$bindgen_version"
  else
    echo "Missing wasm-bindgen $bindgen_version: cargo install --locked wasm-bindgen-cli --version $bindgen_version" >&2
    exit 1
  fi
fi

cargo build --locked --profile web -p fastframe-gallery --target wasm32-unknown-unknown
target_dir="$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" \
  "$target_dir/wasm32-unknown-unknown/web/fastframe-gallery.wasm"
cp "$root/gallery/web/index.html" "$out/index.html"
echo "Built the gallery into $out"
