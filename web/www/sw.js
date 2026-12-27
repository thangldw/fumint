// Offline copy. Network first with revalidation, so an update is never mixed with old files;
// the saved copy answers only when the network does not.
const CACHE = 'fumint-1';
const SHELL = [
  './', 'app.css', 'manifest.webmanifest', 'fonts/fonts.css', 'icons/128.png',
  ...['app', 'ai', 'files', 'i18n', 'rules', 'store', 'text', 'worker'].map((f) => `js/${f}.js`),
  ...['400', '500', '700'].flatMap((w) => [`fonts/be-vietnam-pro-${w}-latin.woff2`, `fonts/be-vietnam-pro-${w}-vietnamese.woff2`]),
  'fonts/shippori-mincho-700-fumint.woff2', 'pkg-vi/fumint_wasm.js', 'pkg-vi/fumint_wasm_bg.wasm',
];

addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(SHELL.map((u) => new Request(u, { cache: 'no-cache' })))).then(() => skipWaiting()));
});
addEventListener('activate', (e) => {
  e.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((k) => k.startsWith('fumint-') && k !== CACHE).map((k) => caches.delete(k)))).then(() => clients.claim()));
});
addEventListener('fetch', (e) => {
  const { request } = e, scope = new URL('./', location.href).href;
  // Requests to a local model go straight through and are never stored.
  if (request.method !== 'GET' || !request.url.startsWith(scope)) return;
  e.respondWith((async () => {
    const cache = await caches.open(CACHE);
    try {
      const res = await fetch(request.mode === 'navigate' ? request : new Request(request, { cache: 'no-cache' }));
      if (res.ok) e.waitUntil(cache.put(request, res.clone()).catch(() => {}));
      return res;
    } catch (err) {
      const hit = await cache.match(request, { ignoreSearch: true }) ?? (request.mode === 'navigate' ? await cache.match('./') : null);
      if (hit) return hit;
      throw err;
    }
  })());
});
