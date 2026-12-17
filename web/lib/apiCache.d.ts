export declare const DEFAULT_TTL_MS: number;

export interface ApiCacheEntry<T = unknown> {
  data: T | undefined;
  error: Error | null;
  fetchedAt: number;
  revalidating: boolean;
}

export interface ApiCacheLoadOptions {
  ttlMs?: number;
  force?: boolean;
}

export interface ApiCache {
  peek<T = unknown>(key: string): ApiCacheEntry<T> | undefined;
  subscribe(
    key: string,
    listener: (entry: ApiCacheEntry<unknown> | undefined) => void,
  ): () => void;
  load<T>(key: string, fetcher: () => Promise<T>, options?: ApiCacheLoadOptions): Promise<T>;
  invalidate(key?: string): void;
  invalidateAll(): void;
}

export declare function createApiCache(options?: {
  ttlMs?: number;
  now?: () => number;
}): ApiCache;

export declare const apiCache: ApiCache;
