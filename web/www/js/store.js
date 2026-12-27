// Documents and settings, kept in this browser's localStorage only.

const DOC = 'fumint-doc:', SETTINGS = 'fumint-settings', CURRENT = 'fumint-current', FIXED = 'fumint-fixed';
export const DEFAULTS = {
  ui: '', theme: 'auto', size: 18, preset: '', tone: 'auto', dialect: 'american', explain: false,
  words: [], disabled: [], rail: true, aiEndpoint: 'http://127.0.0.1:11434/v1', aiModel: '',
};

const parse = (s, fallback) => { try { return JSON.parse(s) ?? fallback; } catch { return fallback; } };
const get = (k) => { try { return localStorage.getItem(k); } catch { return null; } };

const list = (x) => (Array.isArray(x) ? [...new Set(x.filter((s) => typeof s === 'string' && s))] : []);

function cleanSettings(raw) {
  const s = { ...DEFAULTS };
  for (const k of Object.keys(DEFAULTS)) if (raw && typeof raw[k] === typeof DEFAULTS[k]) s[k] = raw[k];
  s.words = list(s.words);
  s.disabled = list(s.disabled);
  if (![16, 18, 20].includes(s.size)) s.size = 18;
  return s;
}

function cleanDoc(d) {
  if (!d || typeof d.id !== 'string' || typeof d.text !== 'string') return null;
  const time = (t) => (Number.isFinite(t) ? t : Date.now());
  return {
    id: d.id, text: d.text, title: typeof d.title === 'string' ? d.title : '', md: d.md === true,
    lang: ['vi', 'ja', 'en'].includes(d.lang) ? d.lang : 'auto', ignored: list(d.ignored), created: time(d.created), updated: time(d.updated),
  };
}

export class Store {
  /** `onError` is told when the browser refuses to save. */
  constructor(onError) {
    this.onError = onError;
    this.settings = cleanSettings(parse(get(SETTINGS), {}));
    this.docs = new Map();
    let keys = [];
    try { keys = Object.keys(localStorage); } catch { /* storage is blocked: work in memory */ }
    for (const k of keys) if (k.startsWith(DOC)) { const d = cleanDoc(parse(get(k), null)); if (d) this.docs.set(d.id, d); }
    this.fixed = +get(FIXED) || 0;
    this.fresh = !this.docs.size;
    this.migrate();
  }

  // Before 2027 the page kept a single draft and the theme under their own keys.
  migrate() {
    const draft = get('fumint-draft'), theme = get('fumint-theme');
    if (theme) { this.saveSettings({ theme }); this.remove_('fumint-theme'); }
    if (draft?.trim()) {
      this.fresh = false;
      if (this.save(this.create({ text: draft }))) this.remove_('fumint-draft');
    }
  }

  put_(key, value) {
    try { localStorage.setItem(key, value); return true; } catch (e) { this.onError?.(e); return false; }
  }
  remove_(key) { try { localStorage.removeItem(key); } catch { /* blocked */ } }

  create(fields = {}) {
    const now = Date.now();
    const doc = cleanDoc({ created: now, updated: now, text: '', ...fields, id: crypto.randomUUID() });
    this.docs.set(doc.id, doc);
    return doc;
  }
  save(doc) { this.docs.set(doc.id, doc); return this.put_(DOC + doc.id, JSON.stringify(doc)); }
  remove(id) { this.docs.delete(id); this.remove_(DOC + id); }
  sorted() { return [...this.docs.values()].sort((a, b) => b.updated - a.updated); }

  get current() { return this.docs.get(get(CURRENT)) ?? this.sorted()[0]; }
  setCurrent(id) { this.put_(CURRENT, id); }

  saveSettings(patch) { Object.assign(this.settings, patch); return this.put_(SETTINGS, JSON.stringify(this.settings)); }
  countFixes(n) { this.fixed += n; this.put_(FIXED, String(this.fixed)); }

  /** Another tab changed something. Returns "settings", a document id, or null. */
  sync(key) {
    if (key === SETTINGS) { this.settings = cleanSettings(parse(get(key), {})); return 'settings'; }
    if (!key?.startsWith(DOC)) return null;
    const id = key.slice(DOC.length), doc = cleanDoc(parse(get(key), null));
    if (doc) this.docs.set(id, doc); else this.docs.delete(id);
    return id;
  }

  backup() { return JSON.stringify({ app: 'fumint', version: 1, settings: this.settings, docs: this.sorted() }, null, 2); }

  /** Adds the documents and dictionary words of a backup; nothing existing is replaced. */
  restore(text) {
    const data = parse(text, null);
    if (data?.app !== 'fumint' || !Array.isArray(data.docs)) throw new Error('bad-file');
    const seen = new Set([...this.docs.values()].map((d) => `${d.title}\0${d.text}`));
    let added = 0;
    for (const raw of data.docs) {
      const d = cleanDoc(raw);
      if (!d || seen.has(`${d.title}\0${d.text}`)) continue;
      if (!this.save(this.create(d))) break;
      added++;
    }
    this.saveSettings({ words: list([...this.settings.words, ...list(data.settings?.words)]) });
    return added;
  }
}
