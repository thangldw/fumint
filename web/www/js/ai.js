// Rewriting through a language model on the user's own machine (Ollama, llama.cpp, LM Studio).
// Only loopback addresses are accepted; the page's Content-Security-Policy says the same.

export const STYLES = ['proofread', 'polite', 'formal', 'plain', 'concise', 'diacritics'];

/** The endpoint without a trailing slash, or null when it is not on this machine. */
export function localEndpoint(value) {
  let u;
  try { u = new URL(value.trim()); } catch { return null; }
  if (u.protocol !== 'http:' || !['127.0.0.1', 'localhost'].includes(u.hostname) || u.username || u.password) return null;
  return (u.origin + u.pathname).replace(/\/+$/, '');
}

// The same instructions as src/ai.rs.
const ONLY = 'Keep names, numbers, technical terms and line structure exactly. Output only the resulting text: no explanation, no quotation marks, no notes.';
const PROOF = {
  vi: 'You are a careful Vietnamese proofreader. Fix only clear mistakes: misspelled words, wrong or missing diacritics, and a wrong word chosen among words that sound alike (for example "sữa chữa" must be "sửa chữa").',
  ja: 'You are a careful Japanese proofreader. Fix only clear mistakes: 誤字・脱字, a wrong kanji chosen by kana-kanji conversion (同音異義語, for example 「以外と」 must be 「意外と」), and a clearly wrong particle (助詞).',
  en: 'You are a careful English proofreader. Fix only clear mistakes: misspelled words, a wrong word chosen among words that sound alike (for example "their" for "there"), and clear grammatical errors such as subject-verb agreement.',
};
const REWRITE = {
  ja: {
    polite: 'Rewrite the Japanese text in polite business style (です・ます体 with appropriate 敬語 toward the reader). Do not use 二重敬語.',
    plain: 'Rewrite the Japanese text in plain style (常体: だ・である).',
    formal: 'Rewrite the Japanese text in a formal written register suitable for an official document, without colloquial forms (ら抜き, い抜き).',
    concise: 'Rewrite the Japanese text more concisely, keeping every fact and the same register.',
  },
  vi: {
    polite: 'Rewrite the Vietnamese text in a polite, respectful tone suitable for a customer or a superior, keeping the same pronouns of address where they are given.',
    plain: 'Rewrite the Vietnamese text in a neutral, plain tone without honorific padding.',
    formal: 'Rewrite the Vietnamese text in a formal written register suitable for an official document, without chat abbreviations or slang.',
    concise: 'Rewrite the Vietnamese text more concisely, keeping every fact and the same tone.',
    diacritics: 'The Vietnamese text was typed without diacritics. Restore the diacritics. Do not change, add or remove any word.',
  },
  en: {
    polite: 'Rewrite the English text in a polite, courteous tone suitable for a customer or a superior.',
    plain: 'Rewrite the English text in plain language: short sentences, common words, active voice.',
    formal: 'Rewrite the English text in a formal written register suitable for an official document, without contractions or slang.',
    concise: 'Rewrite the English text more concisely, keeping every fact and the same tone.',
  },
};

export function prompt(style, lang) {
  if (style === 'proofread')
    return `${PROOF[lang]} Do not rephrase, do not change style, word order or punctuation, and do not add or remove information. If nothing is wrong, return the text unchanged. ${ONLY}`;
  return `${style === 'diacritics' ? REWRITE.vi.diacritics : REWRITE[lang][style]} Do not add or remove information. ${ONLY}`;
}

/** Drop what chat models wrap around the answer: reasoning blocks and code fences. */
export function clean(reply) {
  const s = reply.replace(/<think>[^]*?<\/think>/g, '').trim();
  const fence = s.match(/^```[^\n]*\n([^]*?)\n?```$/);
  return (fence ? fence[1] : s).trim();
}

const bare = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/g, 'd').replace(/Đ/g, 'D').replace(/\s+/g, ' ').trim();
/** True when two texts differ in diacritics alone. */
export const onlyDiacritics = (a, b) => bare(a) === bare(b);

async function call(endpoint, path, init) {
  const base = localEndpoint(endpoint);
  if (!base) throw new Error('not-local');
  let res;
  try { res = await fetch(base + path, { ...init, redirect: 'error' }); }
  catch (e) { if (e.name === 'AbortError') throw e; throw new Error('unreachable'); }
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.json();
}

export async function models(endpoint, signal) {
  const list = await call(endpoint, '/models', { signal });
  return (list.data ?? []).map((m) => m.id).filter((id) => typeof id === 'string');
}

export async function rewrite({ endpoint, model, text, style, lang, signal }) {
  const v = await call(endpoint, '/chat/completions', {
    method: 'POST', signal, headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ model, temperature: 0, stream: false, messages: [{ role: 'system', content: prompt(style, lang) }, { role: 'user', content: text }] }),
  });
  const out = clean(v.choices?.[0]?.message?.content ?? '');
  if (!out) throw new Error('empty');
  if (style === 'diacritics' && !onlyDiacritics(text, out)) throw new Error('changed-words');
  return out;
}
