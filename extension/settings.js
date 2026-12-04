// Settings shared by the service worker, the content script's reader, the popup and options.
export const DEFAULTS = {
  enabled: true, // master switch
  disabledHosts: [], // host names where Fumint stays off
  disabledRules: [], // rule names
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
