/**
 * User preference storage for custom Soroban RPC and indexer endpoints.
 *
 * Power users running a self-hosted RPC node or indexer can point SoroScope at
 * their own infrastructure. Preferences live in LocalStorage only — nothing is
 * sent to the backend — and every read is defensive because the value can be
 * edited by hand or left over from an older schema.
 */

const SETTINGS_STORAGE_KEY = 'soroscope-user-settings';

/**
 * Schema version of the stored payload. Stored as `{ version, data }`.
 * v1 was the original unversioned flat object; v2 wraps it in an envelope.
 */
const SETTINGS_SCHEMA_VERSION = 2;

/** Empty string means "fall back to the built-in endpoint for the network". */
const DEFAULT_SETTINGS = {
  rpcUrl: '',
  indexerUrl: '',
  requestTimeoutMs: 15000,
};

const MIN_TIMEOUT_MS = 1000;
const MAX_TIMEOUT_MS = 120000;

/**
 * Validate a user supplied endpoint.
 *
 * @param {string} value
 * @param {{ allowEmpty?: boolean }} [options]
 * @returns {{ valid: boolean, normalized: string, error: string|null }}
 */
function validateEndpointUrl(value, options = {}) {
  const allowEmpty = options.allowEmpty !== false;
  const raw = typeof value === 'string' ? value.trim() : '';

  if (raw === '') {
    return allowEmpty
      ? { valid: true, normalized: '', error: null }
      : { valid: false, normalized: '', error: 'Endpoint URL is required' };
  }

  let parsed;
  try {
    parsed = new URL(raw);
  } catch {
    return {
      valid: false,
      normalized: raw,
      error: 'Enter a full URL including the protocol, e.g. https://rpc.example.com',
    };
  }

  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    return {
      valid: false,
      normalized: raw,
      error: `Unsupported protocol "${parsed.protocol}" — use http:// or https://`,
    };
  }

  if (!parsed.hostname) {
    return { valid: false, normalized: raw, error: 'URL is missing a hostname' };
  }

  // Strip trailing slashes so path joining downstream never doubles up.
  const normalized = parsed.toString().replace(/\/+$/, '');
  return { valid: true, normalized, error: null };
}

function clampTimeout(value) {
  const num = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(num)) return DEFAULT_SETTINGS.requestTimeoutMs;
  return Math.min(MAX_TIMEOUT_MS, Math.max(MIN_TIMEOUT_MS, Math.round(num)));
}

/** Coerce an arbitrary object into a complete, valid settings object. */
function normalizeSettings(raw) {
  const input = raw && typeof raw === 'object' ? raw : {};
  const rpc = validateEndpointUrl(input.rpcUrl);
  const indexer = validateEndpointUrl(input.indexerUrl);

  return {
    rpcUrl: rpc.valid ? rpc.normalized : '',
    indexerUrl: indexer.valid ? indexer.normalized : '',
    requestTimeoutMs: clampTimeout(input.requestTimeoutMs),
  };
}

/** Validate a whole form payload before saving. */
function validateSettings(raw) {
  const input = raw && typeof raw === 'object' ? raw : {};
  const errors = {};

  const rpc = validateEndpointUrl(input.rpcUrl);
  if (!rpc.valid) errors.rpcUrl = rpc.error;

  const indexer = validateEndpointUrl(input.indexerUrl);
  if (!indexer.valid) errors.indexerUrl = indexer.error;

  const timeout = input.requestTimeoutMs;
  const timeoutNum = typeof timeout === 'number' ? timeout : Number(timeout);
  // Omitted entirely means "use the default"; present but empty/NaN is an error.
  if (timeout === undefined) {
    // ok
  } else if (timeout === null || timeout === '' || !Number.isFinite(timeoutNum)) {
    errors.requestTimeoutMs = 'Request timeout is required';
  } else if (timeoutNum < MIN_TIMEOUT_MS || timeoutNum > MAX_TIMEOUT_MS) {
    errors.requestTimeoutMs = `Request timeout must be between ${MIN_TIMEOUT_MS} and ${MAX_TIMEOUT_MS} ms`;
  }

  return { valid: Object.keys(errors).length === 0, errors };
}

function isPlainObject(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Upgrade any stored payload to the current schema. Accepts the legacy flat
 * object (v1), the `{ version, data }` envelope, or junk; always returns a
 * complete, valid settings object.
 */
function migrateSettings(raw) {
  if (!isPlainObject(raw)) return { ...DEFAULT_SETTINGS };
  const isEnvelope = typeof raw.version === 'number' && isPlainObject(raw.data);
  // v1 -> v2: the flat object becomes the envelope's data unchanged.
  const data = isEnvelope ? raw.data : raw;
  return normalizeSettings(data);
}

function storedVersion(raw) {
  return isPlainObject(raw) && typeof raw.version === 'number' && isPlainObject(raw.data)
    ? raw.version
    : 1;
}

function resolveStorage(storage) {
  if (storage) return storage;
  if (typeof window !== 'undefined' && window.localStorage) return window.localStorage;
  return null;
}

/**
 * Read saved settings. Always returns a complete object, falling back to
 * defaults when storage is unavailable or the stored value is corrupt.
 */
function loadSettings(storage) {
  const store = resolveStorage(storage);
  if (!store) return { ...DEFAULT_SETTINGS };

  let parsed;
  try {
    const raw = store.getItem(SETTINGS_STORAGE_KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    parsed = JSON.parse(raw);
  } catch {
    // Unparseable value: drop it so it can't keep failing on every load.
    try {
      store.removeItem(SETTINGS_STORAGE_KEY);
    } catch {
      /* ignore */
    }
    return { ...DEFAULT_SETTINGS };
  }

  const settings = migrateSettings(parsed);
  // Persist older schemas in the current shape so the next read is a no-op.
  if (storedVersion(parsed) < SETTINGS_SCHEMA_VERSION) saveSettings(settings, store);
  return settings;
}

/** Persist settings, returning the normalized object that was written. */
function saveSettings(settings, storage) {
  const normalized = normalizeSettings(settings);
  const store = resolveStorage(storage);
  if (!store) return normalized;

  try {
    store.setItem(
      SETTINGS_STORAGE_KEY,
      JSON.stringify({ version: SETTINGS_SCHEMA_VERSION, data: normalized }),
    );
  } catch (error) {
    console.warn('Failed to persist SoroScope settings:', error);
  }

  return normalized;
}

function clearSettings(storage) {
  const store = resolveStorage(storage);
  if (store) {
    try {
      store.removeItem(SETTINGS_STORAGE_KEY);
    } catch (error) {
      console.warn('Failed to clear SoroScope settings:', error);
    }
  }
  return { ...DEFAULT_SETTINGS };
}

/** Custom endpoint wins over the built-in/network default when set. */
function resolveEndpoint(customUrl, fallbackUrl) {
  const custom = validateEndpointUrl(customUrl);
  if (custom.valid && custom.normalized !== '') return custom.normalized;
  return typeof fallbackUrl === 'string' ? fallbackUrl.replace(/\/+$/, '') : '';
}

module.exports = {
  SETTINGS_STORAGE_KEY,
  SETTINGS_SCHEMA_VERSION,
  DEFAULT_SETTINGS,
  MIN_TIMEOUT_MS,
  MAX_TIMEOUT_MS,
  validateEndpointUrl,
  validateSettings,
  normalizeSettings,
  migrateSettings,
  loadSettings,
  saveSettings,
  clearSettings,
  resolveEndpoint,
};
