// Background: owns the WebAssembly checkers and answers lint requests from pages.
// The Vietnamese build (about 350 KB) loads on first use; the full build with the Japanese
// dictionary and the English rules is read from the extension package only when Japanese or
// English text shows up.
import initVi, { Fumint as Vi } from "./pkg-vi/fumint_wasm.js";
import initFull, { Fumint as Full } from "./pkg-full/fumint_wasm.js";
import { load } from "./settings.js";

const hasKana = (s) => /[぀-ヿ]/.test(s);
// Four plain ASCII words in a row: worth loading the build that knows English.
const looksEnglish = (s) => /(?:^|[^\p{L}'])[A-Za-z']{2,}(?: [A-Za-z']{2,}){3}(?![\p{L}])/u.test(s);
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
        const english = !(await load()).disabledRules.includes("en") && looksEnglish(msg.text);
        const c = await checker(hasKana(msg.text) || english ? "full" : "vi");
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
        // English has hundreds of rules (Harper's); the options page gets one switch for them.
        const all = JSON.parse(Full.rules());
        const rules = all.filter((r) => r.lang !== "en");
        const en = all.length - rules.length;
        if (en) {
          rules.push({ lang: "en", name: "en", description: `English: ${en} quy tắc của Harper (bật/tắt cả nhóm)` });
        }
        reply({ ok: true, rules });
      } catch (e) {
        reply({ ok: false, error: String(e) });
      }
    })();
    return true;
  }
  return false;
});
