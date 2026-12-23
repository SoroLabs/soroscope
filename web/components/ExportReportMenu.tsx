'use client';

/**
 * Download the current analysis as JSON, Markdown or SARIF (#1583).
 *
 * Files are named `soroscope-report-<contract>-<function>-<timestamp>.<ext>`;
 * the shared schema is documented in docs/ANALYSIS_REPORT_SCHEMA.md.
 */

import React, { useId, useState } from 'react';
import { Download } from 'lucide-react';
import { exportAnalysisReport } from '../lib/exportReport';
import { REPORT_FORMATS, type AnalysisReportMetadata, type ReportFormat } from '../lib/reportFormats';
import type { InvocationResult } from '../lib/sorobantypes';

export interface ExportReportMenuProps {
  result: InvocationResult;
  metadata?: AnalysisReportMetadata;
  findings?: Array<Record<string, unknown>>;
}

const FORMAT_ORDER: ReportFormat[] = ['json', 'markdown', 'sarif'];

export function ExportReportMenu({ result, metadata, findings }: ExportReportMenuProps) {
  const selectId = useId();
  const [format, setFormat] = useState<ReportFormat>('json');
  const [status, setStatus] = useState<string | null>(null);

  const handleExport = () => {
    try {
      const { filename } = exportAnalysisReport(
        result,
        format,
        { toolVersion: process.env.NEXT_PUBLIC_APP_VERSION, ...metadata },
        findings,
      );
      setStatus(`Downloaded ${filename}`);
    } catch (error) {
      setStatus(`Export failed: ${error instanceof Error ? error.message : String(error)}`);
    }
  };

  return (
    <div className="mt-4 flex flex-wrap items-center gap-2">
      <label htmlFor={selectId} className="text-xs text-slate-400">
        Format
      </label>
      <select
        id={selectId}
        value={format}
        onChange={(e) => setFormat(e.target.value as ReportFormat)}
        className="rounded border border-slate-700 bg-slate-950 px-2 py-1.5 text-xs text-slate-200 focus:outline-none focus:ring-2 focus:ring-cyan-500/50"
      >
        {FORMAT_ORDER.map((id) => (
          <option key={id} value={id}>
            {REPORT_FORMATS[id].label} (.{REPORT_FORMATS[id].extension})
          </option>
        ))}
      </select>
      <button
        type="button"
        onClick={handleExport}
        className="flex items-center gap-1.5 rounded bg-cyan-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-cyan-500"
      >
        <Download className="h-3.5 w-3.5" aria-hidden="true" />
        Export Report
      </button>
      <span role="status" aria-live="polite" className="text-xs text-slate-500">
        {status}
      </span>
    </div>
  );
}

export default ExportReportMenu;
