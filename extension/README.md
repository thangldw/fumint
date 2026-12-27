# Fumint browser extension

Checks Vietnamese, Japanese and English text where you type it: `<textarea>`, text `<input>` and
rich-text editors built on `contenteditable` (webmail, comment boxes, chat). A badge on the
field shows the number of findings; its panel lists them and can fix all clear errors at once.
Findings are underlined in the text: click one to fix it, ignore it or add it to the dictionary.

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
sets the kind of writing, the Vietnamese tone-placement style, the English dialect, Vietnamese
explanations for Japanese findings, the personal dictionary and which rules run.

## Limits

- Editors that draw their own text (Google Docs, which renders to a canvas) cannot be read.
- In rich-text editors, underlines need the CSS Custom Highlight API.
- Fields longer than 20,000 characters are skipped.
