'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  UNKNOWN,
  FALLBACK_VERSION,
  normalizeBuildInfo,
  formatDiagnostics,
} = require('../buildInfo');

test('normalizeBuildInfo falls back when values are missing or blank', () => {
  const info = normalizeBuildInfo({});
  assert.equal(info.version, FALLBACK_VERSION);
  assert.equal(info.commit, UNKNOWN);
  assert.equal(info.buildTime, UNKNOWN);
  assert.equal(info.environment, 'development');
});

test('normalizeBuildInfo trims injected values', () => {
  const info = normalizeBuildInfo({
    NEXT_PUBLIC_APP_VERSION: ' 1.2.3 ',
    NEXT_PUBLIC_BUILD_COMMIT: ' abc1234 ',
    NEXT_PUBLIC_BUILD_TIME: '2026-01-01T00:00:00.000Z',
    NODE_ENV: 'production',
  });
  assert.deepEqual(info, {
    version: '1.2.3',
    commit: 'abc1234',
    buildTime: '2026-01-01T00:00:00.000Z',
    environment: 'production',
  });
});

test('formatDiagnostics lists build, network and API information', () => {
  const text = formatDiagnostics({
    version: '0.1.0',
    commit: 'abc1234',
    buildTime: '2026-01-01T00:00:00.000Z',
    environment: 'production',
    network: 'testnet',
    apiBaseUrl: 'https://api.example.com',
    pageUrl: 'https://app.example.com/',
  });
  assert.match(text, /^SoroScope diagnostics\n/);
  assert.match(text, /version: 0\.1\.0/);
  assert.match(text, /commit: abc1234/);
  assert.match(text, /network: testnet/);
  assert.match(text, /apiBaseUrl: https:\/\/api\.example\.com/);
  assert.match(text, /pageUrl: https:\/\/app\.example\.com\//);
});

test('formatDiagnostics marks missing fields as unknown', () => {
  const text = formatDiagnostics({ version: '0.1.0' });
  assert.match(text, /commit: unknown/);
  assert.match(text, /network: unknown/);
  assert.match(text, /apiBaseUrl: unknown/);
});
