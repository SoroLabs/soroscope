import type {
  SimulationInputs,
  TransactionRecord,
  TransactionStatus,
} from './sorobantypes';

export interface HistoryFilters {
  status: TransactionStatus | 'all';
  contract: string;
  functionName: string;
  dateFrom: string;
  dateTo: string;
  searchQuery: string;
}

export interface HistoryRecordLike extends TransactionRecord {
  contractAddress?: string;
  error?: string;
  errorMessage?: string;
  inputs?: SimulationInputs;
}

export interface ReplaySimulationPayload {
  contractId: string;
  functionName: string;
  inputs: SimulationInputs;
  sourceHash?: string;
  sourceTimestamp?: number;
}

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export declare const SESSION_FILTERS_KEY: string;
export declare const SESSION_REPLAY_KEY: string;
export declare const DEFAULT_HISTORY_FILTERS: Readonly<HistoryFilters>;

export declare function parseDateBoundary(
  value: string | number | undefined | null,
  boundary: 'start' | 'end'
): number | null;

export declare function filterHistoryRecords<T extends HistoryRecordLike>(
  records: T[],
  filters?: Partial<HistoryFilters>
): T[];

export declare function buildReplayPayload(
  tx: HistoryRecordLike | null | undefined
): ReplaySimulationPayload | null;

export declare function loadSessionHistoryFilters(
  storage?: StorageLike | null
): HistoryFilters;

export declare function saveSessionHistoryFilters(
  filters: Partial<HistoryFilters>,
  storage?: StorageLike | null
): boolean;

export declare function clearSessionHistoryFilters(
  storage?: StorageLike | null
): boolean;

export declare function saveReplayPayload(
  payload: ReplaySimulationPayload | null,
  storage?: StorageLike | null
): boolean;

export declare function loadReplayPayload(
  storage?: StorageLike | null
): ReplaySimulationPayload | null;
