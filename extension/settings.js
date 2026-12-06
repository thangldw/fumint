// Settings shared by the service worker, the content script's reader, the popup and options.
export const DEFAULTS = {
  enabled: true, // master switch
  disabledHosts: [], // host names where Fumint stays off
  // Long sentences are normal in contracts and business mail, so that advice starts switched off.
  disabledRules: ["sentence_length"], // rule names
  toneStyle: "auto", // "auto" | "old" | "new"
  explainVi: false, // explain Japanese findings in Vietnamese
  preset: "", // "" | "business" | "technical" | "official" | "strict" | "casual"
};

export function load() {
  return new Promise((resolve) => chrome.storage.sync.get(DEFAULTS, resolve));
}

export function save(patch) {
  return new Promise((resolve) => chrome.storage.sync.set(patch, resolve));
}

/** The message `key` in the browser's language (English when it has none of ours). */
export function t(key) {
  return chrome.i18n.getMessage(key) || key;
}

/** Fills every element marked `data-i18n` with its message. */
export function localize(root = document) {
  document.documentElement.lang = chrome.i18n.getUILanguage();
  for (const el of root.querySelectorAll("[data-i18n]")) el.textContent = t(el.dataset.i18n);
}
