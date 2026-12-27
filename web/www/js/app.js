import { t, localize, setUi, uiLang, browserUi, number, SAMPLES } from './i18n.js';
import { Store } from './store.js';
import { readFile, download } from './files.js';
import { ruleName } from './rules.js';
import * as T from './text.js';
import * as AI from './ai.js';

const $ = (id) => document.getElementById(id);
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
// Spaces are drawn only where they are the point: at an end, or doubled.
const visible = (s) => (/^\s|\s$|\s\s/.test(s) ? esc(s).replace(/ /g, '␣').replace(/\n/g, '↵') : esc(s));
const isMac = /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = isMac ? '⌘' : 'Ctrl+', ALT = isMac ? '⌥' : 'Alt+';
const GROUPS = ['spelling', 'grammar', 'style'];
const LIST_MAX = 200;
const text = $('text');

const store = new Store(() => toast(t('saveFailed'), t('saveFile'), saveToDisk));
let doc = null;
let last = '';        // the text the findings belong to
let raw = [];         // every finding of the last check
let lints = [];       // those not ignored
let checked = false;  // a complete check of this document has finished
let active = '';      // uid of the finding the card shows
let filter = 'all';
let saveTimer = 0, checkTimer = 0;

// --- toast --------------------------------------------------------------------------------

let toastTimer = 0;
function toast(message, action, run) {
  const el = $('toast');
  el.innerHTML = `<span>${esc(message)}</span>`;
  if (action) {
    const b = document.createElement('button');
    b.type = 'button'; b.textContent = action;
    b.onclick = () => { el.hidden = true; run(); };
    el.append(b);
  }
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.hidden = true; }, action ? 9000 : 3500);
}

// --- documents ----------------------------------------------------------------------------

const isBlank = (d) => !d.text.trim() && !d.title.trim();
const nameOf = (d) => T.titleOf(d) || t('untitled');

function flush() {
  clearTimeout(saveTimer);
  if (!saveTimer) return;
  saveTimer = 0;
  if (doc) store.save(doc);
  renderDocs();
}
function touch() {
  doc.updated = Date.now();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(flush, 400);
}

function openDoc(next, focus = true) {
  flush();
  stopRewrite();
  if (doc && doc !== next && isBlank(doc)) store.remove(doc.id);
  doc = next;
  store.setCurrent(doc.id);
  text.value = doc.text;
  last = text.value;
  $('title').value = doc.title;
  $('lang').value = doc.lang;
  $('md').checked = doc.md;
  raw = lints = [];
  checked = false; active = ''; filter = 'all'; ai.result = null; ai.error = null;
  $('center').scrollTop = 0;
  document.body.classList.remove('railopen');
  if ($('toast').querySelector('button')) $('toast').hidden = true; // its undo belongs to the other document
  render(); renderDocs(); renderAi(); check();
  if (focus && matchMedia('(hover:hover)').matches) text.focus({ preventScroll: true });
}
function newDoc(fields) { openDoc(!fields && doc && isBlank(doc) ? doc : store.create(fields)); }

function deleteDoc(id) {
  if (doc.id === id) flush();
  const gone = store.docs.get(id);
  if (!gone) return;
  const name = nameOf(gone);
  store.remove(id);
  if (doc.id === id) { doc = null; openDoc(store.sorted()[0] ?? store.create(), false); } else renderDocs();
  toast(t('deleted', name), t('restore'), () => { store.save(gone); openDoc(gone); });
}

function renderDocs() {
  const q = T.fold($('docSearch').value.trim());
  const date = new Intl.DateTimeFormat(uiLang(), { day: 'numeric', month: 'short' });
  const docs = store.sorted().filter((d) => !q || T.fold(`${d.title}\n${d.text}`).includes(q));
  $('docs').innerHTML = docs.map((d) =>
    `<li${d === doc ? ' class="on"' : ''}><button type="button" class="open" data-open="${esc(d.id)}"${d === doc ? ' aria-current="true"' : ''}><span>${esc(nameOf(d))}</span><small>${esc(date.format(d.updated))}</small></button>` +
    (d === doc && isBlank(d) ? '' : `<button type="button" class="icon del" data-del="${esc(d.id)}" aria-label="${esc(t('deleteDoc'))}: ${esc(nameOf(d))}" title="${esc(t('deleteDoc'))}"><svg><use href="#i-x"/></svg></button>`) + '</li>').join('') ||
    `<li class="none">${esc(t('noMatch'))}</li>`;
  $('fixedTotal').textContent = store.fixed ? `${t('fixedTotal', number(store.fixed))}.` : '';
  document.title = isBlank(doc) ? 'Fumint' : `${nameOf(doc)} | Fumint`;
}
$('docs').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (b?.dataset.del) deleteDoc(b.dataset.del);
  else if (b && b.dataset.open !== doc.id) openDoc(store.docs.get(b.dataset.open));
  else if (b) document.body.classList.remove('railopen');
});
$('docSearch').addEventListener('input', renderDocs);
$('newBtn').onclick = () => newDoc();

async function openFiles(files) {
  for (const f of files) {
    try { const d = store.create(await readFile(f)); store.save(d); openDoc(d); }
    catch (e) { toast(t(e.message === 'too-large' ? 'tooLarge' : 'badFile', f.name)); }
  }
}
const pickFile = () => $('file').click();
$('openBtn').onclick = pickFile;
$('file').onchange = (e) => { openFiles([...e.target.files]); e.target.value = ''; };

