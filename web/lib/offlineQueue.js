// Offline request queue with persistence, dedupe and retry backoff (#1576).
//
// Requests made while offline are stored as plain descriptors
// ({ kind, payload }) in localStorage, so they survive a refresh, and are
// replayed through a handler registered for their kind once the browser is
// back online. Closures can't be persisted, which is why replay goes through
// handlers rather than stored functions.

const DEFAULT_STORAGE_KEY = 'soroscope-offline-queue';
const DEFAULT_MAX_SIZE = 25;
const DEFAULT_BASE_DELAY_MS = 1000;
const DEFAULT_MAX_DELAY_MS = 30000;
const DEFAULT_MAX_ATTEMPTS = 5;

/** JSON with sorted keys, so { a, b } and { b, a } dedupe to the same request. */
function stableStringify(value) {
  if (value === null || typeof value !== 'object') return JSON.stringify(value) ?? 'null';
  if (Array.isArray(value)) return `[${value.map(stableStringify).join(',')}]`;
  const keys = Object.keys(value).filter((k) => value[k] !== undefined).sort();
  return `{${keys.map((k) => `${JSON.stringify(k)}:${stableStringify(value[k])}`).join(',')}}`;
}

function dedupeKey(kind, payload) {
  return `${kind}:${stableStringify(payload)}`;
}

/** Exponential backoff: base * 2^(attempt-1), capped. */
function backoffDelay(attempt, baseDelayMs = DEFAULT_BASE_DELAY_MS, maxDelayMs = DEFAULT_MAX_DELAY_MS) {
  if (!Number.isFinite(attempt) || attempt < 1) return 0;
  return Math.min(maxDelayMs, baseDelayMs * 2 ** (attempt - 1));
}

function isValidEntry(entry) {
  return (
    entry !== null &&
    typeof entry === 'object' &&
    typeof entry.id === 'string' &&
    typeof entry.kind === 'string' &&
    typeof entry.key === 'string' &&
    Number.isFinite(entry.createdAt)
  );
}

class OfflineRequestQueue {
  constructor(options = {}) {
    this.storage = options.storage === undefined ? defaultStorage() : options.storage;
    this.storageKey = options.storageKey || DEFAULT_STORAGE_KEY;
    this.maxSize = options.maxSize || DEFAULT_MAX_SIZE;
    this.baseDelayMs = options.baseDelayMs ?? DEFAULT_BASE_DELAY_MS;
    this.maxDelayMs = options.maxDelayMs ?? DEFAULT_MAX_DELAY_MS;
    this.maxAttempts = options.maxAttempts ?? DEFAULT_MAX_ATTEMPTS;
    this.now = options.now || (() => Date.now());
    this.isOnline = options.isOnline || (() => typeof navigator === 'undefined' || navigator.onLine !== false);
    this.setTimer = options.setTimeout || ((fn, ms) => setTimeout(fn, ms));
    this.clearTimer = options.clearTimeout || ((t) => clearTimeout(t));

    this.handlers = new Map();
    this.listeners = new Set();
    this.timer = null;
    this.flushing = null;
    this.attempt = 0;
    this.lastRetryAt = null;
    this.nextRetryAt = null;
    this.lastError = null;
    this.idCounter = 0;
    this.entries = this.load();
  }

  // ── Persistence ──────────────────────────────────────────────────────────

  load() {
    if (!this.storage) return [];
    try {
      const raw = this.storage.getItem(this.storageKey);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      const list = Array.isArray(parsed) ? parsed.filter(isValidEntry) : [];
      return list.slice(-this.maxSize);
    } catch {
      // Corrupt value: start clean instead of failing on every load.
      try {
        this.storage.removeItem(this.storageKey);
      } catch {
        /* ignore */
      }
      return [];
    }
  }

  persist() {
    if (!this.storage) return;
    try {
      if (this.entries.length === 0) this.storage.removeItem(this.storageKey);
      else this.storage.setItem(this.storageKey, JSON.stringify(this.entries));
    } catch {
      // Quota exceeded / private mode: keep the in-memory queue.
    }
  }

  // ── Public API ───────────────────────────────────────────────────────────

  /**
   * Queue a request. Identical requests (same kind and payload) are stored
   * once. When the queue is full the oldest request is dropped.
   * @returns {{ id: string, duplicate: boolean, dropped: number }}
   */
  enqueue(kind, payload = null) {
    if (typeof kind !== 'string' || kind === '') throw new Error('A request kind is required');
    const key = dedupeKey(kind, payload);
    const existing = this.entries.find((e) => e.key === key);
    if (existing) return { id: existing.id, duplicate: true, dropped: 0 };

    const entry = {
      id: `${this.now().toString(36)}-${(this.idCounter++).toString(36)}`,
      kind,
      payload,
      key,
      createdAt: this.now(),
      attempts: 0,
    };
    this.entries.push(entry);
    let dropped = 0;
    while (this.entries.length > this.maxSize) {
      this.entries.shift();
      dropped++;
    }
    this.persist();
    this.notify();
    if (this.isOnline()) this.scheduleFlush(0);
    return { id: entry.id, duplicate: false, dropped };
  }

