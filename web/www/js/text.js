// Pure text helpers: no DOM, so `node --test web/tests` covers them.

export const hasKana = (s) => /[぀-ヿ]/.test(s);
// Four plain ASCII words in a row: worth loading the build that knows English.
export const looksEnglish = (s) => /(?:^|[^\p{L}'])[A-Za-z']{2,}(?: [A-Za-z']{2,}){3}(?![\p{L}])/u.test(s);
const hasVietnamese = (s) => /[ăâđêôơưĂÂĐÊÔƠƯ\u1ea0-\u1ef9]/.test(s);

/** Whether `text` needs the build with Japanese and English in it. */
export const needsFull = (text, lang) =>
  lang === 'ja' || lang === 'en' || (lang === 'auto' && (hasKana(text) || looksEnglish(text)));

/** The main language of a passage, for the prompts of the rewrite panel. */
export function guessLang(text, lang = 'auto') {
  if (lang !== 'auto') return lang;
  if (hasKana(text)) return 'ja';
  return !hasVietnamese(text) && looksEnglish(text) ? 'en' : 'vi';
}

const SPELLING = new Set(['Spelling', 'Typo', 'Capitalization', 'Eggcorn', 'Malapropism', 'Nonstandard']);
const STYLE = new Set(['Style', 'Enhancement', 'Readability', 'Redundancy', 'WordChoice', 'Regionalism', 'Formatting']);

/** The three groups the interface shows: "spelling" | "grammar" | "style". */
export function groupOf(lint) {
  if (lint.severity === 'info' || STYLE.has(lint.kind)) return 'style';
  return SPELLING.has(lint.kind) ? 'spelling' : 'grammar';
}

/** Lower case without diacritics, for searching ("dau cau" finds "Dấu câu"). */
export const fold = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/g, 'd').replace(/Đ/g, 'D').toLowerCase();

/** The single replaced range that turns `a` into `b`: `{start, end, text}`. */
export function changedRange(a, b) {
  const max = Math.min(a.length, b.length);
  let start = 0;
  while (start < max && a[start] === b[start]) start++;
  let tail = 0;
  while (tail < max - start && a[a.length - 1 - tail] === b[b.length - 1 - tail]) tail++;
  // Never cut a surrogate pair in half.
  const low = (s, i) => i > 0 && i < s.length && (s.charCodeAt(i) & 0xfc00) === 0xdc00;
  while (low(a, start) || low(b, start)) start--;
  while (tail && (low(a, a.length - tail) || low(b, b.length - tail))) tail--;
  return { start, end: a.length - tail, text: b.slice(start, b.length - tail) };
}

/** Findings of the old text carried over an edit; those the edit touches are dropped. */
export function shiftLints(lints, before, after) {
  if (before === after) return lints;
  const { start, end, text } = changedRange(before, after);
  const delta = text.length - (end - start);
  return lints.flatMap((l) => {
    if (l.end16 <= start && !(l.end16 === start && /^[\p{L}\p{N}]/u.test(text))) return [l];
    if (l.start16 >= end) return [{ ...l, start16: l.start16 + delta, end16: l.end16 + delta }];
    return [];
  });
}

export function replacement(lint, s, original) {
  return s.kind === 'remove' ? '' : s.kind === 'insert_after' ? original + s.text : s.text;
}

// Advice needs a decision, and an English misspelling with several candidates is a guess.
export const autoFixable = (l) =>
  l.suggestions.length > 0 && l.severity !== 'info' && !(l.lang === 'en' && l.kind === 'Spelling' && l.suggestions.length > 1);

/** `text` with the first suggestion of every certain finding applied. */
export function fixAll(text, lints) {
  let out = text, limit = Infinity, count = 0;
  for (const l of lints.filter(autoFixable).sort((a, b) => b.start16 - a.start16 || b.end16 - a.end16)) {
    if (l.end16 > limit) continue;
    out = out.slice(0, l.start16) + replacement(l, l.suggestions[0], out.slice(l.start16, l.end16)) + out.slice(l.end16);
    limit = l.start16;
    count++;
  }
  return { text: out, count };
}

// The separator must survive an HTML attribute, which U+0000 does not.
export const ignoreKey = (l) => `${l.rule}\u001f${l.text}`;

/** CJK characters count one each (about 500 a minute); other text by words (about 220). */
export function stats(text) {
  const cjk = (text.match(/[\u3040-\u30ff\u3400-\u9fff]/g) || []).length;
  const words = text.replace(/[\u3000-\u30ff\u3400-\u9fff\uff00-\uffef]/g, ' ').split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length;
  return { cjk, words, chars: [...text].length, minutes: text.trim() ? Math.max(1, Math.round(words / 220 + cjk / 500)) : 0 };
}

const segment = (s) => s.match(/[\u3040-\u30ff\u3400-\u9fff\uff00-\uffef]|\s+|[\p{L}\p{N}\p{M}'’]+|[^]/gu) || [];

/** Word-level difference as `[{op: "same" | "del" | "ins", text}]`. */
export function wordDiff(a, b) {
  const x = segment(a), y = segment(b), out = [];
  const push = (op, text) => { const last = out.at(-1); if (last?.op === op) last.text += text; else out.push({ op, text }); };
  if (x.length * y.length > 4_000_000) return [{ op: 'del', text: a }, { op: 'ins', text: b }];
  const w = y.length + 1, lcs = new Uint32Array((x.length + 1) * w);
  for (let i = x.length - 1; i >= 0; i--)
    for (let j = y.length - 1; j >= 0; j--)
      lcs[i * w + j] = x[i] === y[j] ? lcs[(i + 1) * w + j + 1] + 1 : Math.max(lcs[(i + 1) * w + j], lcs[i * w + j + 1]);
  let i = 0, j = 0;
  while (i < x.length || j < y.length) {
    if (i < x.length && j < y.length && x[i] === y[j]) { push('same', x[i]); i++; j++; }
    else if (j === y.length || (i < x.length && lcs[(i + 1) * w + j] >= lcs[i * w + j + 1])) push('del', x[i++]);
    else push('ins', y[j++]);
  }
  return out;
}

/** The paragraph (line) around `at`, as `[start, end]`. */
export function paragraphAt(text, at) {
  const start = text.lastIndexOf('\n', at - 1) + 1;
  const end = text.indexOf('\n', at);
  return [start, end < 0 ? text.length : end];
}

export const titleOf = (doc) => (doc.title || doc.text.trimStart().split('\n', 1)[0].replace(/^#+\s*/, '').slice(0, 80)).trim();
