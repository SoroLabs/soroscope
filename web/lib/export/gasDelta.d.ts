import type { SorobanResources } from '../sorobantypes';

export type DeltaStatus = 'regression' | 'improvement' | 'unchanged';

export interface GasBaselineRun extends SorobanResources {
  id: string;
  label: string;
  cost_stroops?: number;
  timestamp?: number;
}

export interface GasMetricInput extends SorobanResources {
  cost_stroops?: number;
}

export interface MetricDelta {
  current: number;
  baseline: number;
  absoluteDelta: number;
  percentDelta: number | null;
  status: DeltaStatus;
  formattedAbsolute: string;
  formattedPercent: string;
}

export interface NamedMetricDelta extends MetricDelta {
  key: keyof SorobanResources;
  label: string;
  unit: string;
}

export interface GasDeltaSummary {
  regressions: number;
  improvements: number;
  unchanged: number;
}

export interface GasDeltaReport {
  baselineLabel: string;
  metrics: NamedMetricDelta[];
  costDelta: MetricDelta | null;
  summary: GasDeltaSummary;
}

export interface GasDeltaExportOptions {
  runLabel?: string;
  exportedAt?: string;
}

export interface GasDeltaExportPayload {
  exportedAt: string;
  runLabel: string;
  baseline: {
    id: string | null;
    label: string;
    timestamp: number | null;
  } | null;
  current: GasMetricInput;
  deltas: GasDeltaReport | null;
}

export declare const GAS_METRIC_DEFINITIONS: ReadonlyArray<{
  key: keyof SorobanResources;
  label: string;
  unit: string;
}>;

export declare function calculateMetricDelta(
  current: number,
  baseline: number
): MetricDelta;

export declare function calculateGasDeltas(
  current: GasMetricInput,
  baseline: Partial<GasBaselineRun> | null | undefined
): GasDeltaReport | null;

export declare function formatGasDeltaCsv(
  current: GasMetricInput,
  baseline?: Partial<GasBaselineRun> | null,
  options?: GasDeltaExportOptions
): string;

export declare function buildGasDeltaExportPayload(
  current: GasMetricInput,
  baseline?: Partial<GasBaselineRun> | null,
  options?: GasDeltaExportOptions
): GasDeltaExportPayload;
