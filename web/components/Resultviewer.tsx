import { Suspense, useMemo, useState } from 'react';
import type { InvocationResult } from '../lib/sorobantypes';
import { exportReport } from '../lib/exportReport';
import { formatAmount, stringifyResult } from '../lib/bigIntFormat';

import { buildShareUrl, isValidSimulationId } from '../lib/shareLinks';
import { compareSimulationResults } from '../lib/resultDiff';

import { CallGraphVisualizer } from './CallGraphVisualizer';
import { CallGraphVisualizerSkeleton } from './CallGraphVisualizerSkeleton';
import { CopyButton } from './CopyButton';
import { JsonTreeViewer } from './JsonTreeViewer';
import { NetworkComparisonView } from './NetworkComparisonView';

interface ResultViewerProps {
  result: InvocationResult | null;
  contractId?: string;
  /** Optional previous simulation results available as comparison baselines. */
  baselineResults?: InvocationResult[];
}

export function ResultViewer({ result, contractId, baselineResults = [] }: ResultViewerProps) {
  const [exportFormat, setExportFormat] = useState<'pdf' | 'csv' | 'both'>('pdf');
  const [exporting, setExporting] = useState(false);
  const [compareNetworks, setCompareNetworks] = useState(false);
  const [compareMode, setCompareMode] = useState(false);
  const [selectedBaselineId, setSelectedBaselineId] = useState<string>('');
  const [customBaselineInput, setCustomBaselineInput] = useState<string>('');
  const [diffFormat, setDiffFormat] = useState<'auto' | 'json' | 'xdr'>('auto');

  const candidateBaselines = useMemo(
    () => baselineResults.filter((r) => !result || r.id !== result.id),
    [baselineResults, result],
  );

  const selectedBaseline = useMemo(
    () => candidateBaselines.find((r) => r.id === selectedBaselineId) ?? null,
    [candidateBaselines, selectedBaselineId],
  );

  const comparison = useMemo(() => {
    if (!compareMode || !result) return null;
    const currentPayload = result.result ?? result.error ?? null;
    const baselinePayload = selectedBaseline
      ? (selectedBaseline.result ?? selectedBaseline.error ?? null)
      : customBaselineInput.trim()
        ? customBaselineInput
        : null;
    if (baselinePayload === null) return null;
    return compareSimulationResults(baselinePayload, currentPayload, { mode: diffFormat });
  }, [compareMode, result, selectedBaseline, customBaselineInput, diffFormat]);

  // Share links need a server-persisted simulation id (#1286).
  const shareUrl =
    result?.simulationId && isValidSimulationId(result.simulationId)
      ? buildShareUrl(result.simulationId, process.env.NEXT_PUBLIC_SHARE_BASE_URL)
      : null;
  // Comparing re-runs the call by contract id, so it needs one (#1282).
  const canCompare = Boolean(result?.success && contractId);

  const handleExport = (format: 'pdf' | 'csv' | 'both' = exportFormat) => {
    if (!result) return;
    setExporting(true);
    try {
      exportReport(result, format, {
        contractId,
        functionName: result.functionName,
      });
    } catch (err) {
      console.error('Failed to export report:', err);
    } finally {
      setExporting(false);
    }
  };

  const downloadSnapshot = () => {
    if (!result?.stateSnapshot) return;
    const blob = new Blob([JSON.stringify(result.stateSnapshot, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `soroscope-snapshot-${result.functionName}-${Date.now()}.json`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  if (!result) {
    return (
      <div
        style={{
          padding: '24px',
          backgroundColor: 'var(--bg-elevated)',
          borderRadius: '8px',
          textAlign: 'center',
          color: 'var(--text-secondary)',
          border: '1px solid #30363d',
        }}
      >
        <p>No results yet. Execute a contract function to see results here.</p>
      </div>
    );
  }

  return (
    <div
      style={{
        padding: '24px',
        backgroundColor: 'var(--bg-elevated)',
        borderRadius: '8px',
        borderLeft: `4px solid ${result.success ? '#00d9ff' : '#fb8500'}`,
        border: `1px solid #30363d`,
      }}
    >
      <div style={{ marginBottom: '16px', display: 'flex', flexWrap: 'wrap', gap: '12px', justifyContent: 'space-between', alignItems: 'center' }}>
        <div>
          <h3
            style={{
              margin: '0 0 4px 0',
              color: result.success ? '#00d9ff' : '#fb8500',
              fontSize: '16px',
              fontWeight: '600',
            }}
          >
            {result.success ? '✓ Success' : '✗ Error'}
          </h3>
          <p style={{ margin: '0', color: 'var(--text-secondary)', fontSize: '12px' }}>
            {new Date(result.timestamp).toLocaleString()}
          </p>
        </div>
        
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
          {/* Export Report Group */}
          <div style={{ display: 'inline-flex', borderRadius: '6px', overflow: 'hidden', border: '1px solid #374151' }}>
            <button
              id="export-report-button"
              onClick={() => handleExport(exportFormat)}
              disabled={exporting}
              style={{
                padding: '6px 12px',
                backgroundColor: '#0284c7',
                color: '#ffffff',
                border: 'none',
                fontSize: '12px',
                fontWeight: '500',
                cursor: exporting ? 'wait' : 'pointer',
                transition: 'background-color 0.2s',
                display: 'flex',
                alignItems: 'center',
                gap: '6px',
              }}
              onMouseOver={(e) => (e.currentTarget.style.backgroundColor = '#0369a1')}
              onMouseOut={(e) => (e.currentTarget.style.backgroundColor = '#0284c7')}
              title={`Export profiling summary report as ${exportFormat.toUpperCase()}`}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
                <polyline points="7 10 12 15 17 10" />
                <line x1="12" y1="15" x2="12" y2="3" />
              </svg>
              {exporting ? 'Exporting...' : 'Export Report'}
            </button>
            <select
              value={exportFormat}
              onChange={(e) => setExportFormat(e.target.value as 'pdf' | 'csv' | 'both')}
              aria-label="Export format"
              style={{
                backgroundColor: '#1f2937',
                color: '#f3f4f6',
                border: 'none',
                borderLeft: '1px solid #374151',
                padding: '6px 8px',
                fontSize: '11px',
                cursor: 'pointer',
                outline: 'none',
              }}
            >
              <option value="pdf">PDF</option>
              <option value="csv">CSV</option>
              <option value="both">Both (PDF & CSV)</option>
            </select>
          </div>

          <button
            type="button"
            onClick={() => setCompareMode((on) => !on)}
            aria-pressed={compareMode}
            title="Compare this result against a baseline JSON or XDR payload"
            style={{
              padding: '6px 12px',
              backgroundColor: compareMode ? 'rgba(0, 217, 255, 0.12)' : '#1f2937',
              color: compareMode ? '#00d9ff' : '#f3f4f6',
              borderRadius: '6px',
              border: `1px solid ${compareMode ? '#00d9ff' : '#374151'}`,
              fontSize: '12px',
              cursor: 'pointer',
            }}
          >
            {compareMode ? 'Hide Diff' : 'Compare Results'}
          </button>

          {canCompare && (
            <button
              type="button"
              onClick={() => setCompareNetworks((on) => !on)}
              aria-pressed={compareNetworks}
              title="Run this simulation on Testnet and Futurenet side by side"
              style={{
                padding: '6px 12px',
                backgroundColor: compareNetworks ? 'rgba(0, 217, 255, 0.12)' : '#1f2937',
                color: compareNetworks ? '#00d9ff' : '#f3f4f6',
                borderRadius: '6px',
                border: `1px solid ${compareNetworks ? '#00d9ff' : '#374151'}`,
                fontSize: '12px',
                cursor: 'pointer',
              }}
            >
              {compareNetworks ? 'Comparing networks' : 'Compare networks'}
            </button>
          )}

          {shareUrl && (
            <CopyButton
              text={shareUrl}
              label="Share"
              copiedLabel="Link copied!"
              variant="outline"
              tooltipPosition="bottom"
            />
          )}

          {result.stateSnapshot && (
            <button
              onClick={downloadSnapshot}
              style={{
                padding: '6px 12px',
                backgroundColor: '#1f2937',
                color: '#f3f4f6',
                borderRadius: '6px',
                border: '1px solid #374151',
                fontSize: '12px',
                cursor: 'pointer',
                transition: 'background-color 0.2s',
              }}
              onMouseOver={(e) => (e.currentTarget.style.backgroundColor = '#374151')}
              onMouseOut={(e) => (e.currentTarget.style.backgroundColor = '#1f2937')}
            >
              Snapshot JSON
            </button>
          )}
        </div>
      </div>

      {result.error ? (
        <div
          style={{
            backgroundColor: 'var(--bg-elevated)',
            padding: '16px',
            borderRadius: '6px',
            marginBottom: '12px',
            fontSize: '13px',
            border: '1px solid #fb8500',
          }}
        >
          <div style={{ marginBottom: '12px' }}>
            <div style={{ color: '#fb8500', fontWeight: '600', marginBottom: '8px', display: 'flex', alignItems: 'center', gap: '8px' }}>
              Error Details
              {result.errorType && (
                <span
                  style={{
                    fontSize: '11px',
                    backgroundColor: '#2d1810',
                    color: '#f0883e',
                    padding: '2px 8px',
                    borderRadius: '3px',
                    border: '1px solid #fb8500',
                    fontFamily: 'monospace',
                    fontWeight: 'normal',
                  }}
                >
                  {result.errorType}
                </span>
              )}
            </div>
            <div
              style={{
                backgroundColor: '#1a1f26',
                padding: '12px',
                borderRadius: '4px',
                color: '#f0883e',
                fontFamily: 'monospace',
                whiteSpace: 'pre-wrap',
                wordBreak: 'break-word',
                border: '1px solid #30363d',
              }}
            >
              {result.error}
            </div>
          </div>
          <div style={{ fontSize: '12px', color: 'var(--text-secondary)', lineHeight: 1.6 }}>
            {result.errorType === 'NETWORK_ERROR' ? (
              <>
                ⚠️ The analyzer backend isn’t responding — it may have crashed or isn’t running.
                <br />
                Start it with <code style={{ color: '#00d9ff' }}>cargo run</code> (expected at{' '}
                <code style={{ color: '#00d9ff' }}>localhost:8080</code>), then retry.
              </>
            ) : result.errorType === 'PARSE_ERROR' ? (
              <>
                ⚠️ The backend returned a malformed response — it may have crashed mid-analysis.
                Check the analyzer logs, then retry.
              </>
            ) : result.errorType === 'INTERNAL_SERVER_ERROR' ? (
              <>💡 The analyzer hit an internal error during simulation. Check the analyzer logs for the panic trace.</>
            ) : (
              <>💡 Tip: Check if the backend is running and all parameters are correct.</>
            )}
          </div>
        </div>
      ) : (
        result.result && (
          <div
            style={{
              backgroundColor: 'var(--bg-elevated)',
              padding: '12px',
              borderRadius: '6px',
              marginBottom: '12px',
              fontSize: '13px',
              fontFamily: 'monospace',
              whiteSpace: 'pre-wrap',
              wordBreak: 'break-all',
              color: '#58a6ff',
              border: '1px solid #30363d',
              maxHeight: '200px',
              overflow: 'auto',
            }}
          >
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '8px' }}>
              <strong style={{ color: 'var(--text-secondary)' }}>Result:</strong>
              <CopyButton text={stringifyResult(result.result)} label="Copy Result" tooltipPosition="left" />
            </div>
            {stringifyResult(result.result)}
          </div>
        )
      )}

      {compareMode && (
        <div className="mb-4 rounded-md border border-[#30363d] bg-[#161b22] p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h4 className="text-xs font-semibold uppercase tracking-wide text-[#c9d1d9]">
              Result Diff Viewer (XDR / JSON)
            </h4>
            <div className="flex flex-wrap items-center gap-2">
              {candidateBaselines.length > 0 && (
                <select
                  aria-label="Select baseline result"
                  value={selectedBaselineId}
                  onChange={(e) => setSelectedBaselineId(e.target.value)}
                  className="rounded border border-[#30363d] bg-[#0d1117] px-2 py-1 text-xs text-[#c9d1d9]"
                >
                  <option value="">Custom baseline input...</option>
                  {candidateBaselines.map((run) => (
                    <option key={run.id} value={run.id}>
                      {run.functionName} ({new Date(run.timestamp).toLocaleTimeString()})
                    </option>
                  ))}
                </select>
              )}
              <select
                aria-label="Diff format"
                value={diffFormat}
                onChange={(e) => setDiffFormat(e.target.value as 'auto' | 'json' | 'xdr')}
                className="rounded border border-[#30363d] bg-[#0d1117] px-2 py-1 text-xs text-[#c9d1d9]"
              >
                <option value="auto">Auto-detect</option>
                <option value="json">JSON Structural</option>
                <option value="xdr">XDR / Hex Text</option>
              </select>
            </div>
          </div>

          {!selectedBaseline && (
            <textarea
              value={customBaselineInput}
              onChange={(e) => setCustomBaselineInput(e.target.value)}
              placeholder="Paste baseline JSON or XDR/hex string to compare against the current result..."
              aria-label="Baseline result payload"
              rows={3}
              className="w-full rounded border border-[#30363d] bg-[#0d1117] p-2 font-mono text-xs text-[#c9d1d9] placeholder:text-[#6e7681] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
            />
          )}

          {comparison ? (
            <div className="space-y-2">
              <div className="flex flex-wrap items-center gap-2 text-xs font-mono">
                <span className="rounded border border-emerald-700 bg-emerald-950/60 px-2 py-0.5 text-emerald-300">
                  +{comparison.summary.added} added
                </span>
                <span className="rounded border border-red-700 bg-red-950/60 px-2 py-0.5 text-red-300">
                  -{comparison.summary.removed} removed
                </span>
                <span className="rounded border border-amber-700 bg-amber-950/60 px-2 py-0.5 text-amber-300">
                  ~{comparison.summary.changed} changed
                </span>
                <span className="text-[#8b949e]">
                  ({comparison.format.toUpperCase()} diff)
                </span>
              </div>

              {comparison.format === 'json' ? (
                <JsonTreeViewer
                  entries={comparison.entries}
                  truncated={comparison.truncated}
                />
              ) : (
                <div className="max-h-80 overflow-auto rounded-md border border-[#30363d] bg-[#0d1117] font-mono text-xs divide-y divide-[#21262d]">
                  {comparison.lines.map((line) => (
                    <div
                      key={line.index}
                      className={`px-3 py-1.5 break-all ${
                        line.kind === 'added'
                          ? 'bg-emerald-950/40 text-emerald-200 border-l-2 border-emerald-400'
                          : line.kind === 'removed'
                            ? 'bg-red-950/40 text-red-200 border-l-2 border-red-400'
                            : line.kind === 'changed'
                              ? 'bg-amber-950/40 text-amber-200 border-l-2 border-amber-400'
                              : 'text-[#8b949e]'
                      }`}
                    >
                      <span className="mr-2 inline-block w-8 select-none text-[#6e7681]">
                        #{line.index + 1}
                      </span>
                      {line.kind === 'changed' ? (
                        <div className="inline-flex flex-col">
                          <span className="text-red-300">- {line.before}</span>
                          <span className="text-emerald-300">+ {line.after}</span>
                        </div>
                      ) : line.kind === 'removed' ? (
                        <span>- {line.before}</span>
                      ) : line.kind === 'added' ? (
                        <span>+ {line.after}</span>
                      ) : (
                        <span>= {line.after}</span>
                      )}
                    </div>
                  ))}
                  {comparison.truncated && (
                    <div className="px-3 py-2 text-[11px] text-[#8b949e]">
                      Large XDR/hex payload truncated to keep UI responsive.
                    </div>
                  )}
                </div>
              )}
            </div>
          ) : (
            <p className="text-xs text-[#8b949e]">
              Select a baseline run or paste a baseline JSON/XDR payload above to view the diff.
            </p>
          )}
        </div>
      )}

      {canCompare && compareNetworks && contractId && (
        <NetworkComparisonView
          contractId={contractId}
          functionName={result.functionName}
          args={Object.values(result.inputs ?? {}).map((value) => formatAmount(value))}
          runKey={result.id}
        />
      )}

      {(result.callGraph || result.callGraphMermaid) && (
        <Suspense fallback={<CallGraphVisualizerSkeleton />}>
          <CallGraphVisualizer
            callGraph={result.callGraph}
            mermaidDefinition={result.callGraphMermaid}
            graphKey={result.id}
          />
        </Suspense>
      )}
    </div>
  );
}
