/**
 * Recent client-side events for the debug panel (#1585).
 *
 * API requests, responses, errors and WebSocket status changes are kept in a
 * fixed-size in-memory ring buffer (never persisted, never sent anywhere).
 * Every event is redacted when it is recorded, and again when it is exported,
 * so secrets cannot reach the panel, the clipboard or a bug report.
 *
 * Pure and DOM-free (environment and storage are injected) so it can be unit
 * tested directly.
 */

const DEBUG_EVENT_CAPACITY = 100;
const DEBUG_PANEL_STORAGE_KEY = 'soroscope:debug-panel';
const REDACTED = '[REDACTED]';

/** Object keys whose values are always hidden. */
const SENSITIVE_KEY_RE =
  /pass(word|phrase)?|secret|token|api[-_]?key|authori[sz]ation|^auth$|cookie|session|credential|seed|mnemonic|private[-_]?key|signature|^sig$/i;

/** URL query parameters whose values are hidden. */
const SENSITIVE_PARAM_RE = /^(token|access_token|refresh_token|id_token|key|apikey|api_key|secret|signature|sig|auth|password|session)$/i;

/** Stellar secret seeds (S + 55 base32 chars). */
const STELLAR_SECRET_RE = /\bS[A-Z2-7]{55}\b/g;
/** Bearer / Basic credentials inside a string. */
const AUTH_SCHEME_RE = /\b(Bearer|Basic|Token)\s+[A-Za-z0-9._~+/=-]+/gi;
/** JSON Web Tokens. */
const JWT_RE = /\beyJ[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}\.[A-Za-z0-9_-]{5,}\b/g;

const MAX_STRING_LENGTH = 500;
const MAX_ARRAY_ITEMS = 20;
const MAX_DEPTH = 5;

