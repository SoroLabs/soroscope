/**
 * Versioned codec for shareable simulator permalinks (issue #1590).
 *
 * A share link looks like `<origin><pathname>?state=<payload>`, where
 * `<payload>` is a base64url-encoded JSON document carrying the contract id,
 * the selected function, the argument values and the active view tab.
 *
 * Design constraints:
 *  - **Versioned** (`v`) so the shape can evolve without old links silently
 *    decoding into the wrong state; unknown versions decode to `null`.
 *  - **Bounded**: the encoded payload, the argument count and every individual
 *    field are size-capped so a crafted link cannot blow up memory or the URL.
 *  - **Fail closed**: anything that is not a well-formed payload decodes to
 *    `null`, which callers treat as "ignore and keep the default state".
 *  - **Prototype-pollution safe**: `__proto__` / `constructor` / `prototype`
 *    argument names are dropped instead of being assigned onto objects.
 */

const PERMALINK_VERSION = 1;
const PERMALINK_QUERY_PARAM = 'state';

/** Ceiling for the whole `?state=` value, in characters. */
const MAX_ENCODED_LENGTH = 8192;
/** Ceiling on how many arguments a link may carry. */
const MAX_ARGS = 64;
const MAX_ARG_KEY_LENGTH = 128;
const MAX_ARG_VALUE_LENGTH = 4096;
/** Ceiling for the scalar fields (network, contract id, function, tab). */
const MAX_FIELD_LENGTH = 256;

const FORBIDDEN_ARG_KEYS = new Set(['__proto__', 'constructor', 'prototype']);

const KNOWN_NETWORKS = new Set(['mainnet', 'testnet', 'futurenet', 'localhost']);
const KNOWN_VIEW_TABS = new Set([
  'explorer',
  'schema',
  'disassembly',
  'history',
  'transactions',
  'analytics',
]);

/** The state shape callers get back from {@link decodePermalinkState}. */
/**
 * @typedef {object} PermalinkState
 * @property {number} version
 * @property {string} network
 * @property {string} contractId
 * @property {string} fnName
 * @property {Record<string, string>} args
 * @property {string} viewTab
 */

/** @returns {PermalinkState} */
function defaultPermalinkState() {
  return {
    version: PERMALINK_VERSION,
    network: 'testnet',
    contractId: '',
    fnName: '',
    args: {},
    viewTab: 'explorer',
  };
}

