import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const origin = 'https://reader.example';
const worker = readFileSync(new URL('../assets/sw.js', import.meta.url), 'utf8');

function fixture() {
  const copies = new Map();
  const resources = new Map();
  const requested = [];
  let online = true;
  let handleFetch;
  runInNewContext(worker, {
    Headers,
    Response,
    URL,
    self: {
      location: new URL(origin),
      addEventListener(name, handler) {
        if (name === 'fetch') handleFetch = handler;
      },
    },
    caches: {
      async open(name) {
        assert.equal(name, 'cloudink-reader-v7');
        return {
          match: (key) => copies.get(key)?.clone(),
          put: (key, response) => copies.set(key, response),
          delete: (key) => copies.delete(key),
        };
      },
    },
    async fetch(request, options) {
      if (!online) throw new TypeError('Offline');
      const path = new URL(request.url).pathname;
      const resource = resources.get(path);
      const tag = options.headers?.get('If-None-Match');
      requested.push({ path, tag, cache: options.cache });
      if (!resource) return new Response('Removed', { status: 404 });
      if (tag && tag === resource.headers.get('X-CloudInk-ETag'))
        return new Response(null, { status: 304 });
      return resource.clone();
    },
  });
  return {
    copies,
    resources,
    requested,
    goOffline() {
      online = false;
    },
    async read(path, html = false) {
      const background = [];
      let response;
      handleFetch({
        request: {
          method: 'GET',
          url: origin + path,
          headers: new Headers(html ? { Accept: 'text/html' } : {}),
        },
        respondWith(value) {
          response = value;
        },
        waitUntil(promise) {
          background.push(promise);
        },
      });
      const resolved = await response;
      await Promise.all(background);
      return resolved;
    },
  };
}

test('returning readers validate changed content and assets before using their saved copies', async () => {
  const { copies, resources, requested, read } = fixture();
  for (const path of [
    '/',
    '/post/',
    '/shorts/',
    '/search_index.json',
    '/client.js',
    '/styles.css',
  ]) {
    copies.set(origin + path, new Response('Previous release'));
    resources.set(path, new Response('Current release'));
  }

  assert.equal(await (await read('/', true)).text(), 'Current release');
  assert.deepEqual(
    requested.map(({ path }) => path),
    ['/'],
  );
  for (const path of [
    '/post/',
    '/shorts/',
    '/search_index.json',
    '/client.js',
    '/styles.css?v=2',
  ]) {
    assert.equal(await (await read(path)).text(), 'Current release');
  }
  assert.ok(requested.every(({ cache }) => cache === 'no-cache'));
});

test('conditional HTML uses the verified copy and removed HTML stops being available offline', async () => {
  const { copies, resources, requested, read, goOffline } = fixture();
  const page = '/posts/cached/';
  const removed = '/posts/removed/';
  const etag = '"latest"';
  const current = new Response('Last successful page', { headers: { 'X-CloudInk-ETag': etag } });
  copies.set(origin + page, current.clone());
  copies.set(origin + removed, new Response('Previously published'));
  resources.set(page, current);

  assert.equal(await (await read(page)).text(), 'Last successful page');
  assert.equal(requested[0].tag, etag);
  assert.equal((await read(removed)).status, 404);
  goOffline();
  assert.equal(await (await read(page)).text(), 'Last successful page');
  assert.equal((await read(removed)).type, 'error');
});
