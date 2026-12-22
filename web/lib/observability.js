'use strict';

/**
 * Opt-in frontend observability helpers (issue #1602).
 *
 * Enabled only when NEXT_PUBLIC_OBSERVABILITY_ENABLED=true. Events are sent
 * to NEXT_PUBLIC_OBSERVABILITY_URL when configured, otherwise logged to the
 * console. All payloads are redacted before leaving the browser.
 */

const REDACTED = '[REDACTED]';
const SENSITIVE_KEY_PATTERN =
  /(token|authorization|password|passwd|secret|cookie|api[-_]?key|session|email|private[-_]?key|seed)/i;
const EMAIL_PATTERN = /[\w.+-]+@[\w-]+\.[\w.-]+/g;
const VITAL_THRESHOLDS = {
  LCP: [2500, 4000],
  FCP: [1800, 3000],
  TTFB: [800, 1800],
  INP: [200, 500],
  CLS: [0.1, 0.25],
};

function isObservabilityEnabled(env) {
  const source = env || {};
  return String(source.NEXT_PUBLIC_OBSERVABILITY_ENABLED || '').toLowerCase() === 'true';
}

function getObservabilityEndpoint(env) {
  const source = env || {};
  return String(source.NEXT_PUBLIC_OBSERVABILITY_URL || '').trim();
}

function redactString(value) {
  return String(value)
    .replace(/(Bearer\s+)[A-Za-z0-9._~+/-]+=*/gi, `$1${REDACTED}`)
    .replace(/((?:token|api[_-]?key|secret|password|authorization)=)[^&\s]+/gi, `$1${REDACTED}`)
    .replace(EMAIL_PATTERN, REDACTED);
}

function redactObservabilityData(value, seen) {
  if (typeof value === 'string') return redactString(value);
  if (value === null || typeof value !== 'object') return value;

  const visited = seen || new WeakSet();
  if (visited.has(value)) return '[Circular]';
  visited.add(value);

  if (Array.isArray(value)) {
    return value.map((item) => redactObservabilityData(item, visited));
  }

  const out = {};
  for (const [key, item] of Object.entries(value)) {
    out[key] = SENSITIVE_KEY_PATTERN.test(key)
      ? REDACTED
      : redactObservabilityData(item, visited);
  }
  return out;
}

function rateMetric(name, value) {
  const thresholds = VITAL_THRESHOLDS[name];
  if (!thresholds) return 'unknown';
  if (value <= thresholds[0]) return 'good';
  if (value <= thresholds[1]) return 'needs-improvement';
  return 'poor';
}

function trimStack(stack, maxLines) {
  const limit = typeof maxLines === 'number' && maxLines > 0 ? maxLines : 10;
  return String(stack)
    .split('\n')
    .slice(0, limit)
    .join('\n');
}

function sendObservabilityEvent(event, options) {
  const opts = options || {};
  const env = opts.env || process.env || {};
  if (!isObservabilityEnabled(env)) return Promise.resolve(false);

  const payload = redactObservabilityData({
    ...event,
    app_version: env.NEXT_PUBLIC_APP_VERSION || 'dev',
    timestamp: (event && event.timestamp) || new Date().toISOString(),
  });

  const endpoint = getObservabilityEndpoint(env);
  if (!endpoint) {
    const logger = opts.logger || console;
    if (logger && typeof logger.info === 'function') {
      logger.info('[observability]', payload);
    }
    return Promise.resolve(false);
  }

  const fetchImpl = opts.fetchImpl || (typeof fetch === 'function' ? fetch : null);
  if (!fetchImpl) return Promise.resolve(false);

  try {
    const result = fetchImpl(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
      keepalive: true,
    });
    if (result && typeof result.then === 'function') {
      return result.then(() => true).catch(() => false);
    }
    return Promise.resolve(true);
  } catch {
    return Promise.resolve(false);
  }
}

