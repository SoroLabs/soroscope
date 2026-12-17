'use client';

import { useCallback, useEffect, useReducer, useRef } from 'react';
import { apiCache } from '../lib/apiCache';

export interface CachedQueryOptions {
  /** How long a cached response is considered fresh. Defaults to 30s. */
  ttlMs?: number;
}

export interface CachedQueryResult<T> {
  data: T | undefined;
  error: Error | null;
  /** True only while there is no cached data to show yet. */
  isLoading: boolean;
  /** True while stale data is shown and a background refresh is in flight. */
  isValidating: boolean;
  /** Force a network refresh that bypasses the TTL. */
  refresh: () => Promise<T | undefined>;
  /** Drop this key from the cache and refetch. */
  invalidate: () => Promise<T | undefined>;
}

/**
 * React binding for the shared SWR cache (#1597). Pass `null` as the key to
 * stay idle. Re-mounting a component with the same key reuses cached data
 * instead of firing a duplicate request.
 */
export function useCachedQuery<T>(
  key: string | null,
  fetcher: () => Promise<T>,
  options: CachedQueryOptions = {},
): CachedQueryResult<T> {
  const [, forceRender] = useReducer((n: number) => n + 1, 0);
  const fetcherRef = useRef(fetcher);
  fetcherRef.current = fetcher;
  const { ttlMs } = options;

  useEffect(() => {
    if (!key) return;
    const unsubscribe = apiCache.subscribe(key, () => forceRender());
    void apiCache.load(key, () => fetcherRef.current(), { ttlMs }).catch(() => {});
    return unsubscribe;
  }, [key, ttlMs]);

  const refresh = useCallback(() => {
    if (!key) return Promise.resolve(undefined);
    return apiCache
      .load(key, () => fetcherRef.current(), { ttlMs, force: true })
      .catch(() => undefined);
  }, [key, ttlMs]);

  const invalidate = useCallback(() => {
    if (!key) return Promise.resolve(undefined);
    apiCache.invalidate(key);
    return apiCache
      .load(key, () => fetcherRef.current(), { ttlMs })
      .catch(() => undefined);
  }, [key, ttlMs]);

  const entry = key ? apiCache.peek<T>(key) : undefined;

  return {
    data: entry?.data,
    error: entry?.error ?? null,
    isLoading: Boolean(key) && entry?.data === undefined && !entry?.error,
    isValidating: Boolean(entry?.revalidating),
    refresh,
    invalidate,
  };
}
