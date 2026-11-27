#!/usr/bin/env bash
# Build the circuit simulator for the browser and emit the wasm-bindgen glue.
#
# Outputs (in circuit/web-dist/):
#   circuit_app.js        ES module with `init` + `start_app` / `stop_app`
#   circuit_app_bg.wasm   the compiled simulator
#
# Serve web-dist/ over HTTP (any static server) and load index.html, or import
# circuit_app.js from your own page once init() has resolved.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$SCRIPT_DIR"

TARGET=wasm32-unknown-unknown
OUT=web-dist
# wasm-bindgen CLI must match the `wasm-bindgen` crate version in Cargo.lock
# (looked up in `.tools/` next to this project, i.e. ../.tools from this script;
# override with the WASM_BINDGEN env var)
WB="${WASM_BINDGEN:-}"
if [ -z "$WB" ]; then
  for dir in "$SCRIPT_DIR/.tools" "$SCRIPT_DIR/../.tools"; do
    candidate="$dir/wasm-bindgen-0.2.126-x86_64-unknown-linux-musl/wasm-bindgen"
    if [ -x "$candidate" ]; then
      WB="$candidate"
      break
    fi
  done
fi
if [ ! -x "$WB" ]; then
  echo "wasm-bindgen CLI not found (looked in .tools/ and ../.tools/)" >&2
  echo "install it (0.2.126) and set WASM_BINDGEN=/path/to/wasm-bindgen" >&2
  exit 1
fi

rustup target list --installed | grep -q "^$TARGET$" || rustup target add "$TARGET"

cargo build -p circuit-app --lib --release --target "$TARGET"

mkdir -p "$OUT"
# the cdylib emits `circuit_app.wasm` directly (no lib prefix)
"$WB" --target web --out-dir "$OUT" target/"$TARGET"/release/circuit_app.wasm

echo "done: $OUT/circuit_app.js + $OUT/circuit_app_bg.wasm"