let dragDepth = 0;
const hasFiles = (e) => e.dataTransfer?.types.includes('Files');
addEventListener('dragenter', (e) => { if (hasFiles(e)) { dragDepth++; $('drop').hidden = false; } });
addEventListener('dragleave', (e) => { if (hasFiles(e) && --dragDepth <= 0) { dragDepth = 0; $('drop').hidden = true; } });
addEventListener('dragover', (e) => { if (hasFiles(e)) e.preventDefault(); });
addEventListener('drop', (e) => { if (!hasFiles(e)) return; e.preventDefault(); dragDepth = 0; $('drop').hidden = true; openFiles([...e.dataTransfer.files]); });

function saveToDisk() { download(`${nameOf(doc)}.${doc.md ? 'md' : 'txt'}`, text.value, doc.md ? 'text/markdown' : 'text/plain'); }
async function copyAll() {
  try { await navigator.clipboard.writeText(text.value); toast(t('copied')); }
  catch { text.focus(); text.select(); toast(t('copyFailed')); }
}
$('saveBtn').onclick = saveToDisk;
$('copyBtn').onclick = copyAll;

$('title').addEventListener('input', (e) => { doc.title = e.target.value; touch(); });
$('title').addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); text.focus(); } });
$('lang').onchange = (e) => { doc.lang = e.target.value; touch(); check(); };
$('md').onchange = (e) => { doc.md = e.target.checked; touch(); check(); };
$('start').addEventListener('click', (e) => { const s = e.target.dataset.sample; if (s) edit(0, text.value.length, SAMPLES[s]); });

addEventListener('storage', (e) => {
  const what = store.sync(e.key);
  if (what === 'settings') { applySettings(); return; }
  if (!what) return;
  const theirs = store.docs.get(doc.id);
  if (!theirs) store.docs.set(doc.id, doc); // deleted in another tab: stays open here
  else if (theirs !== doc) {
    if (saveTimer || theirs.text === doc.text) store.docs.set(doc.id, doc);
    else openDoc(theirs, false);
  }
  renderDocs();
});
addEventListener('pagehide', flush);
document.addEventListener('visibilitychange', () => { if (document.hidden) flush(); });

// --- checking -----------------------------------------------------------------------------

const worker = new Worker(new URL('./worker.js', import.meta.url), { type: 'module' });
let seq = 0, inflight = 0, queued = false, sent = '';
let rules = [], rulesFull = false;

function check() {
  clearTimeout(checkTimer);
  if (inflight) { queued = true; return; }
  queued = false;
  inflight = ++seq;
  sent = text.value;
  const s = store.settings;
  worker.postMessage({
    type: 'lint', id: seq, text: sent, lang: doc.lang, md: doc.md,
    config: { disabled: s.disabled, tone: s.tone, words: s.words, explain: s.explain, preset: s.preset, dialect: s.dialect },
  });
}
const scheduleCheck = () => { clearTimeout(checkTimer); checkTimer = setTimeout(check, 120); };

function status(message, retry) {
  $('status').textContent = message;
  if (!retry) return;
  const b = document.createElement('button');
  b.type = 'button'; b.className = 'link'; b.textContent = t('retry'); b.onclick = retry;
  $('status').append(' ', b);
}

