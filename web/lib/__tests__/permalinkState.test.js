'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  PERMALINK_VERSION,
  PERMALINK_QUERY_PARAM,
  MAX_ENCODED_LENGTH,
  MAX_ARGS,
  MAX_ARG_VALUE_LENGTH,
  KNOWN_VIEW_TABS,
  defaultPermalinkState,
  encodePermalinkState,
  decodePermalinkState,
  buildPermalinkUrl,
  readPermalinkFromSearch,
} = require('../permalinkState');

const STATE = {
  network: 'testnet',
  contractId: 'CAEZJVJ4N7P7GRUVD5NG5LYYH23AQHJUKQEUHW54LR5PGQX3V7FXD7Q',
  fnName: 'transfer',
  args: {
    from: 'GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF',
    to: 'GBRPYHIL2C3M2ZJG2C7EYB6E2P3R5C6T7Y8Z9A0B1C2D3E4F5G6H7I8J9',
    amount: '10000000',
  },
  viewTab: 'explorer',
};

function toBase64Url(json) {
  return Buffer.from(json, 'utf8')
    .toString('base64')
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
}

test('round-trip: encode -> decode preserves every field', () => {
  const decoded = decodePermalinkState(encodePermalinkState(STATE));
  assert.ok(decoded, 'payload should decode');
  assert.equal(decoded.version, PERMALINK_VERSION);
  assert.equal(decoded.network, STATE.network);
  assert.equal(decoded.contractId, STATE.contractId);
  assert.equal(decoded.fnName, STATE.fnName);
  assert.equal(decoded.viewTab, STATE.viewTab);
  assert.deepEqual(decoded.args, STATE.args);
});

test('round-trip: buildPermalinkUrl -> readPermalinkFromSearch restores inputs', () => {
  const url = buildPermalinkUrl(STATE, 'https://soroscope.app/simulate');
  assert.ok(url.startsWith(`https://soroscope.app/simulate?${PERMALINK_QUERY_PARAM}=`));

  const decoded = readPermalinkFromSearch(url.slice(url.indexOf('?')));
  assert.ok(decoded, 'share link should restore simulation inputs');
  assert.equal(decoded.fnName, 'transfer');
  assert.equal(decoded.contractId, STATE.contractId);
  assert.deepEqual(decoded.args, STATE.args);
});

test('round-trip: numeric and boolean argument values survive as strings', () => {
  const decoded = decodePermalinkState(
    encodePermalinkState({ ...STATE, args: { limit: 42, flag: true } }),
  );
  assert.deepEqual(decoded.args, { limit: '42', flag: 'true' });
});

test('round-trip: unicode argument values are preserved', () => {
  const args = { memo: 'héllo 🚀 wörld' };
  const decoded = decodePermalinkState(encodePermalinkState({ ...STATE, args }));
  assert.deepEqual(decoded.args, args);
});

test('invalid params: non-strings and junk decode to null', () => {
  for (const bad of [
    undefined,
    null,
    42,
    {},
    [],
    '',
    '   ',
    'not base64!!',
    'a'.repeat(MAX_ENCODED_LENGTH + 1),
    '../admin',
    'x?y=1',
    'x#frag',
    '%3Cscript%3E',
    'AAA AAA',
  ]) {
    assert.equal(decodePermalinkState(bad), null, `expected null for ${String(bad)}`);
  }
});

test('invalid params: valid base64url that is not a known payload decodes to null', () => {
  const cases = [
    toBase64Url('not json at all'),
    toBase64Url('{"n":1}'),
    toBase64Url('[1,2,3]'),
    toBase64Url('null'),
    toBase64Url('"just a string"'),
    toBase64Url(JSON.stringify({ v: 999, n: 'testnet' })),
    toBase64Url(JSON.stringify({ n: 'testnet' })),
    toBase64Url(JSON.stringify({ v: PERMALINK_VERSION })),
    toBase64Url(JSON.stringify({ v: PERMALINK_VERSION, a: 'not-an-object' })),
  ];
  for (const bad of cases) {
    assert.equal(decodePermalinkState(bad), null, `expected null for ${bad}`);
  }
});

