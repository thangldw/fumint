// Runs the WebAssembly checkers off the main thread, so typing never waits for a check.
import { needsFull } from './text.js';

const loaded = {}; // kind -> module
let loading = null, config = null, checkers = {};

async function loadVi() {
  const m = await import('../pkg-vi/fumint_wasm.js');
  await m.default({ module_or_path: new URL('../pkg-vi/fumint_wasm_bg.wasm', import.meta.url) });
  loaded.vi = m;
}

async function loadFull() {
  const m = await import('../pkg-full/fumint_wasm.js');
  const res = await fetch(new URL('../pkg-full/fumint_wasm_bg.gz.wasm', import.meta.url));
  if (!res.ok) throw new Error('HTTP ' + res.status);
  const total = +res.headers.get('Content-Length') || 0;
  const reader = res.body.getReader(), chunks = [];
  for (let got = 0; ;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    got += value.length;
    postMessage({ type: 'progress', got, total });
  }
  const blob = new Blob(chunks), head = new Uint8Array(await blob.slice(0, 2).arrayBuffer());
  // A server may already have decoded the gzip (Content-Encoding); only inflate real gzip bytes.
  const bytes = head[0] === 0x1f && head[1] === 0x8b
    ? await new Response(blob.stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer()
    : await blob.arrayBuffer();
  await m.default({ module_or_path: bytes });
  loaded.full = m;
}

const viReady = loadVi();
viReady.catch(() => {}); // reported with the first check
const full = () => (loading ??= loadFull().catch((e) => { loading = null; throw e; }));

function checker(kind) {
  const c = config;
  return (checkers[kind] ??= new loaded[kind].Fumint(c.disabled, c.tone, c.words, c.explain, c.preset || undefined, c.dialect));
}

function rules() {
  return JSON.parse((loaded.full ?? loaded.vi).Fumint.rules());
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

async function lint({ id, text, lang, md, config: next }) {
  if (!same(config, next)) { config = next; checkers = {}; }
  const run = (kind) => {
    const t0 = performance.now();
    return { type: 'lints', id, lints: JSON.parse(checker(kind).lint(text, lang, md)), ms: performance.now() - t0 };
  };
  await viReady;
  if (!needsFull(text, lang)) return postMessage(run('vi'));
  if (!loaded.full) {
    // Show the Vietnamese findings while the dictionaries arrive, and keep them if they do not.
    let first = { type: 'lints', id, lints: null };
    if (lang === 'auto') try { first = run('vi'); } catch { /* nothing to show yet */ }
    postMessage({ ...first, partial: true });
    try { await full(); } catch (e) { return postMessage({ type: 'error', id, what: 'full', message: e.message }); }
    postMessage({ type: 'rules', rules: rules(), full: true });
  }
  postMessage(run('full'));
}

onmessage = async ({ data }) => {
  try {
    if (data.type === 'lint') await lint(data);
    else if (data.type === 'rules') {
      await viReady;
      if (data.full) await full();
      postMessage({ type: 'rules', rules: rules(), full: !!loaded.full });
    }
  } catch (e) {
    postMessage({ type: 'error', id: data.id, what: loaded.vi ? 'check' : 'vi', message: e?.message ?? String(e) });
  }
};
