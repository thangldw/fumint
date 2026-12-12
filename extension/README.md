# Fumint browser extension

Checks Vietnamese, Japanese and English text where you type it: `<textarea>`, text `<input>` and
rich-text editors built on `contenteditable` (webmail, comment boxes, chat). A badge on the
field shows the number of findings; its panel lists them and applies fixes. In rich-text
editors the findings are also underlined.

Everything runs inside the browser. The extension makes no network requests: both checkers,
including the Japanese dictionary and the English rules, are part of the package.

## Install from source

```sh
./build.sh        # runs ../web/build.sh: needs Rust, the wasm32-unknown-unknown target and wasm-bindgen-cli
```

- **Chrome / Edge / Brave**: open `chrome://extensions`, turn on "Developer mode", choose
  "Load unpacked" and pick this folder.
- **Firefox** (140+): open `about:debugging#/runtime/this-firefox`, choose "Load Temporary
  Add-on" and pick `manifest.json`. The manifest carries the Firefox keys, but the extension
  has only been run in Chromium so far.

`fumint-extension.zip` is the package for the Chrome Web Store and addons.mozilla.org.

## Settings

The toolbar button turns Fumint on or off, globally or for the current site. The options page
sets the Vietnamese tone-placement style, Vietnamese explanations for Japanese findings, and
which rules run.

## Limits

- Editors that draw their own text (Google Docs, which renders to a canvas) cannot be read.
- Underlines need the CSS Custom Highlight API; in `<textarea>` and `<input>` only the badge
  and panel are shown.
- Fields longer than 20,000 characters are skipped.
