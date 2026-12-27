#!/usr/bin/env bash
# Copies the WebAssembly bundles built by web/build.sh into this folder and packs a zip for
# the browser stores. To try it locally, load this folder unpacked (see README.md).
set -euo pipefail
cd "$(dirname "$0")"
../web/build.sh
rm -rf pkg-vi pkg-full fumint-extension.zip
cp -r ../web/www/pkg-vi ../web/www/pkg-full .
cp ../LICENSE ../THIRD-PARTY-NOTICES.txt .
python3 - <<'PY'
import zipfile, pathlib
keep = [p for p in sorted(pathlib.Path(".").rglob("*"))
        if p.is_file() and not p.name.startswith(".")
        and p.name not in {"build.sh", "README.md", "fumint-extension.zip"}]
with zipfile.ZipFile("fumint-extension.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for p in keep:
        z.write(p)
print(f"fumint-extension.zip: {len(keep)} files")
PY
