'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const { createApiCache, DEFAULT_TTL_MS } = require('../apiCache');

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test('apiCache: has a sane default TTL', () => {
  assert.equal(typeof DEFAULT_TTL_MS, 'number');
  assert.ok(DEFAULT_TTL_MS > 0);
});

test('apiCache: dedupes concurrent loads for the same key', async () => {
  const cache = createApiCache();
  const gate = deferred();
  let calls = 0;
  const fetcher = () => {
    calls += 1;
    return gate.promise;
  };

  const first = cache.load('fees', fetcher);
  const second = cache.load('fees', fetcher);

  assert.equal(calls, 1);
  gate.resolve({ baseFee: 100 });
  assert.deepEqual(await first, { baseFee: 100 });
  assert.deepEqual(await second, { baseFee: 100 });
  assert.equal(calls, 1);
});

test('apiCache: serves fresh entries without calling the fetcher again', async () => {
  let time = 1_000;
  const cache = createApiCache({ ttlMs: 60_000, now: () => time });
  let calls = 0;
  const fetcher = async () => {
    calls += 1;
    return { call: calls };
  };

  assert.deepEqual(await cache.load('registry', fetcher), { call: 1 });
  time += 30_000;
  assert.deepEqual(await cache.load('registry', fetcher), { call: 1 });
  assert.equal(calls, 1);
});

test('apiCache: stale-while-revalidate returns stale data and refreshes once in background', async () => {
  let time = 1_000;
  const cache = createApiCache({ ttlMs: 5_000, now: () => time });
  let calls = 0;
  let release;
  const fetcher = () => {
    calls += 1;
    if (calls === 1) return Promise.resolve('v1');
    return new Promise((resolve) => {
      release = resolve;
    });
  };

  assert.equal(await cache.load('schema', fetcher), 'v1');
  time += 10_000;

  const notifications = [];
  cache.subscribe('schema', (entry) => {
    if (entry) notifications.push({ data: entry.data, revalidating: entry.revalidating });
  });

  const stale = await cache.load('schema', fetcher);
  assert.equal(stale, 'v1');
  assert.equal(calls, 2);
  assert.equal(cache.peek('schema').revalidating, true);

  // A second consumer while the refresh is in flight reuses the same request.
  assert.equal(await cache.load('schema', fetcher), 'v1');
  assert.equal(calls, 2);

  release('v2');
  await new Promise((resolve) => setImmediate(resolve));

  assert.equal(cache.peek('schema').data, 'v2');
  assert.equal(cache.peek('schema').revalidating, false);
  assert.ok(notifications.some((n) => n.revalidating === true));
  assert.ok(notifications.some((n) => n.data === 'v2' && n.revalidating === false));
});

test('apiCache: force refresh awaits the fetcher even while fresh', async () => {
  const cache = createApiCache({ ttlMs: 60_000 });
  let calls = 0;
  const fetcher = async () => {
    calls += 1;
    return calls;
  };

  assert.equal(await cache.load('benchmarks', fetcher), 1);
  assert.equal(await cache.load('benchmarks', fetcher, { force: true }), 2);
  assert.equal(await cache.load('benchmarks', fetcher), 2);
});

test('apiCache: invalidate clears entries and notifies subscribers', async () => {
  const cache = createApiCache({ ttlMs: 60_000 });
  let calls = 0;
  const fetcher = async () => {
    calls += 1;
    return calls;
  };

  await cache.load('GET https://api/registry', fetcher);
  await cache.load('GET https://api/fees', fetcher);

  let notified = 0;
  cache.subscribe('GET https://api/registry', () => {
    notified += 1;
  });

  // Prefix invalidation removes only matching keys.
  cache.invalidate('GET https://api/registry');
  assert.equal(cache.peek('GET https://api/registry'), undefined);
  assert.notEqual(cache.peek('GET https://api/fees'), undefined);
  assert.equal(notified, 1);

  assert.equal(await cache.load('GET https://api/registry', fetcher), 3);
  assert.equal(await cache.load('GET https://api/fees', fetcher), 2);
});

test('apiCache: invalidate without a key clears everything', async () => {
  const cache = createApiCache();
  await cache.load('a', async () => 1);
  await cache.load('b', async () => 2);

  cache.invalidate();
  assert.equal(cache.peek('a'), undefined);
  assert.equal(cache.peek('b'), undefined);
  assert.equal(await cache.load('a', async () => 3), 3);
});

test('apiCache: stores errors when nothing is cached and rethrows', async () => {
  const cache = createApiCache();
  await assert.rejects(() => cache.load('registry', async () => Promise.reject(new Error('boom'))), /boom/);
  const entry = cache.peek('registry');
  assert.equal(entry.data, undefined);
  assert.match(entry.error.message, /boom/);
  assert.equal(entry.revalidating, false);
});

test('apiCache: keeps stale data when a background refresh fails', async () => {
  let time = 0;
  const cache = createApiCache({ ttlMs: 1_000, now: () => time });
  let calls = 0;
  const fetcher = async () => {
    calls += 1;
    if (calls === 1) return 'stale-ok';
    throw new Error('offline');
  };

  assert.equal(await cache.load('schema', fetcher), 'stale-ok');
  time += 5_000;

  assert.equal(await cache.load('schema', fetcher), 'stale-ok');
  await new Promise((resolve) => setImmediate(resolve));

  const entry = cache.peek('schema');
  assert.equal(entry.data, 'stale-ok');
  assert.match(entry.error.message, /offline/);
  assert.equal(entry.revalidating, false);
});

test('apiCache: unsubscribe stops notifications', async () => {
  const cache = createApiCache();
  let notified = 0;
  const unsubscribe = cache.subscribe('k', () => {
    notified += 1;
  });

  await cache.load('k', async () => 'v1');
  assert.equal(notified, 1);

  unsubscribe();
  cache.invalidate('k');
  assert.equal(notified, 1);
});
