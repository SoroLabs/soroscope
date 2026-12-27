const test = require('node:test');
const assert = require('node:assert/strict');

const {
  detectPayloadFormat,
  diffJsonValues,
  diffTextLines,
  compareSimulationResults,
} = require('../lib/resultDiff');

test('detectPayloadFormat: distinguishes JSON objects/strings from XDR/hex strings', () => {
  assert.equal(detectPayloadFormat({ amount: 100 }), 'json');
  assert.equal(detectPayloadFormat('{"amount": 100}'), 'json');
  assert.equal(detectPayloadFormat('[1, 2, 3]'), 'json');
  assert.equal(detectPayloadFormat('AAAAAgAAAABa...=='), 'xdr');
  assert.equal(detectPayloadFormat('0xdeadbeef1234'), 'xdr');
});

test('diffJsonValues: identifies added, removed, changed, and unchanged nested fields', () => {
  const baseline = {
    status: 'ok',
    balance: 1000,
    meta: { fee: 10, deprecated: true },
    events: ['mint', 'transfer'],
  };
  const current = {
    status: 'ok',
    balance: 1500,
    meta: { fee: 10, version: 2 },
    events: ['mint', 'transfer', 'burn'],
  };

  const diff = diffJsonValues(baseline, current);
  assert.equal(diff.truncated, false);
  assert.deepEqual(diff.summary, {
    added: 2, // meta.version, events[2]
    removed: 1, // meta.deprecated
    changed: 1, // balance
    unchanged: 4, // status, meta.fee, events[0], events[1]
  });

  const balanceEntry = diff.entries.find((e) => e.path === 'balance');
  assert.equal(balanceEntry.kind, 'changed');
  assert.equal(balanceEntry.before, 1000);
  assert.equal(balanceEntry.after, 1500);

  const addedVersion = diff.entries.find((e) => e.path === 'meta.version');
  assert.equal(addedVersion.kind, 'added');
  assert.equal(addedVersion.after, 2);

  const removedField = diff.entries.find((e) => e.path === 'meta.deprecated');
  assert.equal(removedField.kind, 'removed');
  assert.equal(removedField.before, true);
});

test('diffJsonValues: truncates large payloads safely without freezing', () => {
  const baseline = {};
  const current = {};
  for (let i = 0; i < 1000; i++) {
    baseline[`key_${i}`] = i;
    current[`key_${i}`] = i + 1;
  }

  const diff = diffJsonValues(baseline, current, { maxEntries: 50 });
  assert.equal(diff.truncated, true);
  assert.equal(diff.entries.length, 50);
  assert.equal(diff.summary.changed, 50);
});

test('diffTextLines: chunks long single-line XDR/hex payloads and highlights changed chunks', () => {
  const baseXdr = 'A'.repeat(64) + 'B'.repeat(64);
  const currXdr = 'A'.repeat(64) + 'C'.repeat(64) + 'D'.repeat(32);

  const diff = diffTextLines(baseXdr, currXdr, { chunkSize: 64 });
  assert.equal(diff.truncated, false);
  assert.equal(diff.lines.length, 3);
  assert.equal(diff.lines[0].kind, 'unchanged');
  assert.equal(diff.lines[1].kind, 'changed');
  assert.equal(diff.lines[2].kind, 'added');
  assert.deepEqual(diff.summary, {
    added: 1,
    removed: 0,
    changed: 1,
    unchanged: 1,
  });
});

test('compareSimulationResults: auto-selects JSON or XDR diff mode', () => {
  const jsonCmp = compareSimulationResults(
    '{"balance": 100}',
    { balance: 200 },
    { mode: 'auto' }
  );
  assert.equal(jsonCmp.format, 'json');
  assert.equal(jsonCmp.summary.changed, 1);

  const xdrCmp = compareSimulationResults(
    'AAAAAQAAAA==',
    'AAAAAgAAAA==',
    { mode: 'auto' }
  );
  assert.equal(xdrCmp.format, 'xdr');
  assert.equal(xdrCmp.summary.changed, 1);
});
