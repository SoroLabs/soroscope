// commandActions.test.js — command palette actions and recent history (#1587)
// Runs with: node --test lib/__tests__/commandActions.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  ACTION_COMMANDS,
  MAX_RECENT_COMMANDS,
  RECENT_COMMANDS_STORAGE_KEY,
  availableActions,
  buildPaletteResults,
  clearRecentCommands,
  dispatchCommand,
  loadRecentCommandIds,
  recordRecentCommand,
} = require('../commandActions.js');
const { BASE_COMMANDS, buildCommandRegistry } = require('../searchCommands.js');

function memoryStorage(initial = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (k) => (data.has(k) ? data.get(k) : null),
    setItem: (k, v) => data.set(k, String(v)),
    removeItem: (k) => data.delete(k),
    data,
  };
}

const ids = (list) => list.map((c) => c.id);

test('the registry covers the common workflows', () => {
  const titles = ACTION_COMMANDS.map((c) => c.title);
  assert.ok(titles.includes('Open settings'));
  assert.ok(titles.includes('Upload WASM'));
  assert.ok(titles.includes('Run last simulation'));
  assert.ok(titles.some((t) => t.startsWith('Switch network to')));
});

test('every action has a unique id, a label, keywords and a handler target', () => {
  const seen = new Set();
  for (const command of ACTION_COMMANDS) {
    assert.ok(!seen.has(command.id), `duplicate ${command.id}`);
    seen.add(command.id);
    assert.ok(command.title);
    assert.ok(Array.isArray(command.keywords) && command.keywords.length > 0);
    assert.ok(command.href || command.action, `${command.id} needs href or action`);
  }
});

test('explorer-only actions are offered only on the explorer page', () => {
  assert.ok(ids(availableActions('/')).includes('action-upload-wasm'));
  assert.ok(ids(availableActions('/')).includes('action-run-last-simulation'));
  const onSettings = ids(availableActions('/settings'));
  assert.ok(!onSettings.includes('action-upload-wasm'));
  assert.ok(!onSettings.includes('action-run-last-simulation'));
  assert.ok(onSettings.includes('action-open-settings'));
});

test('navigation and action results are merged and ranked together', () => {
  const registry = buildCommandRegistry({ extra: availableActions('/') });
  const results = buildPaletteResults(registry, 'wasm');
  assert.equal(results[0].id, 'action-upload-wasm');

  const settings = buildPaletteResults(registry, 'settings');
  assert.deepEqual(ids(settings).slice(0, 2).sort(), ['action-open-settings', 'nav-settings']);

  const network = buildPaletteResults(registry, 'mainnet');
  assert.equal(network[0].id, 'action-switch-network-mainnet');
});

test('with an empty query, recent commands come first in a Recent group', () => {
  const registry = buildCommandRegistry({ extra: availableActions('/') });
  const results = buildPaletteResults(registry, '', ['action-upload-wasm', 'nav-history']);
  assert.deepEqual(ids(results).slice(0, 2), ['action-upload-wasm', 'nav-history']);
  assert.equal(results[0].group, 'Recent');
  // Not repeated further down the list.
  assert.equal(ids(results).filter((id) => id === 'nav-history').length, 1);
});

test('recent ids that no longer exist are skipped', () => {
  const results = buildPaletteResults(BASE_COMMANDS, '', ['gone', 'nav-explorer']);
  assert.equal(results[0].id, 'nav-explorer');
  assert.equal(results[0].group, 'Recent');
});

test('recent commands persist, most recent first, without duplicates', () => {
  const storage = memoryStorage();
  recordRecentCommand(storage, 'a');
  recordRecentCommand(storage, 'b');
  recordRecentCommand(storage, 'a');
  assert.deepEqual(loadRecentCommandIds(storage), ['a', 'b']);
  // Survives a "reload": a fresh read of the same storage.
  assert.deepEqual(JSON.parse(storage.getItem(RECENT_COMMANDS_STORAGE_KEY)), ['a', 'b']);
});

test(`at most ${MAX_RECENT_COMMANDS} recent commands are kept`, () => {
  const storage = memoryStorage();
  for (let i = 0; i < MAX_RECENT_COMMANDS + 3; i += 1) recordRecentCommand(storage, `cmd-${i}`);
  const recent = loadRecentCommandIds(storage);
  assert.equal(recent.length, MAX_RECENT_COMMANDS);
  assert.equal(recent[0], `cmd-${MAX_RECENT_COMMANDS + 2}`);
});

test('corrupt or unavailable storage yields an empty history', () => {
  assert.deepEqual(loadRecentCommandIds(memoryStorage({ [RECENT_COMMANDS_STORAGE_KEY]: '{oops' })), []);
  assert.deepEqual(loadRecentCommandIds(memoryStorage({ [RECENT_COMMANDS_STORAGE_KEY]: '"x"' })), []);
  assert.deepEqual(loadRecentCommandIds(null), []);
  const throwing = { getItem() { throw new Error('denied'); }, setItem() { throw new Error('denied'); }, removeItem() {} };
  assert.deepEqual(recordRecentCommand(throwing, 'a'), ['a']);
});

test('clearing removes the history', () => {
  const storage = memoryStorage();
  recordRecentCommand(storage, 'a');
  clearRecentCommands(storage);
  assert.deepEqual(loadRecentCommandIds(storage), []);
});

test('dispatch: href commands navigate', () => {
  const calls = [];
  const result = dispatchCommand(ACTION_COMMANDS.find((c) => c.id === 'action-open-settings'), {
    navigate: (href) => calls.push(['navigate', href]),
    emit: () => calls.push(['emit']),
  });
  assert.equal(result, 'navigated');
  assert.deepEqual(calls, [['navigate', '/settings']]);
});

test('dispatch: switch network calls the network handler with the id', () => {
  let switched = null;
  const result = dispatchCommand(ACTION_COMMANDS.find((c) => c.id === 'action-switch-network-futurenet'), {
    switchNetwork: (id) => { switched = id; },
  });
  assert.equal(result, 'handled');
  assert.equal(switched, 'futurenet');
});

test('dispatch: theme toggle calls the theme handler', () => {
  let toggled = 0;
  assert.equal(
    dispatchCommand(ACTION_COMMANDS.find((c) => c.id === 'action-toggle-theme'), { toggleTheme: () => { toggled += 1; } }),
    'handled',
  );
  assert.equal(toggled, 1);
});

test('dispatch: page-level actions are emitted with their payload', () => {
  const emitted = [];
  const emit = (action, payload) => emitted.push([action, payload]);
  assert.equal(dispatchCommand(ACTION_COMMANDS.find((c) => c.id === 'action-upload-wasm'), { emit }), 'emitted');
  assert.equal(dispatchCommand(ACTION_COMMANDS.find((c) => c.id === 'action-run-last-simulation'), { emit }), 'emitted');
  const fn = buildCommandRegistry({ functions: [{ name: 'transfer' }] }).find((c) => c.id === 'fn-transfer');
  dispatchCommand(fn, { emit });
  assert.deepEqual(emitted, [
    ['upload-wasm', undefined],
    ['run-last-simulation', undefined],
    ['select-function', { name: 'transfer' }],
  ]);
});

test('dispatch: nothing to run is ignored', () => {
  assert.equal(dispatchCommand(undefined, {}), 'ignored');
  assert.equal(dispatchCommand({ id: 'x', title: 'x', group: 'g', action: 'switch-network' }, {}), 'ignored');
});
