// Service worker: owns the WebAssembly checkers and answers lint requests from pages.
// The Vietnamese build (about 360 KB) loads on first use; the full build with the Japanese
// dictionary is fetched from the extension package only when Japanese text shows up.
import initVi, { Fumint as Vi } from "./pkg-vi/fumint_wasm.js";
import initFull, { Fumint as Full } from "./pkg-full/fumint_wasm.js";

const hasKana = (s) => /[぀-ヿ]/.test(s);
let vi = null;
let full = null;

async function viChecker() {
  if (!vi) {
    vi = (async () => {
      await initVi({ module_or_path: chrome.runtime.getURL("pkg-vi/fumint_wasm_bg.wasm") });
      return new Vi();
    })();
  }
  return vi;
}

async function fullChecker() {
  if (!full) {
    full = (async () => {
      const res = await fetch(chrome.runtime.getURL("pkg-full/fumint_wasm_bg.gz.wasm"));
      const stream = res.body.pipeThrough(new DecompressionStream("gzip"));
      await initFull({ module_or_path: await new Response(stream).arrayBuffer() });
      return new Full();
    })();
  }
  return full;
}

chrome.runtime.onMessage.addListener((msg, _sender, reply) => {
  if (msg?.type !== "fumint-lint") return false;
  (async () => {
    try {
      const checker = hasKana(msg.text) ? await fullChecker() : await viChecker();
      reply({ ok: true, findings: JSON.parse(checker.lint(msg.text, "auto", false)) });
    } catch (e) {
      reply({ ok: false, error: String(e) });
    }
  })();
  return true; // reply asynchronously
});
