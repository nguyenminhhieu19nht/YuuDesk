const prefix = `yuudesk-pocket:${self.registration.scope}:`;
const version = prefix + '1';
const shell = [
  'index.html', 'style.css', 'app.js', 'i18n.js', 'layout.js', 'manifest.webmanifest',
  'assets/icons.svg', 'assets/horizon.webp', 'assets/icon-180.png', 'assets/icon-192.png', 'assets/icon-512.png',
].map(path => new URL(path, self.registration.scope).href);

self.addEventListener('install', event => {
  event.waitUntil(caches.open(version).then(cache => cache.addAll(shell.map(url => new Request(url, { cache: 'reload' })))));
});
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    const names = await caches.keys();
    await Promise.all(names.filter(n => n.startsWith(prefix) && n !== version).map(n => caches.delete(n)));
    await self.clients.claim();
  })());
});
self.addEventListener('fetch', event => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  url.hash = url.search = '';
  const path = url.href === self.registration.scope ? shell[0] : url.href;
  if (!shell.includes(path)) return;
  event.respondWith(caches.open(version).then(async cache => await cache.match(path) || fetch(event.request)));
});
