// panelState.test.js — loading / empty / error states for dashboard panels (#1586)
// Runs with: node --test lib/__tests__/panelState.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  resolvePanelState,
  panelErrorMessage,
  PANEL_EMPTY_STATES,
  PANEL_MIN_HEIGHTS,
} = require('../panelState.js');

test('a panel with content is ready', () => {
  assert.equal(resolvePanelState({}), 'ready');
  assert.equal(resolvePanelState({ isEmpty: false }), 'ready');
});

test('loading wins over error and empty, so stale states never flash', () => {
  assert.equal(resolvePanelState({ loading: true, error: new Error('x'), isEmpty: true }), 'loading');
});

test('an error wins over empty, so failures are not hidden as "no data"', () => {
  assert.equal(resolvePanelState({ error: 'boom', isEmpty: true }), 'error');
  assert.equal(resolvePanelState({ error: new Error('boom') }), 'error');
});

test('falsy errors do not count', () => {
  for (const error of [null, undefined, false, '']) {
    assert.equal(resolvePanelState({ error, isEmpty: true }), 'empty');
  }
});

test('error messages come from strings, Error objects, or a fallback', () => {
  assert.equal(panelErrorMessage('Network down'), 'Network down');
  assert.equal(panelErrorMessage(new Error('Timed out')), 'Timed out');
  assert.equal(panelErrorMessage({}), 'Something went wrong.');
  assert.equal(panelErrorMessage(null, 'Custom'), 'Custom');
});

test('the explorer empty state offers "Run simulation" and "Upload WASM"', () => {
  const copy = PANEL_EMPTY_STATES.explorer;
  assert.ok(copy.title.length > 0);
  assert.ok(copy.description.length > 0);
  assert.deepEqual(
    copy.actions.map((a) => a.label),
    ['Run simulation', 'Upload WASM'],
  );
});

test('every empty state has copy and an action', () => {
  for (const [panel, copy] of Object.entries(PANEL_EMPTY_STATES)) {
    assert.ok(copy.title, `${panel} title`);
    assert.ok(copy.description, `${panel} description`);
    assert.ok(copy.actions.length > 0, `${panel} actions`);
    for (const action of copy.actions) {
      assert.match(action.id, /^[a-z-]+$/);
    }
  }
});

test('every panel with an empty state has a fixed height, so states do not shift layout', () => {
  for (const panel of Object.keys(PANEL_EMPTY_STATES)) {
    assert.ok(Number.isInteger(PANEL_MIN_HEIGHTS[panel]) && PANEL_MIN_HEIGHTS[panel] > 0, panel);
  }
});

test('the copy is frozen', () => {
  assert.ok(Object.isFrozen(PANEL_EMPTY_STATES));
  assert.ok(Object.isFrozen(PANEL_EMPTY_STATES.explorer.actions));
});
