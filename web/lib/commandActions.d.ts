import type { SearchCommand } from './searchCommands';

export interface ActionCommand extends SearchCommand {
  /** 'explorer' actions are only offered on the explorer page. */
  scope?: 'explorer';
}

export interface RecentStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export declare const ACTION_COMMANDS: ActionCommand[];
export declare const MAX_RECENT_COMMANDS: number;
export declare const NETWORK_OPTIONS: Array<{ id: string; label: string }>;
export declare const RECENT_COMMANDS_STORAGE_KEY: string;

export declare function availableActions(pathname: string | undefined): ActionCommand[];

export declare function loadRecentCommandIds(storage: RecentStorage | null | undefined): string[];
export declare function recordRecentCommand(storage: RecentStorage | null | undefined, id: string): string[];
export declare function clearRecentCommands(storage: RecentStorage | null | undefined): void;

export declare function buildPaletteResults(
  commands: SearchCommand[],
  query: string,
  recentIds?: string[],
  options?: { limit?: number },
): SearchCommand[];

export declare function dispatchCommand(
  command: SearchCommand | null | undefined,
  handlers?: {
    navigate?: (href: string) => void;
    switchNetwork?: (networkId: string) => void;
    toggleTheme?: () => void;
    emit?: (action: string, payload?: Record<string, unknown>) => void;
  },
): 'navigated' | 'handled' | 'emitted' | 'ignored';
