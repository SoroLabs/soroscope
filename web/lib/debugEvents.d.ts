export type DebugEventType = 'request' | 'response' | 'error' | 'ws' | string;

export interface DebugEventInput {
  type: DebugEventType;
  [key: string]: unknown;
}

export interface DebugEvent extends DebugEventInput {
  id: number;
  /** ISO timestamp. */
  time: string;
}

export interface DebugEventLog {
  record(event: DebugEventInput): DebugEvent;
  list(): DebugEvent[];
  clear(): void;
  subscribe(listener: (events: DebugEvent[]) => void): () => void;
  readonly capacity: number;
}

export interface DebugStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export declare const DEBUG_EVENT_CAPACITY: number;
export declare const DEBUG_PANEL_STORAGE_KEY: string;
export declare const REDACTED: string;

export declare function createDebugEventLog(options?: { capacity?: number; now?: () => number }): DebugEventLog;
export declare const debugEventLog: DebugEventLog;
export declare function recordDebugEvent(event: DebugEventInput): DebugEvent | null;
export declare function exportDebugEvents(events: DebugEvent[], meta?: Record<string, unknown>): string;
export declare function redact<T>(value: T, depth?: number): unknown;
export declare function redactString(value: string): string;
export declare function debugPanelEnv(): { NEXT_PUBLIC_DEBUG_PANEL?: string; NODE_ENV?: string };
export declare function isDebugPanelAllowed(env?: { NEXT_PUBLIC_DEBUG_PANEL?: string; NODE_ENV?: string }): boolean;
export declare function isDebugPanelOptedIn(storage: DebugStorage | null | undefined, search?: string): boolean;
export declare function setDebugPanelOptIn(storage: DebugStorage | null | undefined, enabled: boolean): void;
