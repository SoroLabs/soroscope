export type DiffKind = 'added' | 'removed' | 'changed' | 'unchanged';

export interface DiffSummary {
  added: number;
  removed: number;
  changed: number;
  unchanged: number;
}

export interface JsonDiffEntry {
  path: string;
  kind: DiffKind;
  before: unknown;
  after: unknown;
}

export interface JsonDiffResult {
  entries: JsonDiffEntry[];
  summary: DiffSummary;
  truncated: boolean;
}

export interface TextDiffLine {
  index: number;
  kind: DiffKind;
  before?: string;
  after?: string;
}

export interface TextDiffResult {
  lines: TextDiffLine[];
  summary: DiffSummary;
  truncated: boolean;
}

export interface DiffOptions {
  maxEntries?: number;
  maxDepth?: number;
  chunkSize?: number;
  mode?: 'auto' | 'json' | 'xdr';
}

export type SimulationComparisonResult =
  | ({ format: 'json' } & JsonDiffResult)
  | ({ format: 'xdr' } & TextDiffResult);

export declare const DEFAULT_MAX_ENTRIES: number;
export declare const DEFAULT_MAX_DEPTH: number;
export declare const DEFAULT_CHUNK_SIZE: number;

export declare function detectPayloadFormat(value: unknown): 'json' | 'xdr';

export declare function diffJsonValues(
  baseline: unknown,
  current: unknown,
  options?: DiffOptions
): JsonDiffResult;

export declare function diffTextLines(
  baselineText: string,
  currentText: string,
  options?: DiffOptions
): TextDiffResult;

export declare function compareSimulationResults(
  baseline: unknown,
  current: unknown,
  options?: DiffOptions
): SimulationComparisonResult;