function redactUrlParams(text) {
  return text.replace(/([?&])([^=&#\s]+)=([^&#\s]*)/g, (match, sep, name, value) =>
    SENSITIVE_PARAM_RE.test(name) && value !== '' ? `${sep}${name}=${REDACTED}` : match,
  );
}

/** Redacts secrets inside free text. */
function redactString(value) {
  let text = String(value);
  text = text.replace(STELLAR_SECRET_RE, '[REDACTED_SECRET_KEY]');
  text = text.replace(JWT_RE, REDACTED);
  text = text.replace(AUTH_SCHEME_RE, (_m, scheme) => `${scheme} ${REDACTED}`);
  text = redactUrlParams(text);
  if (text.length > MAX_STRING_LENGTH) text = `${text.slice(0, MAX_STRING_LENGTH)}… (${text.length - MAX_STRING_LENGTH} more chars)`;
  return text;
}

/**
 * Deep copy of `value` with secrets removed: sensitive keys are replaced,
 * strings are scrubbed, and depth/array size are capped.
 */
function redact(value, depth = 0) {
  if (value === null || value === undefined) return value;
  if (typeof value === 'string') return redactString(value);
  if (typeof value === 'number' || typeof value === 'boolean') return value;
  if (typeof value === 'bigint') return value.toString();
  if (typeof value === 'function' || typeof value === 'symbol') return undefined;
  if (depth >= MAX_DEPTH) return '[…]';
  if (Array.isArray(value)) {
    const items = value.slice(0, MAX_ARRAY_ITEMS).map((item) => redact(item, depth + 1));
    if (value.length > MAX_ARRAY_ITEMS) items.push(`… ${value.length - MAX_ARRAY_ITEMS} more`);
    return items;
  }
  if (value instanceof Error) {
    return { name: value.name, message: redactString(value.message) };
  }
  const out = {};
  for (const [key, inner] of Object.entries(value)) {
    out[key] = SENSITIVE_KEY_RE.test(key) ? REDACTED : redact(inner, depth + 1);
  }
  return out;
}

/**
 * A ring buffer of redacted events.
 *
 * @param {{ capacity?: number, now?: () => number }} [options]
 */
function createDebugEventLog(options = {}) {
  const capacity = Number.isInteger(options.capacity) && options.capacity > 0 ? options.capacity : DEBUG_EVENT_CAPACITY;
  const now = typeof options.now === 'function' ? options.now : () => Date.now();
  let events = [];
  let nextId = 1;
  const listeners = new Set();

  const notify = () => {
    for (const listener of listeners) {
      try {
        listener(events);
      } catch {
        // A broken listener must not break recording.
      }
    }
  };

  return {
    /** Records an event ({ type, ...details }); returns the stored copy. */
    record(event) {
      const safe = redact(event || {});
      const entry = { ...safe, id: nextId, time: new Date(now()).toISOString(), type: safe.type || 'event' };
      nextId += 1;
      events = [...events, entry].slice(-capacity);
      notify();
      return entry;
    },
    /** Oldest first. */
    list() {
      return events;
    },
    clear() {
      events = [];
      notify();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    get capacity() {
      return capacity;
    },
  };
}

/** Pretty JSON for the clipboard, redacted once more for safety. */
function exportDebugEvents(events, meta = {}) {
  return JSON.stringify(
    { exportedAt: new Date().toISOString(), ...redact(meta), events: redact(events || []) },
    null,
    2,
  );
}

/**
 * Whether the debug panel may be used at all.
 *
 * `NEXT_PUBLIC_DEBUG_PANEL`: "off" / "false" / "0" disables it everywhere,
 * "on" / "true" / "1" allows it in production too. When unset it is allowed
 * outside production only.
 */
function isDebugPanelAllowed(env = {}) {
  const setting = String(env.NEXT_PUBLIC_DEBUG_PANEL == null ? '' : env.NEXT_PUBLIC_DEBUG_PANEL).trim().toLowerCase();
  if (['off', 'false', '0', 'no'].includes(setting)) return false;
  if (['on', 'true', '1', 'yes'].includes(setting)) return true;
  return env.NODE_ENV !== 'production';
}

/** Whether the user opted in to the panel (via ?debug=1 or a previous opt-in). */
function isDebugPanelOptedIn(storage, search = '') {
  const params = new URLSearchParams(search || '');
  if (params.get('debug') === '1') {
    try {
      if (storage) storage.setItem(DEBUG_PANEL_STORAGE_KEY, '1');
    } catch {
      // ignore
    }
    return true;
  }
  if (params.get('debug') === '0') {
    try {
      if (storage) storage.removeItem(DEBUG_PANEL_STORAGE_KEY);
    } catch {
      // ignore
    }
    return false;
  }
  try {
    return Boolean(storage) && storage.getItem(DEBUG_PANEL_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

function setDebugPanelOptIn(storage, enabled) {
  try {
    if (!storage) return;
    if (enabled) storage.setItem(DEBUG_PANEL_STORAGE_KEY, '1');
    else storage.removeItem(DEBUG_PANEL_STORAGE_KEY);
  } catch {
    // ignore
  }
}

/** App-wide log. Recording is a no-op when the panel is not allowed. */
const debugEventLog = createDebugEventLog();

/**
 * The build-time config. Next.js inlines `process.env.NEXT_PUBLIC_*` and
 * `process.env.NODE_ENV` only when written out literally, so read them that
 * way (guarded for runtimes without `process`).
 */
function debugPanelEnv() {
  try {
    return {
      NEXT_PUBLIC_DEBUG_PANEL: process.env.NEXT_PUBLIC_DEBUG_PANEL,
      NODE_ENV: process.env.NODE_ENV,
    };
  } catch {
    return {};
  }
}

const recordingAllowed = isDebugPanelAllowed(debugPanelEnv());

function recordDebugEvent(event) {
  if (!recordingAllowed) return null;
  try {
    return debugEventLog.record(event);
  } catch {
    return null;
  }
}

module.exports = {
  DEBUG_EVENT_CAPACITY,
  DEBUG_PANEL_STORAGE_KEY,
  REDACTED,
  createDebugEventLog,
  debugEventLog,
  debugPanelEnv,
  exportDebugEvents,
  isDebugPanelAllowed,
  isDebugPanelOptedIn,
  recordDebugEvent,
  redact,
  redactString,
  setDebugPanelOptIn,
};
