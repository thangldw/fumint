// Background: owns the WebAssembly checkers and answers lint requests from pages.
// The Vietnamese build (about 360 KB) loads on first use; the full build with the Japanese
// dictionary is read from the extension package only when Japanese text shows up.
import initVi, { Fumint as Vi } from "./pkg-vi/fumint_wasm.js";
import initFull, { Fumint as Full } from "./pkg-full/fumint_wasm.js";
import { load } from "./settings.js";

const hasKana = (s) => /[぀-ヿ]/.test(s);
let viReady = null;
let fullReady = null;
let checkers = {}; // rebuilt when settings change

const make = (Ctor, s) => new Ctor(s.disabledRules, s.toneStyle, [], s.explainVi, s.preset || undefined);

async function checker(kind) {
  if (kind === "vi") {
    viReady ??= initVi({ module_or_path: chrome.runtime.getURL("pkg-vi/fumint_wasm_bg.wasm") });
    await viReady;
  } else {
    fullReady ??= (async () => {
      const res = await fetch(chrome.runtime.getURL("pkg-full/fumint_wasm_bg.gz.wasm"));
      const stream = res.body.pipeThrough(new DecompressionStream("gzip"));
      await initFull({ module_or_path: await new Response(stream).arrayBuffer() });
    })();
    await fullReady;
  }
  checkers[kind] ??= make(kind === "vi" ? Vi : Full, await load());
  return checkers[kind];
}

chrome.storage.onChanged.addListener(() => {
  checkers = {};
});

chrome.runtime.onMessage.addListener((msg, _sender, reply) => {
  if (msg?.type === "fumint-lint") {
    (async () => {
      try {
        const c = await checker(hasKana(msg.text) ? "full" : "vi");
        reply({ ok: true, findings: JSON.parse(c.lint(msg.text, "auto", false)) });
      } catch (e) {
        reply({ ok: false, error: String(e) });
      }
    })();
    return true; // reply asynchronously
  }
  if (msg?.type === "fumint-rules") {
    (async () => {
      try {
        await checker("full");
        reply({ ok: true, rules: JSON.parse(Full.rules()) });
      } catch (e) {
        reply({ ok: false, error: String(e) });
      }
    })();
    return true;
  }
  return false;
});
