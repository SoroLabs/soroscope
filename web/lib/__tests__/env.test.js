'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  DEFAULT_DEV_API_URL,
  validatePublicEnv,
  formatEnvErrors,
  assertValidPublicEnv,
} = require('../env');

test('env: production requires NEXT_PUBLIC_API_URL', () => {
  const result = validatePublicEnv({ NODE_ENV: 'production' });
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((e) => e.includes('NEXT_PUBLIC_API_URL is required')));
});

test('env: production passes with a valid API URL', () => {
  const result = validatePublicEnv({
    NODE_ENV: 'production',
    NEXT_PUBLIC_API_URL: 'https://api.example.com',
  });
  assert.equal(result.ok, true);
  assert.deepEqual(result.errors, []);
});

test('env: local dev allows a missing API URL with a safe default warning', () => {
  const result = validatePublicEnv({ NODE_ENV: 'development' });
  assert.equal(result.ok, true);
  assert.ok(result.warnings.some((w) => w.includes(DEFAULT_DEV_API_URL)));
});

test('env: malformed URL vars produce clear errors', () => {
  const result = validatePublicEnv({
    NODE_ENV: 'production',
    NEXT_PUBLIC_API_URL: 'not-a-url',
    NEXT_PUBLIC_PRICE_FEED_URL: 'ftp://prices.example.com',
  });
  assert.equal(result.ok, false);
  assert.ok(result.errors.some((e) => e.includes('NEXT_PUBLIC_API_URL must be a valid http(s) URL')));
  assert.ok(result.errors.some((e) => e.includes('NEXT_PUBLIC_PRICE_FEED_URL must be a valid http(s) URL')));
});

test('env: optional per-network URLs are validated when set', () => {
  const result = validatePublicEnv({
    NODE_ENV: 'production',
    NEXT_PUBLIC_API_URL: 'https://api.example.com',
    NEXT_PUBLIC_API_URL_TESTNET: 'https://testnet.example.com',
    NEXT_PUBLIC_API_URL_MAINNET: '',
  });
  assert.equal(result.ok, true);

  const bad = validatePublicEnv({
    NODE_ENV: 'production',
    NEXT_PUBLIC_API_URL: 'https://api.example.com',
    NEXT_PUBLIC_API_URL_TESTNET: '://broken',
  });
  assert.equal(bad.ok, false);
});

test('env: assertValidPublicEnv throws a formatted, actionable message', () => {
  assert.throws(
    () => assertValidPublicEnv({ NODE_ENV: 'production' }),
    (err) => {
      assert.match(err.message, /Invalid frontend environment configuration/);
      assert.match(err.message, /NEXT_PUBLIC_API_URL/);
      assert.match(err.message, /docs\/ENVIRONMENT\.md/);
      return true;
    },
  );
  assert.equal(typeof formatEnvErrors(['x']), 'string');
});

test('env: observability enabled without endpoint only warns', () => {
  const result = validatePublicEnv({
    NODE_ENV: 'production',
    NEXT_PUBLIC_API_URL: 'https://api.example.com',
    NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'true',
  });
  assert.equal(result.ok, true);
  assert.ok(result.warnings.some((w) => w.includes('NEXT_PUBLIC_OBSERVABILITY_URL')));
});
