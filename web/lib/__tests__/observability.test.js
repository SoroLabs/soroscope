'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const observability = require('../observability');

test('observability is opt-in via NEXT_PUBLIC_OBSERVABILITY_ENABLED', () => {
  assert.equal(observability.isObservabilityEnabled({}), false);
  assert.equal(observability.isObservabilityEnabled({ NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'false' }), false);
  assert.equal(observability.isObservabilityEnabled({ NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'true' }), true);
});

test('redaction strips sensitive keys, bearer tokens, query tokens and emails', () => {
  const input = {
    message: 'failed with Bearer abc.def.ghi for alice@example.com',
    stack: 'Error: token=supersecret\n    at foo (app.js:1:1)',
    authorization: 'Bearer topsecret',
    apiKey: 'key-123',
    nested: { password: 'hunter2', wallet: 'GABC', userEmail: 'bob@example.com' },
    events: ['ok', 'token=xyz'],
  };
  const redacted = observability.redactObservabilityData(input);
  assert.equal(redacted.authorization, '[REDACTED]');
  assert.equal(redacted.apiKey, '[REDACTED]');
  assert.equal(redacted.nested.password, '[REDACTED]');
  assert.equal(redacted.nested.userEmail, '[REDACTED]');
  assert.equal(redacted.nested.wallet, 'GABC');
  assert.ok(!JSON.stringify(redacted).includes('abc.def.ghi'));
  assert.ok(!JSON.stringify(redacted).includes('supersecret'));
  assert.ok(!JSON.stringify(redacted).includes('alice@example.com'));
  assert.ok(!JSON.stringify(redacted).includes('token=xyz'));
  assert.ok(!JSON.stringify(redacted).includes('hunter2'));
});

test('redaction handles circular structures', () => {
  const node = { name: 'root' };
  node.self = node;
  const redacted = observability.redactObservabilityData(node);
  assert.equal(redacted.self, '[Circular]');
});

test('sendObservabilityEvent posts redacted payload to configured endpoint', async () => {
  let captured = null;
  const fetchImpl = async (url, init) => {
    captured = { url, init };
    return { ok: true };
  };
  const ok = await observability.sendObservabilityEvent(
    { type: 'web_vital', name: 'LCP', value: 1200, token: 'secret-token' },
    {
      env: {
        NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'true',
        NEXT_PUBLIC_OBSERVABILITY_URL: 'https://obs.example.test/ingest',
        NEXT_PUBLIC_APP_VERSION: '1.2.3',
      },
      fetchImpl,
    }
  );
  assert.equal(ok, true);
  assert.equal(captured.url, 'https://obs.example.test/ingest');
  assert.equal(captured.init.method, 'POST');
  assert.equal(captured.init.keepalive, true);
  const body = JSON.parse(captured.init.body);
  assert.equal(body.token, '[REDACTED]');
  assert.equal(body.app_version, '1.2.3');
});

test('sendObservabilityEvent logs to console when no endpoint is set and is silent when disabled', async () => {
  const logs = [];
  const logger = { info: (...args) => logs.push(args) };
  await observability.sendObservabilityEvent(
    { type: 'client_error', message: 'boom' },
    { env: { NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'true' }, logger }
  );
  assert.equal(logs.length, 1);
  assert.equal(logs[0][0], '[observability]');

  await observability.sendObservabilityEvent(
    { type: 'client_error', message: 'boom' },
    { env: { NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'false' }, logger }
  );
  assert.equal(logs.length, 1);
});

test('observeWebVitals reports TTFB and paint/CLS metrics', () => {
  const events = [];
  const observers = [];
  class FakePerformanceObserver {
    constructor(cb) {
      this.cb = cb;
      this.disconnected = false;
      observers.push(this);
    }
    observe(options) {
      this.type = options.type;
    }
    disconnect() {
      this.disconnected = true;
    }
  }
  const performanceImpl = {
    getEntriesByType: (type) =>
      type === 'navigation' ? [{ startTime: 0, responseStart: 420 }] : [],
  };
  const stop = observability.observeWebVitals({
    send: (event) => events.push(event),
    performanceImpl,
    PerformanceObserverImpl: FakePerformanceObserver,
  });

  for (const observer of observers) {
    if (observer.type === 'paint') {
      observer.cb({ getEntries: () => [{ name: 'first-contentful-paint', startTime: 900 }] });
    } else if (observer.type === 'layout-shift') {
      observer.cb({ getEntries: () => [{ value: 0.15, hadRecentInput: false }] });
    }
  }

  const names = events.map((event) => event.name);
  assert.ok(names.includes('TTFB'));
  assert.ok(names.includes('FCP'));
  assert.ok(names.includes('CLS'));
  const ttfb = events.find((event) => event.name === 'TTFB');
  assert.equal(ttfb.value, 420);
  assert.equal(ttfb.rating, 'good');

  stop();
  assert.ok(observers.every((observer) => observer.disconnected));
});

test('initErrorReporting hooks error and unhandledrejection listeners with cleanup', () => {
  const listeners = {};
  const win = {
    addEventListener: (type, handler) => {
      listeners[type] = handler;
    },
    removeEventListener: (type) => {
      delete listeners[type];
    },
  };
  const events = [];
  const stop = observability.initErrorReporting({
    windowImpl: win,
    send: (event) => events.push(event),
  });

  const error = new Error('Kaboom');
  listeners.error({ error, message: 'Kaboom', filename: 'https://app.test/_next/main.js?v=1', lineno: 10, colno: 2 });
  listeners.error({ message: undefined, error: null });
  listeners.unhandledrejection({ reason: 'plain rejection' });

  assert.equal(events.length, 2);
  assert.equal(events[0].type, 'client_error');
  assert.equal(events[0].message, 'Kaboom');
  assert.equal(events[0].source, 'https://app.test/_next/main.js');
  assert.equal(events[1].mechanism, 'unhandledrejection');
  assert.equal(events[1].message, 'plain rejection');

  stop();
  assert.equal(listeners.error, undefined);
  assert.equal(listeners.unhandledrejection, undefined);
});

test('initObservability is a no-op when disabled and wires hooks when enabled', () => {
  const cleanups = [];
  const disabledCleanup = observability.initObservability({
    env: { NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'false' },
    onEvent: () => cleanups.push('event'),
  });
  disabledCleanup();

  const events = [];
  const win = {
    addEventListener: () => {},
    removeEventListener: () => {},
  };
  const cleanup = observability.initObservability({
    env: { NEXT_PUBLIC_OBSERVABILITY_ENABLED: 'true' },
    onEvent: (event) => events.push(event),
    windowImpl: win,
    performanceImpl: { getEntriesByType: () => [] },
    PerformanceObserverImpl: null,
  });
  assert.equal(typeof cleanup, 'function');
  cleanup();
});
