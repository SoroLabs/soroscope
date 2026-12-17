'use strict';

/**
 * Validation for public (build-time) frontend env vars (#1600).
 * Shared by next.config.js (build/start) and unit tests.
 */

const DEFAULT_DEV_API_URL = 'http://localhost:8080';

/** Vars that must be set for a production build. */
const REQUIRED_PROD_ENV = ['NEXT_PUBLIC_API_URL'];

/** Optional URL vars validated when present. */
const URL_ENV = [
  'NEXT_PUBLIC_API_URL',
  'NEXT_PUBLIC_API_URL_MAINNET',
  'NEXT_PUBLIC_API_URL_TESTNET',
  'NEXT_PUBLIC_API_URL_FUTURENET',
  'NEXT_PUBLIC_API_URL_LOCALHOST',
  'NEXT_PUBLIC_PRICE_FEED_URL',
  'NEXT_PUBLIC_TELEMETRY_URL',
  'NEXT_PUBLIC_SHARE_BASE_URL',
  'NEXT_PUBLIC_STELLAR_EXPLORER_URL',
  'NEXT_PUBLIC_OBSERVABILITY_URL',
];

function isHttpUrl(value) {
  try {
    const url = new URL(String(value));
    return url.protocol === 'http:' || url.protocol === 'https:';
  } catch {
    return false;
  }
}

function validatePublicEnv(env = process.env, options = {}) {
  const values = env || {};
  const mode = options.mode ?? values.NODE_ENV ?? 'development';
  const errors = [];
  const warnings = [];

  if (mode === 'production') {
    for (const name of REQUIRED_PROD_ENV) {
      if (!String(values[name] ?? '').trim()) {
        errors.push(
          `${name} is required for production builds. Set it to your deployed analyzer URL (for example https://api.example.com).`,
        );
      }
    }
  } else if (!String(values.NEXT_PUBLIC_API_URL ?? '').trim()) {
    warnings.push(
      `NEXT_PUBLIC_API_URL is not set; local dev falls back to ${DEFAULT_DEV_API_URL}. Copy web/.env.example to web/.env.local to configure it.`,
    );
  }

  for (const name of URL_ENV) {
    const raw = values[name];
    if (raw === undefined || String(raw).trim() === '') continue;
    if (!isHttpUrl(String(raw).trim())) {
      errors.push(`${name} must be a valid http(s) URL (received "${String(raw)}").`);
    }
  }

  if (
    String(values.NEXT_PUBLIC_OBSERVABILITY_ENABLED ?? '').toLowerCase() === 'true' &&
    !String(values.NEXT_PUBLIC_OBSERVABILITY_URL ?? '').trim()
  ) {
    warnings.push(
      'NEXT_PUBLIC_OBSERVABILITY_ENABLED is true but NEXT_PUBLIC_OBSERVABILITY_URL is not set; metrics will only be logged to the console.',
    );
  }

  return { ok: errors.length === 0, errors, warnings };
}

function formatEnvErrors(errors) {
  const lines = (errors || []).map((error) => `  - ${error}`).join('\n');
  return `Invalid frontend environment configuration:\n${lines}\nSee docs/ENVIRONMENT.md and web/.env.example.`;
}

function assertValidPublicEnv(env = process.env, options = {}) {
  const result = validatePublicEnv(env, options);
  if (!result.ok) {
    throw new Error(formatEnvErrors(result.errors));
  }
  return result;
}

module.exports = {
  DEFAULT_DEV_API_URL,
  REQUIRED_PROD_ENV,
  URL_ENV,
  isHttpUrl,
  validatePublicEnv,
  formatEnvErrors,
  assertValidPublicEnv,
};
