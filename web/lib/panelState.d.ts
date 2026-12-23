export type PanelState = 'loading' | 'error' | 'empty' | 'ready';

export interface PanelEmptyAction {
  id: string;
  label: string;
}

export interface PanelEmptyCopy {
  title: string;
  description: string;
  actions: readonly PanelEmptyAction[];
}

export declare function resolvePanelState(input?: {
  loading?: boolean;
  error?: unknown;
  isEmpty?: boolean;
}): PanelState;

export declare function panelErrorMessage(error: unknown, fallback?: string): string;

export declare const PANEL_EMPTY_STATES: Readonly<{
  explorer: PanelEmptyCopy;
  gasGolfing: PanelEmptyCopy;
}>;

export declare const PANEL_MIN_HEIGHTS: Readonly<{
  explorer: number;
  gasGolfing: number;
}>;