  /** Register the function that replays requests of `kind`. */
  registerHandler(kind, handler) {
    this.handlers.set(kind, handler);
    if (this.entries.some((e) => e.kind === kind) && this.isOnline()) this.scheduleFlush(0);
    return () => {
      if (this.handlers.get(kind) === handler) this.handlers.delete(kind);
    };
  }

  remove(id) {
    const before = this.entries.length;
    this.entries = this.entries.filter((e) => e.id !== id);
    if (this.entries.length !== before) {
      this.persist();
      this.notify();
    }
  }

  clear() {
    this.cancelTimer();
    this.entries = [];
    this.attempt = 0;
    this.nextRetryAt = null;
    this.lastError = null;
    this.persist();
    this.notify();
  }

  /** Manual retry: reset backoff and flush now. */
  retryNow() {
    this.attempt = 0;
    this.cancelTimer();
    return this.flush();
  }

  /**
   * Replay queued requests in order. Successful ones are removed; on the first
   * failure the rest stay queued and a retry is scheduled with backoff.
   */
  flush() {
    if (this.flushing) return this.flushing;
    this.flushing = this.runFlush().finally(() => {
      this.flushing = null;
      this.notify();
    });
    this.notify();
    return this.flushing;
  }

  async runFlush() {
    this.cancelTimer();
    if (!this.isOnline() || this.entries.length === 0) return { replayed: 0, remaining: this.entries.length };

    this.lastRetryAt = this.now();
    let replayed = 0;
    for (const entry of [...this.entries]) {
      const handler = this.handlers.get(entry.kind);
      if (!handler) continue; // nothing can replay it yet; keep it queued
      try {
        await handler(entry.payload);
        this.remove(entry.id);
        replayed++;
      } catch (error) {
        entry.attempts += 1;
        this.lastError = error && error.message ? error.message : String(error);
        this.persist();
        this.attempt += 1;
        if (this.attempt < this.maxAttempts) {
          this.scheduleFlush(backoffDelay(this.attempt, this.baseDelayMs, this.maxDelayMs));
        } else {
          this.nextRetryAt = null; // give up auto-retrying; manual retry still works
        }
        return { replayed, remaining: this.entries.length };
      }
    }
    this.attempt = 0;
    this.lastError = null;
    this.nextRetryAt = null;
    return { replayed, remaining: this.entries.length };
  }

  getStatus() {
    return {
      count: this.entries.length,
      flushing: Boolean(this.flushing),
      lastRetryAt: this.lastRetryAt,
      nextRetryAt: this.nextRetryAt,
      lastError: this.lastError,
      attempts: this.attempt,
      online: this.isOnline(),
    };
  }

  subscribe(listener) {
    this.listeners.add(listener);
    listener(this.getStatus());
    return () => this.listeners.delete(listener);
  }

  /** Flush automatically when the browser comes back online. */
  attach(target = typeof window !== 'undefined' ? window : null) {
    if (!target || typeof target.addEventListener !== 'function') return () => {};
    const onOnline = () => {
      this.attempt = 0;
      this.scheduleFlush(0);
      this.notify();
    };
    const onOffline = () => {
      this.cancelTimer();
      this.notify();
    };
    target.addEventListener('online', onOnline);
    target.addEventListener('offline', onOffline);
    return () => {
      target.removeEventListener('online', onOnline);
      target.removeEventListener('offline', onOffline);
    };
  }

  // ── Internals ────────────────────────────────────────────────────────────

  scheduleFlush(delayMs) {
    this.cancelTimer();
    this.nextRetryAt = delayMs > 0 ? this.now() + delayMs : null;
    this.timer = this.setTimer(() => {
      this.timer = null;
      this.flush();
    }, delayMs);
  }

  cancelTimer() {
    if (this.timer !== null) {
      this.clearTimer(this.timer);
      this.timer = null;
    }
  }

  notify() {
    const status = this.getStatus();
    for (const listener of this.listeners) listener(status);
  }
}

function defaultStorage() {
  try {
    return typeof window !== 'undefined' && window.localStorage ? window.localStorage : null;
  } catch {
    return null;
  }
}

module.exports = {
  DEFAULT_STORAGE_KEY,
  DEFAULT_MAX_SIZE,
  OfflineRequestQueue,
  backoffDelay,
  dedupeKey,
  stableStringify,
};