const mb = (n) => (n / 1048576).toLocaleString(uiLang(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
worker.onmessage = ({ data }) => {
  if (data.type === 'progress') {
    status(data.got === data.total ? t('unpacking') : t('loadingFull', mb(data.got) + (data.total ? ` / ${mb(data.total)}` : '')));
    return;
  }
  if (data.type === 'rules') { rules = data.rules; rulesFull = data.full; renderRules(); return; }
  const current = data.id === seq && !queued && sent === text.value;
  if (data.id === inflight) inflight = 0;
  if (data.type === 'error') {
    if (data.what === 'full') { status(t('fullFailed'), check); if (!data.id) renderRules(); }
    else status(t(data.what === 'vi' ? 'viFailed' : 'checkFailed', data.message));
  } else if (current) {
    if (data.lints) take(data.lints);
    if (!data.partial) { checked = true; status(''); renderSeal(); renderList(); }
  }
  if (queued) check();
};
worker.onerror = (e) => { inflight = 0; status(t('viFailed', e.message || 'worker')); };

/** Give findings names that survive a new check: rule, text and occurrence. */
function take(found) {
  const seen = new Map();
  raw = found.map((l) => {
    const key = T.ignoreKey(l), n = seen.get(key) ?? 0;
    seen.set(key, n + 1);
    return { ...l, uid: `${key}\u001f${n}`, group: T.groupOf(l) };
  });
  last = text.value;
  refilter();
}
function refilter() {
  const off = new Set(doc.ignored);
  lints = raw.filter((l) => !off.has(T.ignoreKey(l)));
  render();
}

// --- editing ------------------------------------------------------------------------------

/** Replaces a range the way typing does, so the browser's own undo covers it. */
function edit(start, end, value) {
  text.focus({ preventScroll: true });
  text.setSelectionRange(start, end);
  const before = text.value, want = before.slice(0, start) + value + before.slice(end);
  if (want === before) return;
  document.execCommand(value ? 'insertText' : 'delete', false, value);
  if (text.value !== want) {
    text.value = before;
    text.setRangeText(value, start, end, 'end');
    text.dispatchEvent(new Event('input'));
  }
}
const undo = () => { text.focus({ preventScroll: true }); document.execCommand('undo'); };
$('undoBtn').onclick = undo;

function onInput() {
  raw = T.shiftLints(raw, last, text.value);
  lints = T.shiftLints(lints, last, text.value);
  last = text.value;
  doc.text = last;
  closeCard();
  renderPaper();
  touch();
  scheduleCheck();
}
text.addEventListener('input', onInput);

const byUid = (uid) => lints.find((l) => l.uid === uid);

function applyFix(l, s) {
  const original = text.value.slice(l.start16, l.end16);
  if (original !== l.text) return check();
  store.countFixes(1);
  edit(l.start16, l.end16, T.replacement(l, s, original));
  check();
}
function fixEverything() {
  const { text: next, count } = T.fixAll(text.value, lints);
  if (!count) return;
  store.countFixes(count);
  const c = T.changedRange(text.value, next);
  edit(c.start, c.end, c.text);
  check();
  toast(t('fixedN', number(count)), t('undo'), () => { store.countFixes(-count); undo(); });
}
$('fixAll').onclick = fixEverything;

function ignore(l) { doc.ignored.push(T.ignoreKey(l)); touch(); closeCard(); refilter(); }
$('ignored').onclick = () => { doc.ignored = []; touch(); refilter(); };
function addWord(l) {
  const word = l.text.trim(), words = store.settings.words;
  store.saveSettings({ words: [...words, word] });
  closeCard(); check();
  toast(t('wordAdded', word), t('undo'), () => { store.saveSettings({ words: store.settings.words.filter((w) => w !== word) }); check(); });
}
function disableRule(l) {
  store.saveSettings({ disabled: [...store.settings.disabled, l.rule] });
  closeCard(); check();
  toast(t('ruleOff', `“${ruleName(l.lang, l.rule)}”`), t('undo'), () => { store.saveSettings({ disabled: store.settings.disabled.filter((r) => r !== l.rule) }); check(); });
}
const canAddWord = (l) => l.group === 'spelling' && /^[\p{L}\p{N}\p{M}][\p{L}\p{N}\p{M} .'’+-]*$/u.test(l.text);

// --- rendering ----------------------------------------------------------------------------

function render() { renderPaper(); renderList(); renderSeal(); }

function renderPaper() {
  const s = text.value;
  let html = '', pos = 0;
  for (const l of lints) {
    if (l.start16 < pos) continue;
    html += `${esc(s.slice(pos, l.start16))}<mark class="${l.group}${l.uid === active ? ' on' : ''}" data-at="${l.start16}">${esc(s.slice(l.start16, l.end16)) || ' '}</mark>`;
    pos = l.end16;
  }
  $('hl').innerHTML = `${html}${esc(s.slice(pos))}\n`;
  $('start').hidden = !!s;
  const n = T.stats(s);
  $('stats').textContent = [n.words && t('words', number(n.words)), n.cjk && t('cjk', number(n.cjk)), n.chars && t('chars', number(n.chars)), n.minutes && t('minutes', number(n.minutes))].filter(Boolean).join(', ');
}

function renderSeal() {
  const clean = !lints.length && !raw.length && !!text.value.trim();
  if (!clean) $('hanko').classList.remove('show');
  else if (checked) $('hanko').classList.add('show');
}

function suggestionButtons(l) {
  return l.suggestions.slice(0, 5).map((s, j) =>
    `<button type="button" class="fix" data-act="fix" data-j="${j}">${s.kind === 'remove' ? esc(t('remove')) : s.kind === 'insert_after' ? esc(t('insert', s.text)) : visible(s.text)}</button>`).join('');
}
const moreButtons = (l) =>
  `<button type="button" class="link" data-act="ignore">${esc(t('ignore'))}</button>` +
  (canAddWord(l) ? `<button type="button" class="link" data-act="word">${esc(t('addWord'))}</button>` : '') +
  `<button type="button" class="link" data-act="rule">${esc(t('disableRule'))}</button>`;

/** The finding in its sentence, a few words either side. */
function context(l) {
  const s = text.value;
  let from = Math.max(s.lastIndexOf('\n', l.start16 - 1) + 1, l.start16 - 22);
  const nl = s.indexOf('\n', l.end16);
  let to = Math.min(nl < 0 ? s.length : nl, l.end16 + 22);
  // Cut at a space where there is one, not inside a word.
  if (from && s[from - 1] !== '\n') { const sp = s.indexOf(' ', from - 1); if (sp >= 0 && sp < l.start16 - 1) from = sp + 1; }
  if (to < s.length && s[to] !== '\n') { const sp = s.lastIndexOf(' ', to); if (sp > l.end16) to = sp; }
  const clip = (x) => x.replace(/^[\udc00-\udfff]|[\ud800-\udbff]$/g, '');
  const long = l.text.length > 60 ? `${clip(l.text.slice(0, 58))}…` : l.text;
  return `<span class="ctx">${from && s[from - 1] !== '\n' ? '…' : ''}${esc(clip(s.slice(from, l.start16)))}<b class="${l.group}">${visible(long)}</b>${esc(clip(s.slice(l.end16, to)))}${to < s.length && s[to] !== '\n' ? '…' : ''}</span>`;
}

let refocus = -1; // list position to return the keyboard to after a fix
function renderList() {
  const counts = Object.fromEntries(GROUPS.map((g) => [g, lints.filter((l) => l.group === g).length]));
  if (filter !== 'all' && !counts[filter]) filter = 'all';
  const kept = document.activeElement?.closest?.('#filters')?.contains(document.activeElement) ? document.activeElement.dataset.g : null;
  $('filters').hidden = !lints.length;
  $('filters').innerHTML = ['all', ...GROUPS.filter((g) => counts[g])].map((g) =>
    `<button type="button" class="${g}" data-g="${g}" aria-pressed="${g === filter}">${esc(t(g))} <b>${number(g === 'all' ? lints.length : counts[g])}</b></button>`).join('');
  if (kept) $('filters').querySelector(`[data-g="${kept}"]`)?.focus();

  $('count').textContent = $('fabCount').textContent = lints.length ? number(lints.length) : '';
  const sure = T.fixAll(text.value, lints).count;
  $('fixAll').hidden = !sure;
  $('fixAll').textContent = t('fixN', number(sure));
  const hidden = raw.length - lints.length;
  $('ignored').hidden = !hidden;
  $('ignored').textContent = t('ignoredN', number(hidden));

  const list = $('list'), top = list.scrollTop;
  const shown = lints.filter((l) => filter === 'all' || l.group === filter);
  list.innerHTML = shown.slice(0, LIST_MAX).map((l) =>
    `<li class="${l.group}${l.uid === active ? ' on' : ''}" data-uid="${esc(l.uid)}"><button type="button" class="where" data-act="show" title="${esc(t('line', number(l.line)))}">${context(l)}</button><p>${esc(l.message)}</p><div class="acts">${suggestionButtons(l)}${moreButtons(l)}</div></li>`).join('') +
    (shown.length > LIST_MAX ? `<li class="none">${esc(t('more', number(shown.length - LIST_MAX)))}</li>` : '') +
    (!lints.length && (checked || !text.value.trim()) ? `<li class="none${text.value.trim() ? ' ok' : ''}">${esc(t(text.value.trim() ? 'clean' : 'emptyNotes'))}</li>` : '');
  list.scrollTop = top;
  if (refocus >= 0 && !inflight) {
    const items = list.querySelectorAll('li[data-uid]');
    items[Math.min(refocus, items.length - 1)]?.querySelector('.fix, .where').focus();
    refocus = -1;
  }
}
$('filters').addEventListener('click', (e) => { const g = e.target.closest('button')?.dataset.g; if (g) { filter = g; renderList(); } });

function act(e, l) {
  const b = e.target.closest('button');
  if (!b || !l) return;
  // A click without a pointer came from the keyboard: stay in the list.
  const li = b.closest('li');
  if (e.detail === 0 && li && b.dataset.act !== 'show') refocus = [...$('list').children].indexOf(li);
  ({ fix: () => applyFix(l, l.suggestions[+b.dataset.j]), ignore: () => ignore(l), word: () => addWord(l), rule: () => disableRule(l), show: () => show(l) })[b.dataset.act]?.();
}
$('list').addEventListener('click', (e) => act(e, byUid(e.target.closest('li')?.dataset.uid)));

// --- the card beside a finding --------------------------------------------------------------

const card = $('card');
const markOf = (l) => $('hl').querySelector(`mark[data-at="${l.start16}"]`);

function show(l, select = true) {
  active = l.uid;
  document.body.classList.remove('notesopen');
  for (const m of $('hl').querySelectorAll('mark.on')) m.classList.remove('on');
  const mark = markOf(l);
  mark?.classList.add('on');
  for (const li of $('list').children) li.classList.toggle('on', li.dataset.uid === l.uid);
  $('list').querySelector('li.on')?.scrollIntoView({ block: 'nearest' });
  if (select) { text.focus({ preventScroll: true }); text.setSelectionRange(l.start16, l.end16); }
  mark?.scrollIntoView({ block: 'nearest' });
  card.className = `card ${l.group}`;
  card.setAttribute('aria-label', t(l.group));
  card.innerHTML = `<p><strong>${esc(t(l.group))}</strong> ${esc(l.message)}</p>${l.suggestions.length ? `<div class="sugg">${suggestionButtons(l)}</div>` : ''}<div class="acts">${moreButtons(l)}</div>`;
  card.hidden = false;
  placeCard();
}
function placeCard() {
  const l = byUid(active), mark = l && !card.hidden && markOf(l);
  if (!mark) return;
  const r = mark.getClientRects()[0], box = $('center').getBoundingClientRect();
  if (r.bottom < box.top || r.top > box.bottom) return closeCard();
  const w = card.offsetWidth, h = card.offsetHeight;
  card.style.left = `${Math.max(8, Math.min(r.left - 12, innerWidth - w - 8))}px`;
  card.style.top = `${r.bottom + 8 + h > innerHeight ? Math.max(8, r.top - h - 8) : r.bottom + 8}px`;
}
function closeCard() {
  if (card.hidden && !active) return;
  card.hidden = true; active = '';
  for (const el of document.querySelectorAll('mark.on, #list li.on')) el.classList.remove('on');
}
card.addEventListener('mousedown', (e) => e.preventDefault()); // keep the cursor in the text
card.addEventListener('click', (e) => act(e, byUid(active)));
text.addEventListener('click', () => {
  if (text.selectionStart !== text.selectionEnd) return;
  const at = text.selectionStart, l = lints.find((x) => x.start16 <= at && at <= x.end16);
  if (l) show(l, false); else closeCard();
});
document.addEventListener('mousedown', (e) => { if (!card.contains(e.target) && e.target !== text) closeCard(); });
$('center').addEventListener('scroll', placeCard);
addEventListener('resize', placeCard);

function step(dir) {
  if (!lints.length) return;
  let i = lints.findIndex((l) => l.uid === active);
  if (i < 0) { // from the cursor
    const at = text.selectionStart;
    i = dir > 0 ? lints.findIndex((l) => l.start16 >= at) : lints.findLastIndex((l) => l.end16 <= at);
    if (i < 0) i = dir > 0 ? 0 : lints.length - 1;
  } else i = (i + dir + lints.length) % lints.length;
  show(lints[i]);
}
function applyFirst() { const l = byUid(active); if (l?.suggestions.length) applyFix(l, l.suggestions[0]); }

// --- rewriting with a local model -----------------------------------------------------------

const ai = { style: 'proofread', models: null, error: null, busy: '', result: null, abort: null };
const paneAi = $('paneAi');

function passage() {
  let a = text.selectionStart, b = text.selectionEnd;
  if (a === b) [a, b] = T.paragraphAt(text.value, a);
  while (a < b && /\s/.test(text.value[a])) a++;
  while (b > a && /\s/.test(text.value[b - 1])) b--;
  return { start: a, end: b, text: text.value.slice(a, b) };
}
function aiMessage(e) {
  const code = (c) => `<code>${esc(c)}</code>`;
  switch (e) {
    case 'not-local': return `<p>${esc(t('aiNotLocal'))}</p>`;
    case 'unreachable': return `<p>${esc(t('aiUnreachable'))}</p>${code('ollama pull qwen2.5:7b')}${code(`OLLAMA_ORIGINS=${location.origin} ollama serve`)}`;
    case 'no-models': return `<p>${esc(t('aiNoModels'))}</p>${code('ollama pull qwen2.5:7b')}`;
    case 'changed-words': return `<p>${esc(t('aiChanged'))}</p>`;
    case 'moved': return `<p>${esc(t('moved'))}</p>`;
    default: return `<p>${esc(t('aiFailed', e))}</p>`;
  }
}
function renderAi() {
  if (paneAi.hidden) return;
  const s = store.settings, r = ai.result, ready = !!(ai.models?.length || (s.aiModel && !ai.models));
  const names = [...new Set([...(ai.models ?? []), ...(s.aiModel ? [s.aiModel] : [])])];
  paneAi.innerHTML =
    `<p class="intro">${esc(t('aiIntro'))}</p>` +
    (ai.error ? `<div class="problem" role="alert">${aiMessage(ai.error)}</div>` : '') +
    (ready
      ? `<div class="styles" role="group" aria-label="${esc(t('rewrite'))}">${AI.STYLES.map((k) => `<button type="button" data-style="${k}" aria-pressed="${k === ai.style}">${esc(t(k))}</button>`).join('')}</div>
         <h3>${esc(t('passage'))}</h3><blockquote id="passage"></blockquote>
         <button type="button" class="main" data-ai="${ai.busy === 'run' ? 'stop' : 'run'}">${esc(t(ai.busy === 'run' ? 'stop' : 'rewrite'))}</button>
         ${ai.busy === 'run' ? `<p class="busy" role="status">${esc(t('thinking'))}</p>` : ''}`
      : '') +
    (r ? `<div class="result" role="status">${r.text === r.original ? `<p>${esc(t('sameText'))}</p>` :
      `<p class="diff">${T.wordDiff(r.original, r.text).map((p) => (p.op === 'same' ? esc(p.text) : `<${p.op}>${esc(p.text)}</${p.op}>`)).join('')}</p>
       <div class="acts"><button type="button" class="fix" data-ai="replace">${esc(t('replace'))}</button><button type="button" class="link" data-ai="discard">${esc(t('discard'))}</button></div>`}</div>` : '') +
    `<details${ready ? '' : ' open'}><summary>${esc(t('model'))}</summary>
      <label>${esc(t('endpoint'))}<input type="url" id="aiEndpoint" value="${esc(s.aiEndpoint)}" spellcheck="false"></label>
      ${names.length ? `<label>${esc(t('model'))}<select id="aiModel">${names.map((m) => `<option${m === s.aiModel ? ' selected' : ''}>${esc(m)}</option>`).join('')}</select></label>` : ''}
      <button type="button" class="${ready ? '' : 'main'}" data-ai="connect"${ai.busy === 'connect' ? ' disabled' : ''}>${esc(t(ai.busy === 'connect' ? 'connecting' : 'connect'))}</button></details>`;
  renderPassage();
}
function renderPassage() {
  const el = $('passage');
  if (!el) return;
  const p = passage().text;
  el.textContent = p ? (p.length > 240 ? `${p.slice(0, 160)} … ${p.slice(-60)}` : p) : t('noPassage');
  const run = paneAi.querySelector('[data-ai=run]');
  if (run) run.disabled = !p;
}
document.addEventListener('selectionchange', () => { if (!paneAi.hidden && document.activeElement === text) renderPassage(); });

async function connect() {
  const endpoint = AI.localEndpoint($('aiEndpoint').value);
  if (!endpoint) { ai.error = 'not-local'; return renderAi(); }
  store.saveSettings({ aiEndpoint: endpoint });
  ai.error = null; ai.busy = 'connect'; renderAi();
  try {
    ai.models = await AI.models(endpoint, AbortSignal.timeout(8000));
    if (!ai.models.length) ai.error = 'no-models';
    if (!ai.models.includes(store.settings.aiModel)) store.saveSettings({ aiModel: ai.models[0] ?? '' });
  } catch (e) { ai.models = []; store.saveSettings({ aiModel: '' }); ai.error = e.name === 'AbortError' || e.name === 'TimeoutError' ? 'unreachable' : e.message; }
  ai.busy = ''; renderAi();
}
function stopRewrite() { ai.abort?.abort(); ai.abort = null; ai.busy = ''; }
async function runRewrite() {
  const p = passage();
  if (!p.text) return;
  const abort = ai.abort = new AbortController(), s = store.settings;
  ai.error = ai.result = null; ai.busy = 'run'; renderAi();
  try {
    const out = await AI.rewrite({ endpoint: s.aiEndpoint, model: s.aiModel, text: p.text, style: ai.style, lang: T.guessLang(p.text, doc.lang), signal: abort.signal });
    if (ai.abort !== abort) return;
    ai.result = { text: out, original: p.text, start: p.start };
  } catch (e) { if (ai.abort !== abort) return; ai.error = e.message; }
  ai.abort = null; ai.busy = ''; renderAi();
}
function replacePassage() {
  const { start, original, text: next } = ai.result;
  // The passage may have moved while the model was thinking, but it must still be the same one.
  const same = text.value.startsWith(original, start) ? start : text.value.indexOf(original);
  if (same < 0 || (same !== start && text.value.indexOf(original, same + 1) >= 0)) ai.error = 'moved';
  else edit(same, same + original.length, next);
  ai.result = null;
  renderAi();
}
paneAi.addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  if (b.dataset.style) {
    ai.style = b.dataset.style;
    for (const x of paneAi.querySelectorAll('[data-style]')) x.setAttribute('aria-pressed', String(x === b));
  }
  ({ run: runRewrite, stop: () => { stopRewrite(); renderAi(); }, connect, replace: replacePassage, discard: () => { ai.result = null; renderAi(); } })[b.dataset.ai]?.();
});
paneAi.addEventListener('change', (e) => { if (e.target.id === 'aiModel') store.saveSettings({ aiModel: e.target.value }); });

function selectTab(name, focus) {
  for (const [tab, pane, on] of [['tabFind', 'paneFind', name === 'find'], ['tabAi', 'paneAi', name === 'ai']]) {
    $(tab).setAttribute('aria-selected', String(on));
    $(tab).tabIndex = on ? 0 : -1;
    $(pane).hidden = !on;
    if (on && focus) $(tab).focus();
  }
  renderAi();
}
$('tabFind').onclick = () => selectTab('find');
$('tabAi').onclick = () => selectTab('ai');
document.querySelector('.tabs').addEventListener('keydown', (e) => {
  if (e.target.role === 'tab' && ['ArrowLeft', 'ArrowRight'].includes(e.key)) selectTab($('paneAi').hidden ? 'ai' : 'find', true);
});

// --- layout ---------------------------------------------------------------------------------

const narrow = matchMedia('(max-width: 900px)');
function toggleRail() {
  if (narrow.matches) return document.body.classList.toggle('railopen');
  store.saveSettings({ rail: !store.settings.rail });
  applyLayout();
}
function applyLayout() {
  document.body.classList.toggle('norail', !store.settings.rail);
  $('railBtn').setAttribute('aria-expanded', String(store.settings.rail));
}
$('railBtn').onclick = toggleRail;
$('desk').addEventListener('click', (e) => { if (e.target === $('desk')) document.body.classList.remove('railopen', 'notesopen'); });
$('fab').onclick = () => { closeCard(); document.body.classList.add('notesopen'); };
$('notesClose').onclick = () => document.body.classList.remove('notesopen');

function setZen(on) {
  closeCard();
  document.body.classList.toggle('zen', on);
  $('zenBtn').setAttribute('aria-pressed', String(on));
  text.focus({ preventScroll: true });
}
const toggleZen = () => setZen(!document.body.classList.contains('zen'));
$('zenBtn').onclick = toggleZen;
$('zenExit').onclick = () => setZen(false);

function applySettings() {
  const s = store.settings, root = document.documentElement;
  if (s.theme === 'auto') delete root.dataset.theme; else root.dataset.theme = s.theme;
  root.style.setProperty('--size', `${s.size}px`);
  root.style.setProperty('--line', `${{ 16: 28, 18: 32, 20: 36 }[s.size]}px`);
  setUi(s.ui || browserUi());
  localize();
  $('paletteKey').textContent = `${MOD}K`;
  applyLayout(); render(); renderDocs(); renderAi(); check();
}

// --- settings -------------------------------------------------------------------------------

const settings = $('settings');
const choice = (key, label, options) =>
  `<label class="row"><span>${esc(t(label))}</span><select data-set="${key}">${options.map(([v, k]) => `<option value="${v}"${String(store.settings[key]) === String(v) ? ' selected' : ''}>${esc(k)}</option>`).join('')}</select></label>`;

function renderSettings() {
  const s = store.settings;
  settings.innerHTML = `
    <div class="dhead"><h2 id="settingsTitle">${esc(t('settings'))}</h2><button class="icon" type="button" data-do="close" aria-label="${esc(t('close'))}"><svg><use href="#i-x"/></svg></button></div>
    <div class="dbody">
    <section><h3>${esc(t('sChecking'))}</h3>
      ${choice('preset', 'kind', [['', t('kNormal')], ['business', t('kBusiness')], ['technical', t('kTechnical')], ['official', t('kOfficial')], ['strict', t('kStrict')], ['casual', t('kCasual')]])}
      ${choice('tone', 'tone', [['auto', t('tAuto')], ['old', t('tOld')], ['new', t('tNew')]])}
      ${choice('dialect', 'dialect', ['American', 'British', 'Australian', 'Canadian', 'Indian'].map((d) => [d.toLowerCase(), t(`d${d}`)]))}
      <label class="tick"><input type="checkbox" data-set="explain"${s.explain ? ' checked' : ''}> ${esc(t('explain'))}</label></section>
    <section><h3>${esc(t('sLook'))}</h3>
      ${choice('ui', 'uiLang', [['vi', 'Tiếng Việt'], ['en', 'English'], ['ja', '日本語']].map(([v, k]) => [v, k]))}
      ${choice('theme', 'theme', [['auto', t('thAuto')], ['light', t('thLight')], ['dark', t('thDark')]])}
      ${choice('size', 'size', [[16, t('zSmall')], [18, t('zMedium')], [20, t('zLarge')]])}</section>
    <section><h3>${esc(t('sWords'))}</h3><p id="wordsHelp">${esc(t('wordsHelp'))}</p>
      <textarea id="words" rows="5" spellcheck="false" aria-label="${esc(t('sWords'))}" aria-describedby="wordsHelp">${esc(s.words.join('\n'))}</textarea></section>
    <section><h3>${esc(t('sRules'))}</h3>
      <input type="search" id="ruleSearch" placeholder="${esc(t('searchRules'))}" aria-label="${esc(t('searchRules'))}"><div id="rules"></div></section>
    <section><h3>${esc(t('sData'))}</h3><p>${esc(t('dataHelp'))}</p>
      <div class="acts"><button type="button" data-do="backup">${esc(t('backup'))}</button><button type="button" data-do="restore">${esc(t('restoreBackup'))}</button></div>
      <p><a href="https://github.com/thangldw/fumint" target="_blank" rel="noreferrer">${esc(t('source'))}</a></p></section></div>`;
  settings.querySelector('[data-set=ui]').value = uiLang();
  renderRules();
}
function renderRules() {
  const box = $('rules');
  if (!box) return;
  const q = T.fold($('ruleSearch').value.trim()), off = new Set(store.settings.disabled);
  const names = { vi: 'Tiếng Việt', ja: '日本語', en: 'English' };
  box.innerHTML = Object.keys(names).map((lang) => {
    const own = rules.filter((r) => r.lang === lang).map((r) => ({ ...r, label: ruleName(lang, r.name, r.description) }))
      .filter((r) => !q || T.fold(`${r.label} ${r.name} ${r.description}`).includes(q));
    return own.length ? `<fieldset><legend>${names[lang]}</legend>${own.map((r) => `<label class="tick" title="${esc(r.description)}"><input type="checkbox" data-rule="${esc(r.name)}"${off.has(r.name) ? '' : ' checked'}> ${esc(r.label)}</label>`).join('')}</fieldset>` : '';
  }).join('') + (rulesFull ? '' : `<button type="button" data-do="fullRules">${esc(t('loadRules'))}</button>`);
}
function openSettings() { closeCard(); renderSettings(); settings.showModal(); }
$('settingsBtn').onclick = openSettings;
settings.addEventListener('change', (e) => {
  const { set, rule } = e.target.dataset;
  if (rule) {
    // A name shared by two languages (spacing, sentence_length) is one switch.
    const others = store.settings.disabled.filter((r) => r !== rule);
    store.saveSettings({ disabled: e.target.checked ? others : [...others, rule] });
    for (const x of settings.querySelectorAll(`[data-rule="${rule}"]`)) x.checked = e.target.checked;
    check();
  } else if (set) {
    store.saveSettings({ [set]: e.target.type === 'checkbox' ? e.target.checked : set === 'size' ? +e.target.value : e.target.value });
    applySettings();
    if (set === 'ui') { renderSettings(); settings.querySelector('[data-set=ui]').focus(); }
  } else if (e.target.id === 'words') {
    store.saveSettings({ words: [...new Set(e.target.value.split('\n').map((w) => w.trim()).filter(Boolean))] });
    check();
  }
});
settings.addEventListener('input', (e) => { if (e.target.id === 'ruleSearch') renderRules(); });
settings.addEventListener('click', (e) => {
  if (e.target === settings) return settings.close();
  const b = e.target.closest('[data-do]');
  ({
    close: () => settings.close(),
    backup: () => { flush(); download(`fumint-${new Date().toISOString().slice(0, 10)}.json`, store.backup(), 'application/json'); },
    restore: () => $('backupFile').click(),
    fullRules: () => { b.disabled = true; b.textContent = t('loading'); worker.postMessage({ type: 'rules', full: true }); },
  })[b?.dataset.do]?.();
});
$('backupFile').onchange = async (e) => {
  const [file] = e.target.files;
  e.target.value = '';
  if (!file) return;
  settings.close();
  try { toast(t('restored', number(store.restore(await file.text())))); renderDocs(); check(); } catch { toast(t('badBackup')); }
};

// --- commands -------------------------------------------------------------------------------

const palette = $('palette');
let found = [], at = 0;
const commands = () => [
  [t('newDoc'), '', () => newDoc()], [t('openFile'), '', pickFile], [t('copy'), '', copyAll], [t('saveFile'), '', saveToDisk],
  [t('fixAll'), `${MOD}${isMac ? '⇧' : 'Shift+'}F`, fixEverything], [t('nextFinding'), `${ALT}↓`, () => step(1)], [t('prevFinding'), `${ALT}↑`, () => step(-1)],
  [t('applyFirst'), `${ALT}${isMac ? '↩' : 'Enter'}`, applyFirst], [t('focusMode'), `${MOD}.`, toggleZen],
  [t('rewrite'), '', () => { setZen(false); selectTab('ai', true); if (narrow.matches) document.body.classList.add('notesopen'); }],
  [t('toggleRail'), '', toggleRail], [t('settings'), '', openSettings],
  [`${t('theme')}: ${t('thLight')}`, '', () => { store.saveSettings({ theme: 'light' }); applySettings(); }],
  [`${t('theme')}: ${t('thDark')}`, '', () => { store.saveSettings({ theme: 'dark' }); applySettings(); }],
].map(([label, key, run]) => ({ label, key, run }));

function renderPalette() {
  const terms = T.fold($('query').value).split(/\s+/).filter(Boolean);
  const docs = store.sorted().filter((d) => d !== doc && !isBlank(d)).map((d) => ({ label: nameOf(d), key: t('documents'), run: () => openDoc(d) }));
  found = [...commands(), ...docs].filter((c) => terms.every((q) => T.fold(c.label).includes(q))).slice(0, 40);
  at = Math.max(0, Math.min(at, found.length - 1));
  $('results').innerHTML = found.map((c, i) => `<li role="option" id="opt${i}" data-i="${i}" aria-selected="${i === at}"><span>${esc(c.label)}</span><kbd>${esc(c.key)}</kbd></li>`).join('') || `<li class="none">${esc(t('noMatch'))}</li>`;
  $('query').setAttribute('aria-activedescendant', found.length ? `opt${at}` : '');
  $('results').querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
}
function openPalette() { if (palette.open || settings.open) return; $('query').value = ''; at = 0; renderPalette(); palette.showModal(); }
function runCommand(i) { const c = found[i]; if (c) { palette.close(); c.run(); } }
$('paletteBtn').onclick = openPalette;
$('query').addEventListener('input', () => { at = 0; renderPalette(); });
$('query').addEventListener('keydown', (e) => {
  if (e.isComposing) return;
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); at = (at + (e.key === 'ArrowDown' ? 1 : -1) + found.length) % (found.length || 1); renderPalette(); }
  else if (e.key === 'Enter') { e.preventDefault(); runCommand(at); }
});
$('results').addEventListener('click', (e) => { const li = e.target.closest('li'); if (li?.dataset.i) runCommand(+li.dataset.i); });
palette.addEventListener('click', (e) => { if (e.target === palette) palette.close(); });

