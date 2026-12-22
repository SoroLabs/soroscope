// debugEvents.test.js — debug panel event log and redaction (#1585)
// Runs with: node --test lib/__tests__/debugEvents.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  DEBUG_PANEL_STORAGE_KEY,
  REDACTED,
  createDebugEventLog,
  exportDebugEvents,
  isDebugPanelAllowed,
  isDebugPanelOptedIn,
  redact,
  redactString,
  setDebugPanelOptIn,
} = require('../debugEvents.js');

const SECRET_SEED = 'SBGWKM3CD4IL47QN6X54N6Y33T3JDNVI6AIJ6CD5IM47HG3IG4O36XCU';
const JWT = 'eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U';

function memoryStorage() {
  const data = new Map();
  return {
    getItem: (k) => (data.has(k) ? data.get(k) : null),
    setItem: (k, v) => data.set(k, String(v)),
    removeItem: (k) => data.delete(k),
  };
}

test('sensitive keys are redacted at any depth', () => {
  const out = redact({
    url: '/analyze',
    headers: { Authorization: 'Bearer abc', 'X-Api-Key': 'k-123', accept: 'json' },
    body: { password: 'hunter2', nested: { secretKey: 'x', mnemonic: 'a b c', privateKey: 'p' } },
    token: 't',
  });
  assert.equal(out.headers.Authorization, REDACTED);
  assert.equal(out.headers['X-Api-Key'], REDACTED);
  assert.equal(out.headers.accept, 'json');
  assert.equal(out.body.password, REDACTED);
  assert.equal(out.body.nested.secretKey, REDACTED);
  assert.equal(out.body.nested.mnemonic, REDACTED);
  assert.equal(out.body.nested.privateKey, REDACTED);
  assert.equal(out.token, REDACTED);
  assert.equal(out.url, '/analyze');
});

test('secrets inside free text are scrubbed', () => {
  assert.equal(redactString(`seed ${SECRET_SEED} leaked`), 'seed [REDACTED_SECRET_KEY] leaked');
  assert.equal(redactString('Authorization: Bearer abc.def-123'), `Authorization: Bearer ${REDACTED}`);
  assert.equal(redactString(`jwt=${JWT}`), `jwt=${REDACTED}`);
});

test('sensitive URL query parameters are redacted, others kept', () => {
  assert.equal(
    redactString('https://rpc.example.com/v1?network=testnet&api_key=abc123&token=xyz#frag'),
    `https://rpc.example.com/v1?network=testnet&api_key=${REDACTED}&token=${REDACTED}#frag`,
  );
  assert.equal(redactString('wss://ws.example.com/?sig=deadbeef'), `wss://ws.example.com/?sig=${REDACTED}`);
});

test('a public account address is not mistaken for a secret', () => {
  const pub = 'GBGWKM3CD4IL47QN6X54N6Y33T3JDNVI6AIJ6CD5IM47HG3IG4O36XCU';
  assert.equal(redactString(pub), pub);
});

test('errors, long strings, big arrays and deep objects are bounded', () => {
  assert.deepEqual(redact(new Error(`bad ${SECRET_SEED}`)), { name: 'Error', message: 'bad [REDACTED_SECRET_KEY]' });
  assert.ok(redactString('x'.repeat(2000)).length < 600);
  const arr = redact(Array.from({ length: 50 }, (_, i) => i));
  assert.equal(arr.length, 21);
  let deep = { v: 1 };
  for (let i = 0; i < 10; i += 1) deep = { deep };
  assert.ok(JSON.stringify(redact(deep)).includes('[…]'));
  assert.equal(redact(10n), '10');
  assert.equal(redact(() => 1), undefined);
});

test('the log keeps only the most recent events', () => {
  let clock = 0;
  const log = createDebugEventLog({ capacity: 3, now: () => (clock += 1000) });
  for (let i = 0; i < 5; i += 1) log.record({ type: 'request', url: `/r/${i}` });
  const events = log.list();
  assert.equal(events.length, 3);
  assert.deepEqual(events.map((e) => e.url), ['/r/2', '/r/3', '/r/4']);
  assert.deepEqual(events.map((e) => e.id), [3, 4, 5]);
  assert.ok(events.every((e) => typeof e.time === 'string'));
});

test('events are redacted when recorded', () => {
  const log = createDebugEventLog();
  const stored = log.record({ type: 'error', url: '/x?token=abc', message: `failed for ${SECRET_SEED}`, authorization: 'Bearer z' });
  assert.equal(stored.url, `/x?token=${REDACTED}`);
  assert.equal(stored.message, 'failed for [REDACTED_SECRET_KEY]');
  assert.equal(stored.authorization, REDACTED);
});

test('subscribers are notified; clear empties the log', () => {
  const log = createDebugEventLog();
  const seen = [];
  const stop = log.subscribe((events) => seen.push(events.length));
  log.record({ type: 'ws', status: 'open' });
  log.clear();
  stop();
  log.record({ type: 'ws', status: 'closed' });
  assert.deepEqual(seen, [1, 0]);
});

test('the export contains no secrets, even from unredacted input', () => {
  const exported = exportDebugEvents(
    [{ id: 1, time: 't', type: 'request', url: '/a?api_key=k', headers: { authorization: 'Bearer s' }, note: SECRET_SEED }],
    { password: 'p' },
  );
  assert.ok(!exported.includes('Bearer s'));
  assert.ok(!exported.includes(SECRET_SEED));
  assert.ok(!exported.includes('api_key=k'));
  assert.ok(!exported.includes('"p"'));
  assert.doesNotThrow(() => JSON.parse(exported));
});

test('availability: config can disable the panel, production needs an explicit "on"', () => {
  assert.equal(isDebugPanelAllowed({ NODE_ENV: 'development' }), true);
  assert.equal(isDebugPanelAllowed({ NODE_ENV: 'production' }), false);
  assert.equal(isDebugPanelAllowed({ NODE_ENV: 'production', NEXT_PUBLIC_DEBUG_PANEL: 'on' }), true);
  assert.equal(isDebugPanelAllowed({ NODE_ENV: 'development', NEXT_PUBLIC_DEBUG_PANEL: 'off' }), false);
  assert.equal(isDebugPanelAllowed({ NODE_ENV: 'production', NEXT_PUBLIC_DEBUG_PANEL: 'false' }), false);
});

test('opt-in: ?debug=1 opts in and is remembered, ?debug=0 opts out', () => {
  const storage = memoryStorage();
  assert.equal(isDebugPanelOptedIn(storage, ''), false);
  assert.equal(isDebugPanelOptedIn(storage, '?debug=1'), true);
  assert.equal(storage.getItem(DEBUG_PANEL_STORAGE_KEY), '1');
  assert.equal(isDebugPanelOptedIn(storage, ''), true);
  assert.equal(isDebugPanelOptedIn(storage, '?debug=0'), false);
  assert.equal(isDebugPanelOptedIn(storage, ''), false);
  setDebugPanelOptIn(storage, true);
  assert.equal(isDebugPanelOptedIn(storage, ''), true);
  setDebugPanelOptIn(storage, false);
  assert.equal(isDebugPanelOptedIn(storage, ''), false);
});
