# Fumint for Obsidian

Underlines Vietnamese, Japanese and English mistakes while you write, with the fix one click away in
the hover card. Everything runs inside Obsidian; no text leaves the vault.

- Vietnamese works out of the box (the checker is embedded in `main.js`).
- Japanese and English need the file `fumint-ja.gz.wasm` (about 12 MB). Press **Tải về /
  ダウンロード** in the plugin settings to fetch it once from the GitHub release, or copy the
  file into the plugin folder yourself. After that it works offline.
- Settings: kind of writing (business mail, technical, official…), tone placement, Vietnamese
  explanations of Japanese findings, rules to turn off (`en` turns English off).
- Command: **Fumint: Sửa tất cả / すべて修正** applies the first suggestion of every finding.

## Install by hand

1. Download `main.js`, `manifest.json` and `styles.css` (and optionally `fumint-ja.gz.wasm`)
   from the latest release.
2. Put them in `<vault>/.obsidian/plugins/fumint/`.
3. Enable **Fumint** under Settings → Community plugins.

## Build

```sh
../../web/build.sh   # compiles the WebAssembly builds
./build.sh           # writes dist/
```

Status: tested against CodeMirror 6 with the Obsidian API stubbed; not yet run inside Obsidian.
