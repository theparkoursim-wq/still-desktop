#!/bin/sh
# Builds docs/still.wasm. The remapping keeps the folders of this computer out of the file.
set -e
cd "$(dirname "$0")/.."
home="${CARGO_HOME:-$HOME/.cargo}"
here="$(pwd -W 2>/dev/null || pwd)"
root="$(rustc --print sysroot)"
SEP="$(printf '\037')"
win() { command -v cygpath >/dev/null && cygpath -w "$1" || echo "$1"; }
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$(win "$here")=still${SEP}--remap-path-prefix=$(win "$home")=cargo${SEP}--remap-path-prefix=$(win "$root")=rust" \
  cargo build -p still-web --profile web --target wasm32-unknown-unknown --target-dir target/web
cp target/web/wasm32-unknown-unknown/web/still_web.wasm docs/still.wasm
size=$(wc -c < docs/still.wasm)
echo "still.wasm: $size bytes, $(gzip -9 -c docs/still.wasm | wc -c) compressed"
[ "$size" -le 260000 ] || { echo "too big: the limit is 260000"; exit 1; }
