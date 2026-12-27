'use strict';

/**
 * Lightweight stale-while-revalidate cache for read-only API calls (#1597).
 *
 * - `load()` deduplicates concurrent requests for the same key and serves
 *   fresh entries from memory until the TTL expires.
 * - Once an entry is stale, `load()` resolves immediately with the stale data
 *   while a single background request refreshes it; subscribers (e.g.
 *   `useCachedQuery`) are notified when the entry changes.
 * - `invalidate()` drops entries so the next load refetches; the API client
 *   calls it after mutations and simulations.
 */

const DEFAULT_TTL_MS = 30_000;

function createApiCache(options = {}) {
  const ttlMs = options.ttlMs ?? DEFAULT_TTL_MS;
  const now = options.now ?? (() => Date.now());
  const entries = new Map();
  const inflight = new Map();
  const listeners = new Map();

  function peek(key) {
    const entry = entries.get(key);
    return entry ? { ...entry } : undefined;
  }

  function notify(key) {
    const set = listeners.get(key);
    if (!set) return;
    set.forEach((listener) => {
      try {
        listener(peek(key));
      } catch {
        // A broken subscriber must not break the cache or other subscribers.
      }
    });
  }

  function put(key, entry) {
    entries.set(key, entry);
    notify(key);
  }

  function subscribe(key, listener) {
    let set = listeners.get(key);
    if (!set) {
      set = new Set();
      listeners.set(key, set);
    }
    set.add(listener);
    return () => {
      set.delete(listener);
      if (set.size === 0) listeners.delete(key);
    };
  }

  function isFresh(entry, maxAgeMs) {
    return Boolean(
      entry &&
        entry.data !== undefined &&
        entry.error === null &&
        now() - entry.fetchedAt < maxAgeMs,
    );
  }

  function revalidate(key, fetcher) {
    const existingInflight = inflight.get(key);
    if (existingInflight) return existingInflight;

    const existing = entries.get(key);
    if (existing) {
      put(key, { ...existing, revalidating: true });
    } else {
      put(key, { data: undefined, error: null, fetchedAt: 0, revalidating: true });
    }

    const promise = Promise.resolve()
      .then(fetcher)
      .then(
        (data) => {
          inflight.delete(key);
          put(key, { data, error: null, fetchedAt: now(), revalidating: false });
          return data;
        },
        (cause) => {
          inflight.delete(key);
          const previous = entries.get(key);
          const error = cause instanceof Error ? cause : new Error(String(cause));
          put(key, {
            data: previous ? previous.data : undefined,
            error,
            fetchedAt: previous ? previous.fetchedAt : 0,
            revalidating: false,
          });
          // Keep showing stale data when a background refresh fails.
          if (previous && previous.data !== undefined) return previous.data;
          throw cause;
        },
      );

    inflight.set(key, promise);
    return promise;
  }

  function load(key, fetcher, loadOptions = {}) {
    const maxAgeMs = loadOptions.ttlMs ?? ttlMs;
    const entry = entries.get(key);

    if (!loadOptions.force && isFresh(entry, maxAgeMs)) {
      return Promise.resolve(entry.data);
    }

    const pending = revalidate(key, fetcher);

    if (!loadOptions.force && entry && entry.data !== undefined) {
      pending.catch(() => {});
      return Promise.resolve(entry.data);
    }

    return pending;
  }

  function invalidate(key) {
    if (key === undefined) {
      const keys = new Set([...entries.keys(), ...listeners.keys()]);
      entries.clear();
      keys.forEach((k) => notify(k));
      return;
    }
    for (const k of [...entries.keys()]) {
      if (k.startsWith(key)) {
        entries.delete(k);
        notify(k);
      }
    }
  }

  return { peek, subscribe, load, invalidate, invalidateAll: () => invalidate() };
}

const apiCache = createApiCache();

module.exports = { DEFAULT_TTL_MS, createApiCache, apiCache };
