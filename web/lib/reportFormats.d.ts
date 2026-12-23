import type { InvocationResult } from './sorobantypes';

export type ReportFormat = 'json' | 'markdown' | 'sarif';
export type FindingSeverity = 'high' | 'medium' | 'low' | 'info';

/** Version 1 of the analysis report schema (docs/ANALYSIS_REPORT_SCHEMA.md). */
export interface AnalysisReport {
  schema: 'soroscope.analysis-report';
  schemaVersion: string;
  generatedAt: string;
  tool: { name: string; version: string };
  contract: {
    id: string | null;
    network: string | null;
    wasmHash: string | null;
    protocolVersion: number | null;
  };
  simulation: {
    functionName: string | null;
    inputs: unknown;
    success: boolean;
    timestamp: string | null;
    simulationId: string | null;
    error: string | null;
    errorType: string | null;
    signature: string | null;
  };
  costs: {
    cpuInstructions: number | null;
    ramBytes: number | null;
    ledgerReadBytes: number | null;
    ledgerWriteBytes: number | null;
    transactionSizeBytes: number | null;
    costStroops: number | null;
  };
  findings: AnalysisFinding[];
}

export interface AnalysisFinding {
  id: string;
  ruleId: string;
  category: string;
  severity: FindingSeverity;
  title: string;
  description: string | null;
  recommendation: string | null;
  location: string | null;
  gasSavedEstimate: number | null;
}

export interface AnalysisReportMetadata {
  contractId?: string;
  network?: string;
  wasmHash?: string;
  protocolVersion?: number;
  signature?: string;
  toolVersion?: string;
  generatedAt?: string | number | Date;
}

export declare const REPORT_FORMATS: Readonly<Record<ReportFormat, { extension: string; mimeType: string; label: string }>>;
export declare const REPORT_SCHEMA_ID: 'soroscope.analysis-report';
export declare const REPORT_SCHEMA_VERSION: string;
export declare const SARIF_SCHEMA_URI: string;

export declare function buildAnalysisReport(
  result: InvocationResult,
  metadata?: AnalysisReportMetadata,
  findings?: Array<Record<string, unknown>>,
): AnalysisReport;
export declare function normalizeFindings(findings: Array<Record<string, unknown>> | undefined): AnalysisFinding[];
export declare function generateJsonReport(report: AnalysisReport): string;
export declare function generateMarkdownReport(report: AnalysisReport): string;
export declare function generateSarifReport(report: AnalysisReport): string;
export declare function buildReportFilename(report: AnalysisReport, format: ReportFormat): string;
export declare function renderReport(
  report: AnalysisReport,
  format: ReportFormat,
): { content: string; filename: string; mimeType: string };
