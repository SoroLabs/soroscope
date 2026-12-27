'use strict';

// Settings schema versioning, migration and corrupt-data handling (#1584).
// Runs with: node --test lib/__tests__/userSettingsMigration.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  SETTINGS_STORAGE_KEY,
  SETTINGS_SCHEMA_VERSION,
  DEFAULT_SETTINGS,
  migrateSettings,
  loadSettings,
  saveSettings,
  clearSettings,
  validateSettings,
} = require('../userSettings');

function createStorage(initial) {
  const map = new Map();
  if (initial !== undefined) map.set(SETTINGS_STORAGE_KEY, initial);
  return {
    getItem: (key) => (map.has(key) ? map.get(key) : null),
    setItem: (key, value) => map.set(key, String(value)),
    removeItem: (key) => map.delete(key),
    raw: () => map.get(SETTINGS_STORAGE_KEY),
  };
}

test('saveSettings writes a versioned envelope', () => {
  const storage = createStorage();
  saveSettings({ rpcUrl: 'https://rpc.example.com', requestTimeoutMs: 5000 }, storage);
  const stored = JSON.parse(storage.raw());
  assert.equal(stored.version, SETTINGS_SCHEMA_VERSION);
  assert.deepEqual(stored.data, { rpcUrl: 'https://rpc.example.com', indexerUrl: '', requestTimeoutMs: 5000 });
});

test('loadSettings migrates the legacy unversioned shape and rewrites it', () => {
  const legacy = JSON.stringify({ rpcUrl: 'https://legacy.example.com/', indexerUrl: '', requestTimeoutMs: 3000 });
  const storage = createStorage(legacy);
  const settings = loadSettings(storage);
  assert.equal(settings.rpcUrl, 'https://legacy.example.com');
  const stored = JSON.parse(storage.raw());
  assert.equal(stored.version, SETTINGS_SCHEMA_VERSION);
  assert.equal(stored.data.rpcUrl, 'https://legacy.example.com');
});

test('loadSettings leaves a current-version payload untouched', () => {
  const current = JSON.stringify({ version: SETTINGS_SCHEMA_VERSION, data: { ...DEFAULT_SETTINGS, indexerUrl: 'https://idx.example.com' } });
  const storage = createStorage(current);
  assert.equal(loadSettings(storage).indexerUrl, 'https://idx.example.com');
  assert.equal(storage.raw(), current);
});

for (const [label, value] of [
  ['unparseable JSON', '{not json'],
  ['null', 'null'],
  ['an array', '[1,2,3]'],
  ['a number', '42'],
  ['a string', '"hello"'],
  ['an envelope with junk data', JSON.stringify({ version: 2, data: 'oops' })],
]) {
  test(`corrupt storage (${label}) falls back to defaults without throwing`, () => {
    const storage = createStorage(value);
    assert.doesNotThrow(() => loadSettings(storage));
    assert.deepEqual(loadSettings(storage), DEFAULT_SETTINGS);
  });
}

test('invalid fields inside a payload are dropped individually', () => {
  const storage = createStorage(
    JSON.stringify({ version: 2, data: { rpcUrl: 'ftp://bad', indexerUrl: 'https://ok.example.com', requestTimeoutMs: 'x' } }),
  );
  assert.deepEqual(loadSettings(storage), {
    rpcUrl: '',
    indexerUrl: 'https://ok.example.com',
    requestTimeoutMs: DEFAULT_SETTINGS.requestTimeoutMs,
  });
});

test('unparseable storage is removed so it cannot fail again', () => {
  const storage = createStorage('{broken');
  loadSettings(storage);
  assert.equal(storage.raw(), undefined);
});

test('storage that throws on read still yields defaults', () => {
  const storage = {
    getItem: () => {
      throw new Error('SecurityError');
    },
    setItem: () => {},
    removeItem: () => {},
  };
  assert.deepEqual(loadSettings(storage), DEFAULT_SETTINGS);
});

test('migrateSettings handles both shapes and junk', () => {
  assert.deepEqual(migrateSettings(undefined), DEFAULT_SETTINGS);
  assert.equal(migrateSettings({ rpcUrl: 'https://a.example.com' }).rpcUrl, 'https://a.example.com');
  assert.equal(migrateSettings({ version: 2, data: { rpcUrl: 'https://b.example.com' } }).rpcUrl, 'https://b.example.com');
});

test('validateSettings requires a timeout within range', () => {
  assert.equal(validateSettings({ ...DEFAULT_SETTINGS }).valid, true);
  assert.match(validateSettings({ ...DEFAULT_SETTINGS, requestTimeoutMs: '' }).errors.requestTimeoutMs, /required/);
  assert.match(validateSettings({ ...DEFAULT_SETTINGS, requestTimeoutMs: NaN }).errors.requestTimeoutMs, /required/);
  assert.match(validateSettings({ ...DEFAULT_SETTINGS, requestTimeoutMs: 10 }).errors.requestTimeoutMs, /between/);
  assert.match(validateSettings({ ...DEFAULT_SETTINGS, requestTimeoutMs: 999999 }).errors.requestTimeoutMs, /between/);
});

test('reset to defaults clears persisted settings', () => {
  const storage = createStorage();
  saveSettings({ rpcUrl: 'https://rpc.example.com' }, storage);
  assert.deepEqual(clearSettings(storage), DEFAULT_SETTINGS);
  assert.equal(storage.raw(), undefined);
  assert.deepEqual(loadSettings(storage), DEFAULT_SETTINGS);
});
