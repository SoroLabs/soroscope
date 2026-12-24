import type { jsPDF } from 'jspdf';
import type { InvocationResult } from './sorobantypes';
import type { DeltaStatus, GasBaselineRun } from './export/gasDelta';

export interface ExportReportMetadata {
  contractId?: string;
  functionName?: string;
  timestamp?: number | string | Date;
  signature?: string;
  network?: string;
  wasmHash?: string;
  protocolVersion?: number;
  signerAddress?: string;
  baseline?: Partial<GasBaselineRun>;
}

export interface GasMetricRow {
  metric: string;
  value: number | string;
  unit: string;
  testnetAverage?: number | string;
  difference?: string;
  baselineValue?: number | string;
  baselineDeltaAbsolute?: string;
  baselineDeltaPercent?: string;
  baselineStatus?: DeltaStatus;
}

export declare function generateReportSignature(
  result: InvocationResult,
  metadata?: ExportReportMetadata
): string;

export declare function extractGasBreakdownRows(
  result: InvocationResult,
  baseline?: Partial<GasBaselineRun>
): GasMetricRow[];

export declare function generateCsvReport(
  result: InvocationResult,
  metadata?: ExportReportMetadata
): string;

export declare function generatePdfReport(
  result: InvocationResult,
  metadata?: ExportReportMetadata
): jsPDF;

export declare function downloadBlob(blob: Blob, filename: string): void;

export declare function exportReportToPdf(
  result: InvocationResult,
  metadata?: ExportReportMetadata,
  filename?: string
): jsPDF;

export declare function exportReportToCsv(
  result: InvocationResult,
  metadata?: ExportReportMetadata,
  filename?: string
): string;

export declare function exportReport(
  result: InvocationResult,
  format?: 'pdf' | 'csv' | 'both',
  metadata?: ExportReportMetadata
): { pdf?: jsPDF; csv?: string };

/** JSON, Markdown or SARIF export of the versioned analysis report (#1583). */
export declare function exportAnalysisReport(
  result: InvocationResult,
  format: import('./reportFormats').ReportFormat,
  metadata?: import('./reportFormats').AnalysisReportMetadata,
  findings?: Array<Record<string, unknown>>
): { content: string; filename: string };
