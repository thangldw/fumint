#!/usr/bin/env bash
# Builds the Node.js package into web/npm (publish from there with `npm publish`).
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown --no-default-features --target-dir target/vi
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target nodejs --out-dir npm/vi target/vi/wasm32-unknown-unknown/release/fumint_wasm.wasm
wasm-bindgen --target nodejs --out-dir npm/full target/wasm32-unknown-unknown/release/fumint_wasm.wasm
cp ../LICENSE ../THIRD-PARTY-NOTICES.txt npm/
