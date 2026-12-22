export declare const PERMALINK_VERSION: number;
export declare const PERMALINK_QUERY_PARAM: 'state';
export declare const MAX_ENCODED_LENGTH: number;
export declare const MAX_ARGS: number;
export declare const MAX_ARG_KEY_LENGTH: number;
export declare const MAX_ARG_VALUE_LENGTH: number;
export declare const MAX_FIELD_LENGTH: number;
export declare const KNOWN_NETWORKS: ReadonlySet<string>;
export declare const KNOWN_VIEW_TABS: ReadonlySet<string>;

export interface PermalinkState {
  version: number;
  network: string;
  contractId: string;
  fnName: string;
  args: Record<string, string>;
  viewTab: string;
}

export type PermalinkStateInput = Partial<PermalinkState> & {
  args?: Record<string, unknown>;
};

export declare function defaultPermalinkState(): PermalinkState;
export declare function encodePermalinkState(state: PermalinkStateInput): string;
export declare function decodePermalinkState(encoded: unknown): PermalinkState | null;
export declare function buildPermalinkUrl(state: PermalinkStateInput, baseUrl?: string): string;
export declare function readPermalinkFromSearch(search: string): PermalinkState | null;
