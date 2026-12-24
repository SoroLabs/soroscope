'use strict';

// Shared call selection between CallGraphVisualizer and ResourceHeatmap (#1582).
// Runs with: node --test lib/__tests__/callSelection.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  ROOT_PATH,
  childPath,
  parentPath,
  initialSelectionState,
  callSelectionReducer: reduce,
  movePath,
  directionForKey,
} = require('../callSelection');
const { flattenGraph, buildFlowElements } = require('../callGraphLayout');

const graph = {
  root: {
    contract_id: 'CROOT',
    function: 'swap',
    children: [
      { contract_id: 'CA', function: 'transfer', children: [{ contract_id: 'CC', function: 'auth', children: [] }] },
      { contract_id: 'CB', function: 'balance', children: [] },
    ],
  },
};

test('paths: root, children and parents', () => {
  assert.equal(childPath(null, 0), ROOT_PATH);
  assert.equal(childPath('0', 1), '0.1');
  assert.equal(parentPath('0.1.0'), '0.1');
  assert.equal(parentPath('0'), null);
});

test('call graph layout exposes the structural path of each call in pre-order', () => {
  const flat = flattenGraph(graph);
  assert.deepEqual(
    flat.map((n) => [n.path, n.functionName]),
    [['0', 'swap'], ['0.0', 'transfer'], ['0.0.0', 'auth'], ['0.1', 'balance']],
  );
  const { nodes } = buildFlowElements(graph);
  assert.deepEqual(nodes.map((n) => n.data.path), ['0', '0.0', '0.0.0', '0.1']);
});

test('select, toggle and clear', () => {
  let s = reduce(initialSelectionState, { type: 'select', path: '0.1' });
  assert.equal(s.selectedPath, '0.1');
  s = reduce(s, { type: 'toggle', path: '0.1' });
  assert.equal(s.selectedPath, null);
  s = reduce(s, { type: 'toggle', path: '0.0' });
  assert.equal(s.selectedPath, '0.0');
  s = reduce(s, { type: 'clear' });
  assert.equal(s.selectedPath, null);
});

test('one state drives both views: a selection made in either is the same value', () => {
  // Graph node click and heatmap cell click both dispatch the shared path.
  const fromGraph = reduce(initialSelectionState, { type: 'toggle', path: '0.0.0' });
  const fromHeatmap = reduce(initialSelectionState, { type: 'toggle', path: '0.0.0' });
  assert.deepEqual(fromGraph, fromHeatmap);
});

test('graphChanged keeps the selection for the same graph (remount / tab switch)', () => {
  let s = { graphKey: 'run-1', selectedPath: '0.1' };
  s = reduce(s, { type: 'graphChanged', graphKey: 'run-1' });
  assert.equal(s.selectedPath, '0.1');
});

test('graphChanged drops the selection when a new simulation replaces the graph', () => {
  const s = reduce({ graphKey: 'run-1', selectedPath: '0.1' }, { type: 'graphChanged', graphKey: 'run-2' });
  assert.deepEqual(s, { graphKey: 'run-2', selectedPath: null });
});

test('keyboard navigation walks the tree', () => {
  const paths = ['0', '0.0', '0.0.0', '0.1'];
  assert.equal(movePath(null, 'next', paths), '0');
  assert.equal(movePath('0', 'next', paths), '0.0');
  assert.equal(movePath('0.1', 'next', paths), '0.1'); // stays at the end
  assert.equal(movePath('0.0', 'prev', paths), '0');
  assert.equal(movePath('0', 'prev', paths), '0');
  assert.equal(movePath('0.0', 'child', paths), '0.0.0');
  assert.equal(movePath('0.1', 'child', paths), '0.1'); // leaf
  assert.equal(movePath('0.0.0', 'parent', paths), '0.0');
  assert.equal(movePath('0', 'parent', paths), '0');
  assert.equal(movePath('0.0', 'first', paths), '0');
  assert.equal(movePath('0', 'last', paths), '0.1');
  assert.equal(movePath('0', 'next', []), null);
});

test('move action uses the reducer', () => {
  const s = reduce({ graphKey: 'k', selectedPath: '0' }, { type: 'move', direction: 'next', paths: ['0', '0.1'] });
  assert.equal(s.selectedPath, '0.1');
});

test('keys map to directions', () => {
  assert.equal(directionForKey('ArrowDown'), 'next');
  assert.equal(directionForKey('ArrowUp'), 'prev');
  assert.equal(directionForKey('ArrowLeft'), 'parent');
  assert.equal(directionForKey('ArrowRight'), 'child');
  assert.equal(directionForKey('Home'), 'first');
  assert.equal(directionForKey('End'), 'last');
  assert.equal(directionForKey('a'), null);
});

test('unknown actions leave state untouched', () => {
  const s = { graphKey: 'k', selectedPath: '0' };
  assert.equal(reduce(s, { type: 'nope' }), s);
});
