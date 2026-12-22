'use strict';

// Offline request queue: persistence, bounds, dedupe, retry/backoff (#1576).
// Runs with: node --test lib/__tests__/offlineQueue.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const { OfflineRequestQueue, DEFAULT_STORAGE_KEY, backoffDelay, stableStringify } = require('../offlineQueue');

function createStorage(initial) {
  const map = new Map();
  if (initial !== undefined) map.set(DEFAULT_STORAGE_KEY, initial);
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => map.set(k, String(v)),
    removeItem: (k) => map.delete(k),
    raw: () => map.get(DEFAULT_STORAGE_KEY),
  };
}

/** Manual clock + timers so backoff can be stepped deterministically. */
function createEnv({ online = true } = {}) {
  let now = 1_000;
  let timers = [];
  const env = {
    online,
    now: () => now,
    isOnline: () => env.online,
    setTimeout: (fn, ms) => {
      const t = { fn, at: now + ms };
      timers.push(t);
      return t;
    },
    clearTimeout: (t) => {
      timers = timers.filter((x) => x !== t);
    },
    pending: () => timers.map((t) => t.at - now),
    async advance(ms) {
      now += ms;
      const due = timers.filter((t) => t.at <= now);
      timers = timers.filter((t) => t.at > now);
      for (const t of due) t.fn();
      await new Promise((r) => setImmediate(r));
    },
  };
  return env;
}

function makeQueue(env, storage = createStorage(), extra = {}) {
  return new OfflineRequestQueue({
    storage,
    now: env.now,
    isOnline: env.isOnline,
    setTimeout: env.setTimeout,
    clearTimeout: env.clearTimeout,
    baseDelayMs: 1000,
    maxDelayMs: 8000,
    ...extra,
  });
}

test('queued requests persist and survive a refresh', () => {
  const env = createEnv({ online: false });
  const storage = createStorage();
  const q1 = makeQueue(env, storage);
  q1.enqueue('simulate', { contractId: 'C1', functionName: 'hello' });
  assert.equal(JSON.parse(storage.raw()).length, 1);

  const q2 = makeQueue(env, storage); // "refresh"
  assert.equal(q2.getStatus().count, 1);
  assert.equal(q2.entries[0].payload.functionName, 'hello');
});

test('identical requests are deduplicated, key order does not matter', () => {
  const env = createEnv({ online: false });
  const q = makeQueue(env);
  const a = q.enqueue('simulate', { contractId: 'C1', functionName: 'f', inputs: { x: 1, y: 2 } });
  const b = q.enqueue('simulate', { inputs: { y: 2, x: 1 }, functionName: 'f', contractId: 'C1' });
  assert.equal(b.duplicate, true);
  assert.equal(b.id, a.id);
  assert.equal(q.getStatus().count, 1);
  q.enqueue('simulate', { contractId: 'C1', functionName: 'g' });
  assert.equal(q.getStatus().count, 2);
});

test('the queue is bounded and drops the oldest entries', () => {
  const env = createEnv({ online: false });
  const q = makeQueue(env, createStorage(), { maxSize: 3 });
  for (let i = 0; i < 5; i++) q.enqueue('simulate', { n: i });
  assert.equal(q.getStatus().count, 3);
  assert.deepEqual(q.entries.map((e) => e.payload.n), [2, 3, 4]);
  assert.equal(q.enqueue('simulate', { n: 5 }).dropped, 1);
});

test('corrupt or invalid storage does not throw and is cleaned up', () => {
  const env = createEnv({ online: false });
  for (const raw of ['{bad json', '"str"', '{"a":1}', JSON.stringify([{ nope: true }, null, 3])]) {
    const storage = createStorage(raw);
    const q = makeQueue(env, storage);
    assert.equal(q.getStatus().count, 0);
  }
  const storage = createStorage('{bad json');
  makeQueue(env, storage);
  assert.equal(storage.raw(), undefined);
});

test('replays queued requests on reconnect and empties the queue', async () => {
  const env = createEnv({ online: false });
  const storage = createStorage();
  const q = makeQueue(env, storage);
  const replayed = [];
  q.registerHandler('simulate', async (p) => replayed.push(p.n));
  q.enqueue('simulate', { n: 1 });
  q.enqueue('simulate', { n: 2 });
  assert.deepEqual(replayed, []); // offline: nothing sent

  const listeners = {};
  const target = { addEventListener: (t, fn) => (listeners[t] = fn), removeEventListener: () => {} };
  q.attach(target);
  env.online = true;
  listeners.online();
  await env.advance(0);

  assert.deepEqual(replayed, [1, 2]);
  assert.equal(q.getStatus().count, 0);
  assert.equal(storage.raw(), undefined);
  assert.equal(q.getStatus().lastRetryAt, 1_000);
});

test('failed replays retry with exponential backoff', async () => {
  const env = createEnv({ online: true });
  const q = makeQueue(env);
  let calls = 0;
  q.registerHandler('simulate', async () => {
    calls++;
    if (calls < 3) throw new Error('rpc down');
  });
  q.enqueue('simulate', { n: 1 });
  await env.advance(0); // first attempt fails
  assert.equal(calls, 1);
  assert.equal(q.getStatus().lastError, 'rpc down');
  assert.deepEqual(env.pending(), [1000]);
  assert.equal(q.getStatus().nextRetryAt, env.now() + 1000);

  await env.advance(1000); // second attempt fails
  assert.equal(calls, 2);
  assert.deepEqual(env.pending(), [2000]);

  await env.advance(2000); // third succeeds
  assert.equal(calls, 3);
  assert.equal(q.getStatus().count, 0);
  assert.equal(q.getStatus().lastError, null);
  assert.deepEqual(env.pending(), []);
});

test('stops auto-retrying after maxAttempts, but manual retry still works', async () => {
  const env = createEnv({ online: true });
  const q = makeQueue(env, createStorage(), { maxAttempts: 2 });
  let fail = true;
  q.registerHandler('simulate', async () => {
    if (fail) throw new Error('nope');
  });
  q.enqueue('simulate', { n: 1 });
  await env.advance(0);
  await env.advance(1000);
  assert.deepEqual(env.pending(), []);
  assert.equal(q.getStatus().count, 1);

  fail = false;
  await q.retryNow();
  assert.equal(q.getStatus().count, 0);
});

test('requests without a registered handler stay queued until one registers', async () => {
  const env = createEnv({ online: true });
  const q = makeQueue(env);
  q.enqueue('simulate', { n: 1 });
  await env.advance(0);
  assert.equal(q.getStatus().count, 1);
  const seen = [];
  q.registerHandler('simulate', async (p) => seen.push(p.n));
  await env.advance(0);
  assert.deepEqual(seen, [1]);
});

test('subscribers see queued count and status changes', () => {
  const env = createEnv({ online: false });
  const q = makeQueue(env);
  const counts = [];
  q.subscribe((s) => counts.push(s.count));
  q.enqueue('simulate', { n: 1 });
  q.clear();
  assert.deepEqual(counts, [0, 1, 0]);
});

test('helpers', () => {
  assert.equal(backoffDelay(1, 1000, 8000), 1000);
  assert.equal(backoffDelay(3, 1000, 8000), 4000);
  assert.equal(backoffDelay(10, 1000, 8000), 8000);
  assert.equal(stableStringify({ b: 1, a: [1, { d: 2, c: 3 }] }), '{"a":[1,{"c":3,"d":2}],"b":1}');
});