test('invalid params: object-shaped scalar fields are neutralised, not trusted', () => {
  const decoded = decodePermalinkState(
    toBase64Url(JSON.stringify({ v: PERMALINK_VERSION, n: { $gt: '' } })),
  );
  assert.ok(decoded, 'payload stays safe rather than crashing');
  assert.equal(decoded.network, 'testnet');
  assert.deepEqual(decoded.args, {});
});

test('invalid params: tampered payload that breaks JSON decodes to null', () => {
  const encoded = encodePermalinkState(STATE);
  const chopped = encoded.slice(0, Math.floor(encoded.length / 2));
  assert.equal(decodePermalinkState(chopped), null);
});

test('malicious params: prototype-pollution keys are dropped', () => {
  const encoded = encodePermalinkState({
    ...STATE,
    args: JSON.parse('{"__proto__":{"polluted":true},"constructor":"x","ok":"1"}'),
  });
  const decoded = decodePermalinkState(encoded);
  assert.ok(decoded);
  assert.deepEqual(Object.keys(decoded.args), ['ok']);
  assert.equal({}.polluted, undefined);
  assert.equal(Object.prototype.polluted, undefined);
});

test('malicious params: nested structures and oversized values are dropped', () => {
  const decoded = decodePermalinkState(
    encodePermalinkState({
      ...STATE,
      args: {
        nested: { deep: true },
        list: [1, 2, 3],
        nullValue: null,
        huge: 'x'.repeat(MAX_ARG_VALUE_LENGTH + 1),
        keep: 'yes',
      },
    }),
  );
  assert.deepEqual(decoded.args, { keep: 'yes' });
});

test('bounded: argument count and encoded size are capped', () => {
  const many = {};
  for (let i = 0; i < MAX_ARGS + 50; i += 1) many[`k${i}`] = `v${i}`;

  const encoded = encodePermalinkState({ ...STATE, args: many });
  assert.ok(encoded.length <= MAX_ENCODED_LENGTH, 'encoded payload must be capped');

  const decoded = decodePermalinkState(encoded);
  assert.ok(decoded);
  assert.ok(Object.keys(decoded.args).length <= MAX_ARGS);
});

test('bounded: over-long scalar fields fall back to defaults', () => {
  const decoded = decodePermalinkState(
    encodePermalinkState({
      ...STATE,
      contractId: 'c'.repeat(5000),
      fnName: 'f'.repeat(5000),
      network: 'n'.repeat(5000),
    }),
  );
  assert.ok(decoded);
  assert.equal(decoded.contractId, '');
  assert.equal(decoded.fnName, '');
  assert.equal(decoded.network, 'testnet');
});

test('sanitised: control characters and unknown enums are neutralised', () => {
  const decoded = decodePermalinkState(
    encodePermalinkState({
      ...STATE,
      fnName: 'trans\u0000fer\u001b[31m',
      viewTab: 'not-a-real-tab',
      network: 'skynet',
    }),
  );
  assert.ok(decoded);
  assert.equal(decoded.fnName, 'transfer[31m');
  assert.equal(decoded.viewTab, 'explorer');
  assert.equal(decoded.network, 'testnet');
  assert.ok(KNOWN_VIEW_TABS.has(decoded.viewTab));
});

test('encodePermalinkState: returns an empty string instead of throwing', () => {
  assert.equal(encodePermalinkState(undefined), '');
  assert.equal(encodePermalinkState(null), '');
  assert.equal(encodePermalinkState('nope'), '');
  assert.equal(encodePermalinkState({ args: { bad: {} } }).length > 0, true);
});

test('buildPermalinkUrl: keeps a usable base when encoding fails', () => {
  const url = buildPermalinkUrl(undefined, 'https://soroscope.app/simulate?x=1');
  assert.equal(url, 'https://soroscope.app/simulate');
});

test('readPermalinkFromSearch: tolerates a missing or malformed query string', () => {
  assert.equal(readPermalinkFromSearch(''), null);
  assert.equal(readPermalinkFromSearch('?tab=schema'), null);
  assert.equal(readPermalinkFromSearch('?state=!!!'), null);
  assert.equal(readPermalinkFromSearch(null), null);
});

test('defaultPermalinkState is a usable, versioned starting point', () => {
  const state = defaultPermalinkState();
  assert.equal(state.version, PERMALINK_VERSION);
  assert.deepEqual(state.args, {});
  assert.equal(decodePermalinkState(encodePermalinkState(state)).viewTab, state.viewTab);
});
