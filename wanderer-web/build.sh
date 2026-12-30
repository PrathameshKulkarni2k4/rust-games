#!/usr/bin/env bash
# Builds Wanderer for the browser, into pkg/ with the assets copied beside it.
set -euo pipefail

web="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$web")"
cd "$root"

echo "1/4  wasm32 target"
rustup target add wasm32-unknown-unknown

echo "2/4  cargo build --profile wasm-release  (slow the first time)"
cargo build -p wanderer --profile wasm-release --target wasm32-unknown-unknown --features gltf-model

echo "3/4  wasm-bindgen"
wasm="target/wasm32-unknown-unknown/wasm-release/wanderer.wasm"
wasm-bindgen --target web --out-dir "$web/pkg" --out-name wanderer "$wasm"

echo "4/4  assets"
rm -rf "$web/assets"
cp -r wanderer/assets "$web/assets"

echo
echo "Done. Now run:  python serve.py"
