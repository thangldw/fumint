#!/usr/bin/env bash
# Copies the WebAssembly bundles built by web/build.sh into the extension folder.
# Then load this folder in chrome://extensions ("Load unpacked").
set -euo pipefail
cd "$(dirname "$0")"
../web/build.sh
rm -rf pkg-vi pkg-full
cp -r ../web/www/pkg-vi ../web/www/pkg-full .