document.addEventListener('keydown', (e) => {
  if (e.isComposing) return;
  const mod = isMac ? e.metaKey : e.ctrlKey, key = e.key.toLowerCase();
  if (mod && !e.shiftKey && !e.altKey && key === 'k') { e.preventDefault(); return palette.open ? palette.close() : openPalette(); }
  if (palette.open || settings.open) return;
  let run = null;
  if (mod && key === '.') run = toggleZen;
  else if (mod && e.shiftKey && key === 'f') run = fixEverything;
  else if (e.altKey && e.key === 'ArrowDown') run = () => step(1);
  else if (e.altKey && e.key === 'ArrowUp') run = () => step(-1);
  else if (e.altKey && e.key === 'Enter' && active) run = applyFirst;
  else if (e.key === 'Escape') {
    if (!card.hidden) run = closeCard;
    else if (document.body.classList.contains('notesopen') || document.body.classList.contains('railopen')) run = () => document.body.classList.remove('notesopen', 'railopen');
    else if (document.body.classList.contains('zen')) run = () => setZen(false);
  }
  if (run) { e.preventDefault(); run(); }
});

// --- start ----------------------------------------------------------------------------------

setUi(store.settings.ui || browserUi());
status(t('loading'));
doc = store.current ?? store.create({ text: store.fresh ? SAMPLES[uiLang()] : '' });
openDoc(doc, false);
applySettings();
worker.postMessage({ type: 'rules' });
if ('serviceWorker' in navigator && !new URLSearchParams(location.search).has('nosw')) navigator.serviceWorker.register('sw.js').catch(() => {});
