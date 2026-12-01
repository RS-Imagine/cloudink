const CACHE_PREFIX = 'cloudink-reader-';
// The on-disk keys are compatible with the previous worker's offline copies.
const CACHE_NAME = CACHE_PREFIX + 'v7';
const READER_BUNDLES = ['/client.js', '/theme.js', '/styles.css'];
const INSTALL_ASSETS = ['/', ...READER_BUNDLES, '/favicon.svg', '/manifest.webmanifest'];
const MUTABLE_ASSETS = new Set([
  ...INSTALL_ASSETS,
  '/favicon.ico',
  '/analytics.js',
  '/search_index.json',
  '/post/catalog.json',
  '/shorts/catalog.json',
]);

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(CACHE_NAME)
      .then((cache) =>
        cache.addAll(
          INSTALL_ASSETS.map(
            (url) =>
              new Request(new URL(url, self.location.origin), {
                cache: 'no-cache',
              }),
          ),
        ),
      )
      .then(() => self.skipWaiting()),
  );
});
self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter(
              (key) =>
                (key.startsWith(CACHE_PREFIX) || key === 'cloudink-v1') && key !== CACHE_NAME,
            )
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

function cacheKeyFor(url) {
  url.hash = '';
  // Older published HTML uses version queries for bundles served at a stable URL.
  if (READER_BUNDLES.includes(url.pathname)) url.search = '';
  return url.href;
}

async function storeResponse(key, response) {
  if (response.type !== 'basic' && response.type !== 'default') return;
  const removed = response.status === 404 || response.status === 410;
  if (!response.ok && !removed) return;
  try {
    const copy = removed ? null : response.clone();
    const cache = await caches.open(CACHE_NAME);
    if (copy) await cache.put(key, copy);
    else await cache.delete(key);
  } catch {
    // Cache quota or unavailable storage must not break an online response.
  }
}

async function cachedResponse(key) {
  try {
    const cache = await caches.open(CACHE_NAME);
    return await cache.match(key);
  } catch {
    return undefined;
  }
}

async function networkFirst(event, key, { html = false, revalidate = true } = {}) {
  const { request } = event;
  const options = {};
  let cached;
  let validator;
  if (revalidate) {
    options.cache = 'no-cache';
    options.headers = new Headers(request.headers);
    options.headers.set('Cache-Control', 'no-cache');
    if (html && !options.headers.has('If-None-Match')) {
      cached = await cachedResponse(key);
      // Some edge HTML transformations strip the standard ETag header.
      validator = cached?.headers.get('X-CloudInk-ETag');
      if (validator) options.headers.set('If-None-Match', validator);
    }
  }
  let response;
  try {
    response = await fetch(request, options);
  } catch {
    return cached || (await cachedResponse(key)) || Response.error();
  }
  if (response.status === 304 && validator) return cached;
  if (cached) void cached.body?.cancel().catch(() => {});
  event.waitUntil(storeResponse(key, response));
  return response;
}

async function cacheFirst(event, key) {
  return (await cachedResponse(key)) || networkFirst(event, key, { revalidate: false });
}

self.addEventListener('fetch', (event) => {
  const { request } = event;
  const url = new URL(request.url);
  const { pathname } = url;
  if (
    request.method !== 'GET' ||
    url.origin !== self.location.origin ||
    pathname.startsWith('/api/') ||
    pathname.startsWith('/admin') ||
    pathname === '/sw.js' ||
    pathname === '/_release.json'
  )
    return;

  const key = cacheKeyFor(url);
  const versionedFont =
    pathname.startsWith('/reader-assets/fonts/') &&
    /^[0-9a-f]{16}$/.test(url.searchParams.get('v') || '');
  if (pathname.startsWith('/images/') || pathname.startsWith('/site-icon/') || versionedFont) {
    event.respondWith(cacheFirst(event, key));
    return;
  }
  const html =
    request.mode === 'navigate' ||
    request.headers.get('Accept')?.includes('text/html') ||
    pathname.endsWith('/') ||
    pathname.endsWith('.html');
  if (html || MUTABLE_ASSETS.has(pathname) || pathname.startsWith('/reader-assets/')) {
    event.respondWith(networkFirst(event, key, { html }));
  }
});
