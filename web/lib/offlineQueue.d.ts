export declare const DEFAULT_STORAGE_KEY: string;
export declare const DEFAULT_MAX_SIZE: number;

export interface OfflineQueueStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface OfflineQueueOptions {
  storage?: OfflineQueueStorage | null;
  storageKey?: string;
  maxSize?: number;
  baseDelayMs?: number;
  maxDelayMs?: number;
  maxAttempts?: number;
  now?: () => number;
  isOnline?: () => boolean;
  setTimeout?: (fn: () => void, ms: number) => unknown;
  clearTimeout?: (handle: unknown) => void;
}

export interface OfflineQueueEntry {
  id: string;
  kind: string;
  payload: unknown;
  key: string;
  createdAt: number;
  attempts: number;
}

export interface OfflineQueueStatus {
  count: number;
  flushing: boolean;
  lastRetryAt: number | null;
  nextRetryAt: number | null;
  lastError: string | null;
  attempts: number;
  online: boolean;
}

export declare class OfflineRequestQueue {
  constructor(options?: OfflineQueueOptions);
  entries: OfflineQueueEntry[];
  enqueue(kind: string, payload?: unknown): { id: string; duplicate: boolean; dropped: number };
  registerHandler<T = unknown>(kind: string, handler: (payload: T) => Promise<unknown> | unknown): () => void;
  remove(id: string): void;
  clear(): void;
  retryNow(): Promise<{ replayed: number; remaining: number }>;
  flush(): Promise<{ replayed: number; remaining: number }>;
  getStatus(): OfflineQueueStatus;
  subscribe(listener: (status: OfflineQueueStatus) => void): () => void;
  attach(target?: Pick<Window, 'addEventListener' | 'removeEventListener'> | null): () => void;
}

export declare function backoffDelay(attempt: number, baseDelayMs?: number, maxDelayMs?: number): number;
export declare function dedupeKey(kind: string, payload: unknown): string;
export declare function stableStringify(value: unknown): string;
