#!/bin/sh
# Builds fastframe-hello with the release profile the apps ship with
# (ZapFast, Spotifast: thin LTO, one codegen unit, stripped, panic abort)
# and prints the binary's size. Cargo reads profiles only at the workspace
# root, so they are passed in here. Run from the repository root:
#
#   examples/hello/measure-size.sh
set -eu
target="${CARGO_TARGET_DIR:-target}"
CARGO_PROFILE_RELEASE_LTO=thin \
CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
CARGO_PROFILE_RELEASE_STRIP=true \
CARGO_PROFILE_RELEASE_PANIC=abort \
  cargo build --locked --release -p fastframe-hello
binary="$target/release/fastframe-hello"
[ -f "$binary.exe" ] && binary="$binary.exe"
bytes=$(wc -c < "$binary" | tr -d ' ')
echo "$(uname -sm): $bytes bytes ($(echo "$bytes" | awk '{ printf "%.1f MiB, %.1f MB", $1 / 1048576, $1 / 1000000 }'))"
echo "gzip -9: $(gzip -9c "$binary" | wc -c | tr -d ' ') bytes"