function bytesToBase64Url(bytes) {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function base64UrlToBytes(value) {
  const normalized = value.replace(/-/g, '+').replace(/_/g, '/');
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(normalized)) {
    throw new Error('not base64url');
  }
  const padded = normalized + '='.repeat((4 - (normalized.length % 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function sanitizeField(value, fallback) {
  if (typeof value !== 'string') return fallback;
  const trimmed = value.trim();
  if (trimmed === '' || trimmed.length > MAX_FIELD_LENGTH) return fallback;
  // Strip control characters that could break rendering or the URL itself.
  // eslint-disable-next-line no-control-regex
  return trimmed.replace(/[\u0000-\u001f\u007f]/g, '');
}

function sanitizeArgs(value) {
  /** @type {Record<string, string>} */
  const args = {};
  if (!isPlainObject(value)) return args;

  let count = 0;
  for (const key of Object.keys(value)) {
    if (count >= MAX_ARGS) break;
    if (key.length === 0 || key.length > MAX_ARG_KEY_LENGTH) continue;
    if (FORBIDDEN_ARG_KEYS.has(key)) continue;
    if (!Object.prototype.hasOwnProperty.call(value, key)) continue;

    const raw = value[key];
    // Only scalars are valid form values; objects/arrays are dropped rather
    // than stringified so a link cannot smuggle nested structures through.
    if (typeof raw === 'number' || typeof raw === 'boolean') {
      args[key] = String(raw);
      count += 1;
      continue;
    }
    if (typeof raw !== 'string') continue;
    if (raw.length > MAX_ARG_VALUE_LENGTH) continue;
    // eslint-disable-next-line no-control-regex
    args[key] = raw.replace(/[\u0000-\u001f\u007f]/g, '');
    count += 1;
  }
  return args;
}

/**
 * Encode simulation state into a compact base64url string for `?state=`.
 *
 * Returns an empty string when nothing usable can be serialized so callers
 * can still render a (param-less) URL instead of throwing.
 *
 * @param {Partial<PermalinkState> & { args?: Record<string, unknown> }} state
 * @returns {string}
 */
function encodePermalinkState(state) {
  if (!isPlainObject(state)) return '';
  try {
    const payload = {
      v: PERMALINK_VERSION,
      n: sanitizeField(state.network, 'testnet'),
      c: sanitizeField(state.contractId, ''),
      f: sanitizeField(state.fnName, ''),
      a: sanitizeArgs(state.args),
      t: sanitizeField(state.viewTab, 'explorer'),
    };
    const json = JSON.stringify(payload);
    const encoded = bytesToBase64Url(new TextEncoder().encode(json));
    if (encoded.length === 0 || encoded.length > MAX_ENCODED_LENGTH) return '';
    return encoded;
  } catch {
    return '';
  }
}

/**
 * Decode a `?state=` value back into validated simulation state.
 *
 * @param {unknown} encoded
 * @returns {PermalinkState | null} `null` when the payload must be ignored.
 */
function decodePermalinkState(encoded) {
  if (typeof encoded !== 'string') return null;
  if (encoded.length === 0 || encoded.length > MAX_ENCODED_LENGTH) return null;
  // Reject anything that is not a single URL-safe token (path traversal,
  // fragments, percent-escapes, whitespace injection, ...).
  if (!/^[A-Za-z0-9_-]+$/.test(encoded)) return null;

  let parsed;
  try {
    const json = new TextDecoder().decode(base64UrlToBytes(encoded));
    parsed = JSON.parse(json);
  } catch {
    return null;
  }

  if (!isPlainObject(parsed)) return null;
  if (parsed.v !== PERMALINK_VERSION) return null;

  // A payload we produced always carries every field; anything else (e.g. a
  // hand-crafted `{"v":1}`) is not a simulation state we can trust.
  const hasAnyField = ['n', 'c', 'f', 'a', 't'].some((key) =>
    Object.prototype.hasOwnProperty.call(parsed, key),
  );
  if (!hasAnyField) return null;

  const network = sanitizeField(parsed.n, 'testnet');
  const contractId = sanitizeField(parsed.c, '');
  const fnName = sanitizeField(parsed.f, '');
  const viewTab = sanitizeField(parsed.t, 'explorer');

  return {
    version: PERMALINK_VERSION,
    network: KNOWN_NETWORKS.has(network) ? network : 'testnet',
    contractId,
    fnName,
    args: sanitizeArgs(parsed.a),
    viewTab: KNOWN_VIEW_TABS.has(viewTab) ? viewTab : 'explorer',
  };
}

/**
 * Build the absolute share URL for a simulation state.
 *
 * @param {Partial<PermalinkState> & { args?: Record<string, unknown> }} state
 * @param {string} [baseUrl] Defaults to the current origin + pathname.
 * @returns {string}
 */
function buildPermalinkUrl(state, baseUrl) {
  const encoded = encodePermalinkState(state);
  const base =
    (typeof baseUrl === 'string' && baseUrl.trim()) ||
    (typeof window !== 'undefined' && window.location
      ? `${window.location.origin}${window.location.pathname}`
      : '');
  const cleanBase = base.replace(/[?#].*$/, '').replace(/\/+$/, '');
  if (!encoded) return cleanBase;
  return `${cleanBase}?${PERMALINK_QUERY_PARAM}=${encoded}`;
}

/**
 * Read and decode the simulation state out of a URL search string.
 *
 * @param {string} search
 * @returns {PermalinkState | null}
 */
function readPermalinkFromSearch(search) {
  if (typeof search !== 'string' || search === '') return null;
  try {
    const params = new URLSearchParams(search.startsWith('?') ? search : `?${search}`);
    return decodePermalinkState(params.get(PERMALINK_QUERY_PARAM));
  } catch {
    return null;
  }
}

module.exports = {
  PERMALINK_VERSION,
  PERMALINK_QUERY_PARAM,
  MAX_ENCODED_LENGTH,
  MAX_ARGS,
  MAX_ARG_KEY_LENGTH,
  MAX_ARG_VALUE_LENGTH,
  MAX_FIELD_LENGTH,
  KNOWN_NETWORKS,
  KNOWN_VIEW_TABS,
  defaultPermalinkState,
  encodePermalinkState,
  decodePermalinkState,
  buildPermalinkUrl,
  readPermalinkFromSearch,
};
