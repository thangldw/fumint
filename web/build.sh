#!/usr/bin/env bash
# Builds the browser demo into web/www: a small Vietnamese-only bundle loaded up front and a
# full bundle (with the IPADIC dictionary, gzip-compressed) loaded on first Japanese input.
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown --no-default-features --target-dir target/vi
cargo build --release --target wasm32-unknown-unknown
rm -rf www/pkg-vi www/pkg-full
wasm-bindgen --target web --no-typescript --out-dir www/pkg-vi \
  target/vi/wasm32-unknown-unknown/release/fumint_wasm.wasm
wasm-bindgen --target web --no-typescript --out-dir www/pkg-full \
  target/wasm32-unknown-unknown/release/fumint_wasm.wasm
gzip -9 -f www/pkg-full/fumint_wasm_bg.wasm
# Named .wasm so static hosts serve it; the page inflates it with DecompressionStream.
mv www/pkg-full/fumint_wasm_bg.wasm.gz www/pkg-full/fumint_wasm_bg.gz.wasm
echo "serve web/www over HTTP, e.g.: python3 -m http.server -d www"
