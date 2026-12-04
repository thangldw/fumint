# fumint

Offline grammar and style checker for Vietnamese and Japanese, compiled to WebAssembly for
Node.js. Source and rule list: <https://github.com/thangldw/fumint>.

```js
const { Fumint } = require("fumint");        // Vietnamese + Japanese (about 28 MB, IPADIC inside)
// const { Fumint } = require("fumint/vi");  // Vietnamese only (about 360 KB)

const checker = new Fumint();                // (disabled?, toneStyle?, words?, explainVi?)
const findings = JSON.parse(checker.lint("Sách cuả tôi.", "auto", false));
// [{ lang, line, column, start16, end16, rule, severity, text, message, suggestions }]
console.log(checker.fix("Sách cuả tôi."));   // "Sách của tôi."
console.log(JSON.parse(Fumint.rules()).length);
```

`start16` / `end16` are UTF-16 offsets, so they index JavaScript strings directly. The third
argument of `lint` and `fix` turns on Markdown handling.
