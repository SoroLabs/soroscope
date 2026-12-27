'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const { computeVirtualWindow } = require('../virtualList');

test('virtualList: empty list renders nothing', () => {
  assert.deepEqual(
    computeVirtualWindow({ total: 0, viewportHeight: 320, rowHeight: 64 }),
    { startIndex: 0, endIndex: 0, paddingTop: 0, paddingBottom: 0 },
  );
});

test('virtualList: renders whole list when smaller than viewport', () => {
  const win = computeVirtualWindow({ total: 3, scrollTop: 0, viewportHeight: 320, rowHeight: 64 });
  assert.equal(win.startIndex, 0);
  assert.equal(win.endIndex, 3);
  assert.equal(win.paddingTop, 0);
  assert.equal(win.paddingBottom, 0);
});

test('virtualList: windows a 1000-row log with overscan and spacers', () => {
  const win = computeVirtualWindow({
    total: 1000,
    scrollTop: 6400,
    viewportHeight: 320,
    rowHeight: 64,
    overscan: 4,
  });
  assert.equal(win.startIndex, 96);
  assert.equal(win.endIndex, 119);
  assert.equal(win.endIndex - win.startIndex, 23);
  assert.equal(win.paddingTop, 96 * 64);
  assert.equal(win.paddingBottom, (1000 - 119) * 64);
  assert.equal(win.paddingTop + (win.endIndex - win.startIndex) * 64 + win.paddingBottom, 1000 * 64);
});

test('virtualList: renders only a small slice for 500+ table rows', () => {
  const total = 5000;
  const win = computeVirtualWindow({
    total,
    scrollTop: 20000,
    viewportHeight: 480,
    rowHeight: 40,
    overscan: 6,
  });
  assert.ok(win.endIndex - win.startIndex <= 40);
  assert.equal(win.paddingTop + (win.endIndex - win.startIndex) * 40 + win.paddingBottom, total * 40);
});

test('virtualList: clamps scroll past the end and negative input', () => {
  const atEnd = computeVirtualWindow({
    total: 100,
    scrollTop: 999999,
    viewportHeight: 320,
    rowHeight: 40,
    overscan: 4,
  });
  assert.equal(atEnd.endIndex, 100);
  assert.equal(atEnd.paddingBottom, 0);
  assert.ok(atEnd.startIndex <= 100);

  const negative = computeVirtualWindow({
    total: 100,
    scrollTop: -500,
    viewportHeight: 320,
    rowHeight: 40,
    overscan: 4,
  });
  assert.equal(negative.startIndex, 0);
  assert.equal(negative.paddingTop, 0);
});