function observeWebVitals(options) {
  const opts = options || {};
  const send =
    opts.send ||
    ((event) => sendObservabilityEvent(event, { env: opts.env, fetchImpl: opts.fetchImpl, logger: opts.logger }));
  const perf =
    opts.performanceImpl || (typeof performance !== 'undefined' ? performance : null);
  const PerformanceObserverImpl =
    opts.PerformanceObserverImpl ||
    (typeof PerformanceObserver !== 'undefined' ? PerformanceObserver : null);
  const cleanups = [];
  const reported = new Set();

  const report = (name, value) => {
    if (typeof value !== 'number' || !Number.isFinite(value)) return;
    send({
      type: 'web_vital',
      name,
      value: Math.round(value * 1000) / 1000,
      unit: name === 'CLS' ? 'score' : 'ms',
      rating: rateMetric(name, value),
    });
  };

  if (perf && typeof perf.getEntriesByType === 'function') {
    try {
      const navEntries = perf.getEntriesByType('navigation');
      const nav = navEntries && navEntries[0];
      if (nav && typeof nav.responseStart === 'number' && nav.responseStart > 0) {
        report('TTFB', Math.max(nav.responseStart - (nav.startTime || 0), 0));
      }
    } catch {
      // Performance timing unavailable; skip TTFB.
    }
  }

  if (PerformanceObserverImpl) {
    const observe = (type, handler) => {
      try {
        const observer = new PerformanceObserverImpl((list) => {
          try {
            handler(list.getEntries ? list.getEntries() : []);
          } catch {
            // Ignore malformed performance entries.
          }
        });
        observer.observe({ type, buffered: true });
        if (typeof observer.disconnect === 'function') {
          cleanups.push(() => observer.disconnect());
        }
      } catch {
        // Entry type not supported in this browser.
      }
    };

    observe('paint', (entries) => {
      const fcp = entries.find((entry) => entry.name === 'first-contentful-paint');
      if (fcp && !reported.has('FCP')) {
        reported.add('FCP');
        report('FCP', fcp.startTime);
      }
    });

    observe('largest-contentful-paint', (entries) => {
      const last = entries[entries.length - 1];
      if (last) report('LCP', last.startTime);
    });

    let cls = 0;
    let clsReported = false;
    observe('layout-shift', (entries) => {
      for (const entry of entries) {
        if (!entry.hadRecentInput) {
          cls += Number(entry.value) || 0;
        }
      }
      if (cls > 0 && !clsReported) {
        clsReported = true;
        report('CLS', cls);
      }
    });

    let maxInteraction = 0;
    const reportInteraction = (duration) => {
      if (typeof duration === 'number' && duration > maxInteraction) {
        maxInteraction = duration;
        report('INP', duration);
      }
    };
    observe('first-input', (entries) => {
      const entry = entries[0];
      if (entry) reportInteraction(Number(entry.duration) || 0);
    });
    observe('event', (entries) => {
      for (const entry of entries) reportInteraction(Number(entry.duration) || 0);
    });
  }

  return () => {
    cleanups.forEach((fn) => {
      try {
        fn();
      } catch {
        // Best-effort teardown.
      }
    });
  };
}

function describeReason(reason) {
  if (reason instanceof Error) {
    return { name: reason.name || 'Error', message: reason.message || 'Unknown error', stack: reason.stack || '' };
  }
  if (reason && typeof reason === 'object') {
    return {
      name: reason.name ? String(reason.name) : 'Error',
      message: reason.message ? String(reason.message) : String(reason),
      stack: typeof reason.stack === 'string' ? reason.stack : '',
    };
  }
  return { name: 'Error', message: reason === undefined ? 'Unknown error' : String(reason), stack: '' };
}

function initErrorReporting(options) {
  const opts = options || {};
  const win = opts.windowImpl || (typeof window !== 'undefined' ? window : null);
  const send =
    opts.send ||
    ((event) => sendObservabilityEvent(event, { env: opts.env, fetchImpl: opts.fetchImpl, logger: opts.logger }));
  if (!win || typeof win.addEventListener !== 'function') return () => {};

  const onError = (event) => {
    if (!event || (!event.error && !event.message)) return;
    const err = event.error instanceof Error ? event.error : null;
    send({
      type: 'client_error',
      mechanism: 'window.onerror',
      name: (err && err.name) || 'Error',
      message: (err && err.message) || event.message || 'Unknown error',
      stack: err && typeof err.stack === 'string' ? trimStack(err.stack, opts.maxStackLines) : null,
      source: event.filename ? String(event.filename).split('?')[0] : null,
      line: event.lineno || null,
      column: event.colno || null,
    });
  };

  const onRejection = (event) => {
    const reason = event ? event.reason : undefined;
    const info = describeReason(reason);
    send({
      type: 'client_error',
      mechanism: 'unhandledrejection',
      name: info.name,
      message: info.message,
      stack: info.stack ? trimStack(info.stack, opts.maxStackLines) : null,
      source: null,
      line: null,
      column: null,
    });
  };

  win.addEventListener('error', onError);
  win.addEventListener('unhandledrejection', onRejection);

  return () => {
    if (typeof win.removeEventListener === 'function') {
      win.removeEventListener('error', onError);
      win.removeEventListener('unhandledrejection', onRejection);
    }
  };
}

function initObservability(options) {
  const opts = options || {};
  const env = opts.env || process.env || {};
  if (!isObservabilityEnabled(env)) return () => {};

  const send =
    opts.onEvent ||
    ((event) => sendObservabilityEvent(event, { env, fetchImpl: opts.fetchImpl, logger: opts.logger }));

  const stopVitals = observeWebVitals({ ...opts, env, send });
  const stopErrors = initErrorReporting({ ...opts, env, send });

  return () => {
    try {
      stopVitals();
    } catch {
      // ignore
    }
    try {
      stopErrors();
    } catch {
      // ignore
    }
  };
}

module.exports = {
  REDACTED,
  isObservabilityEnabled,
  getObservabilityEndpoint,
  redactString,
  redactObservabilityData,
  rateMetric,
  sendObservabilityEvent,
  observeWebVitals,
  initErrorReporting,
  initObservability,
};
