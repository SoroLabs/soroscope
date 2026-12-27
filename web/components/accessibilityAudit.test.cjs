// accessibilityAudit.test.cjs — unit tests verifying WCAG 2.1 AA accessibility compliance
// Runs with: node --test ./components/accessibilityAudit.test.cjs

'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Helper functions for WCAG 2.1 contrast calculations
function hexToRgb(hex) {
  const clean = hex.replace('#', '');
  return [
    parseInt(clean.substring(0, 2), 16),
    parseInt(clean.substring(2, 4), 16),
    parseInt(clean.substring(4, 6), 16),
  ];
}

function relativeLuminance(r, g, b) {
  const [rs, gs, bs] = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * rs + 0.7152 * gs + 0.0722 * bs;
}

function contrastRatio(hex1, hex2) {
  const l1 = relativeLuminance(...hexToRgb(hex1));
  const l2 = relativeLuminance(...hexToRgb(hex2));
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

test('WCAG 2.1 AA Contrast: Light mode text tokens achieve >= 4.5:1 ratio against background', () => {
  const bgPage = '#f6f8fa';
  const bgCard = '#ffffff';

  const textPrimary = '#1f2328';
  const textSecondary = '#57606a';
  const textMuted = '#57606a';

  assert.ok(
    contrastRatio(textPrimary, bgPage) >= 4.5,
    `text-primary contrast ratio on page was ${contrastRatio(textPrimary, bgPage).toFixed(2)} (expected >= 4.5)`
  );
  assert.ok(
    contrastRatio(textSecondary, bgPage) >= 4.5,
    `text-secondary contrast ratio on page was ${contrastRatio(textSecondary, bgPage).toFixed(2)} (expected >= 4.5)`
  );
  assert.ok(
    contrastRatio(textMuted, bgPage) >= 4.5,
    `text-muted contrast ratio on page was ${contrastRatio(textMuted, bgPage).toFixed(2)} (expected >= 4.5)`
  );
  assert.ok(
    contrastRatio(textSecondary, bgCard) >= 4.5,
    `text-secondary contrast ratio on card was ${contrastRatio(textSecondary, bgCard).toFixed(2)} (expected >= 4.5)`
  );
});

test('WCAG 2.1 AA Contrast: Dark mode text tokens achieve >= 4.5:1 ratio against card and page', () => {
  const bgPage = '#0d1117';
  const bgCard = '#161b22';

  const textPrimary = '#c9d1d9';
  const textSecondary = '#9198a1';
  const textMuted = '#9198a1';

  assert.ok(
    contrastRatio(textPrimary, bgPage) >= 4.5,
    `dark text-primary contrast on page was ${contrastRatio(textPrimary, bgPage).toFixed(2)} (expected >= 4.5)`
  );
  assert.ok(
    contrastRatio(textSecondary, bgPage) >= 4.5,
    `dark text-secondary contrast on page was ${contrastRatio(textSecondary, bgPage).toFixed(2)} (expected >= 4.5)`
  );
  assert.ok(
    contrastRatio(textMuted, bgCard) >= 4.5,
    `dark text-muted contrast on card was ${contrastRatio(textMuted, bgCard).toFixed(2)} (expected >= 4.5)`
  );
});

test('globals.css token definitions match WCAG 2.1 AA requirements', () => {
  const cssPath = path.join(__dirname, '../styles/globals.css');
  const cssContent = fs.readFileSync(cssPath, 'utf8');

  // Verify light tokens
  assert.match(cssContent, /--text-primary:\s*#1f2328/);
  assert.match(cssContent, /--text-secondary:\s*#57606a/);
  assert.match(cssContent, /--text-muted:\s*#57606a/);

  // Verify dark tokens
  assert.match(cssContent, /--text-primary:\s*#c9d1d9/);
  assert.match(cssContent, /--text-secondary:\s*#9198a1/);
  assert.match(cssContent, /--text-muted:\s*#9198a1/);
});

test('tailwind.config.js overrides slate and gray for dark surface contrast', () => {
  const tailwindPath = path.join(__dirname, '../tailwind.config.js');
  const tailwindContent = fs.readFileSync(tailwindPath, 'utf8');

  assert.ok(
    tailwindContent.includes('slate[300]'),
    'tailwind.config.js should map slate text shades to lighter colors for WCAG contrast'
  );
  assert.ok(
    tailwindContent.includes('gray[300]'),
    'tailwind.config.js should map gray text shades to lighter colors for WCAG contrast'
  );
});

test('Interactive elements have accessible labels or roles', () => {
  const indexPagePath = path.join(__dirname, '../pages/index.tsx');
  const indexContent = fs.readFileSync(indexPagePath, 'utf8');

  // Clear analysis button has aria-label
  assert.ok(
    indexContent.includes('aria-label="Clear current analysis"'),
    'Clear analysis button should have an accessible label'
  );

  // Contract ID input has accessible label or aria-label
  assert.ok(
    indexContent.includes('aria-label="Soroban contract ID"'),
    'Contract ID input should have an aria-label'
  );

  // Source code viewer accordion has aria-expanded and aria-controls
  assert.ok(
    indexContent.includes('aria-expanded={expanded}'),
    'Source code viewer should have aria-expanded'
  );
  assert.ok(
    indexContent.includes('aria-controls="source-code-panel"'),
    'Source code viewer should have aria-controls'
  );
});

test('GasGolfingSuggestionsTable has accessible modal and table attributes', () => {
  const tablePath = path.join(__dirname, 'GasGolfingSuggestionsTable.tsx');
  const tableContent = fs.readFileSync(tablePath, 'utf8');

  assert.ok(
    tableContent.includes('role="dialog"'),
    'Modal preview should define role="dialog"'
  );
  assert.ok(
    tableContent.includes('aria-labelledby="gas-golfing-preview-title"'),
    'Modal preview should have aria-labelledby'
  );
  assert.ok(
    tableContent.includes('aria-label="Close suggestion preview"'),
    'Modal preview close button should have an aria-label'
  );
  assert.ok(
    tableContent.includes('scope="col"'),
    'Table headers should define scope="col"'
  );
});
/**
 * BatchImportPanel — upload a CSV or JSON file of contract call definitions,
 * run them through the analyzeService, and display a results table.
 *
 * Closes #1294.
 */

import React, { useCallback, useRef, useState } from 'react';
import { Upload, X, AlertTriangle, CheckCircle2, XCircle, Loader2, FileText, Download } from 'lucide-react';
import { parseBatchFile, type BatchCallDefinition } from '../lib/batchImport';
import { analyzeService } from '../lib/api';
import type { AnalyzeResponse } from '../lib/sorobantypes';

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

type RowStatus = 'pending' | 'running' | 'success' | 'error';

interface BatchRow {
  id: string;
  call: BatchCallDefinition;
  status: RowStatus;
  report?: AnalyzeResponse;
  error?: string;
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

function formatNumber(n: number | undefined): string {
  if (n === undefined || n === null) return '—';
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

function formatFee(stroops: number | undefined): string {
  if (stroops === undefined || stroops === null) return '—';
  // 1 XLM = 10,000,000 stroops
  const xlm = stroops / 10_000_000;
  return xlm < 0.001 ? `${stroops} str` : `${xlm.toFixed(4)} XLM`;
}

function downloadCsv(rows: BatchRow[]): void {
  const header = ['contract_id', 'function_name', 'status', 'cpu_instructions', 'ram_bytes', 'fee', 'error'];
  const body = rows.map((r) => [
    r.call.contract_id,
    r.call.function_name,
    r.status,
    r.report?.cpu_instructions ?? '',
    r.report?.ram_bytes ?? '',
    r.report?.cost_stroops ?? '',
    r.error ?? '',
  ]);

  const csvContent = [header, ...body]
    .map((cols) =>
      cols.map((c) => (String(c).includes(',') || String(c).includes('"') ? `"${String(c).replace(/"/g, '""')}"` : c)).join(','),
    )
    .join('\n');

  const blob = new Blob([csvContent], { type: 'text/csv' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `soroscope-batch-${Date.now()}.csv`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

// ---------------------------------------------------------------------------
// Sub-components
// ---------------------------------------------------------------------------

function StatusBadge({ status }: { status: RowStatus }) {
  if (status === 'pending') {
    return (
      <span style={{ color: '#8b949e', fontSize: '12px' }}>Pending</span>
    );
  }
  if (status === 'running') {
    return (
      <span style={{ display: 'flex', alignItems: 'center', gap: '4px', color: '#58a6ff', fontSize: '12px' }}>
        <Loader2 size={12} style={{ animation: 'spin 1s linear infinite' }} />
        Running
      </span>
    );
  }
  if (status === 'success') {
    return (
      <span style={{ display: 'flex', alignItems: 'center', gap: '4px', color: '#3fb950', fontSize: '12px' }}>
        <CheckCircle2 size={12} />
        OK
      </span>
    );
  }
  return (
    <span style={{ display: 'flex', alignItems: 'center', gap: '4px', color: '#f85149', fontSize: '12px' }}>
      <XCircle size={12} />
      Error
    </span>
  );
}

// ---------------------------------------------------------------------------
// Main component
// ---------------------------------------------------------------------------

interface BatchImportPanelProps {
  /** Auth token forwarded to analyzeService (optional). */
  token?: string;
}

export function BatchImportPanel({ token }: BatchImportPanelProps) {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [rows, setRows] = useState<BatchRow[]>([]);
  const [warnings, setWarnings] = useState<string[]>([]);
  const [parseError, setParseError] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [fileName, setFileName] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);

  // -------------------------------------------------------------------
  // File ingestion
  // -------------------------------------------------------------------

  const processFile = useCallback(async (file: File) => {
    setParseError(null);
    setWarnings([]);
    setRows([]);
    setFileName(file.name);

    const ext = file.name.split('.').pop()?.toLowerCase();
    if (ext !== 'csv' && ext !== 'json') {
      setParseError('Unsupported file type. Please upload a .csv or .json file.');
      return;
    }

    let text: string;
    try {
      text = await file.text();
    } catch {
      setParseError('Could not read the file. Please try again.');
      return;
    }

    try {
      const result = parseBatchFile(text, ext as 'csv' | 'json');
      if (result.calls.length === 0) {
        setParseError('No valid call definitions found in the file.');
        return;
      }
      setWarnings(result.warnings);
      setRows(
        result.calls.map((call, i) => ({
          id: `batch-${i}-${Date.now()}`,
          call,
          status: 'pending',
        })),
      );
    } catch (e) {
      setParseError(e instanceof Error ? e.message : 'Failed to parse file.');
    }
  }, []);

  const handleFileInput = useCallback(
    async (e: React.ChangeEvent<HTMLInputElement>) => {
      const file = e.target.files?.[0];
      if (file) await processFile(file);
      // Reset input so the same file can be re-selected after a reset
      e.target.value = '';
    },
    [processFile],
  );

  const handleDrop = useCallback(
    async (e: React.DragEvent<HTMLDivElement>) => {
      e.preventDefault();
      setDragOver(false);
      const file = e.dataTransfer.files?.[0];
      if (file) await processFile(file);
    },
    [processFile],
  );

  // -------------------------------------------------------------------
  // Batch execution
  // -------------------------------------------------------------------

  const runBatch = useCallback(async () => {
    setRunning(true);

    for (let i = 0; i < rows.length; i++) {
      // Mark current row as running
      setRows((prev) =>
        prev.map((r, idx) => (idx === i ? { ...r, status: 'running' } : r)),
      );

      try {
        const { call } = rows[i];
        const report = await analyzeService.analyze(
          {
            contract_id: call.contract_id,
            function_name: call.function_name,
            args: call.args,
          },
          token,
        );

        setRows((prev) =>
          prev.map((r, idx) =>
            idx === i ? { ...r, status: 'success', report } : r,
          ),
        );
      } catch (err) {
        const message =
          err instanceof Error ? err.message : 'Analysis failed';
        setRows((prev) =>
          prev.map((r, idx) =>
            idx === i ? { ...r, status: 'error', error: message } : r,
          ),
        );
      }
    }

    setRunning(false);
  }, [rows, token]);

  const reset = useCallback(() => {
    setRows([]);
    setWarnings([]);
    setParseError(null);
    setFileName(null);
    setRunning(false);
  }, []);

  // -------------------------------------------------------------------
  // Derived stats
  // -------------------------------------------------------------------

  const successCount = rows.filter((r) => r.status === 'success').length;
  const errorCount = rows.filter((r) => r.status === 'error').length;
  const pendingCount = rows.filter((r) => r.status === 'pending').length;

  // -------------------------------------------------------------------
  // Render
  // -------------------------------------------------------------------

  return (
    <div
      style={{
        backgroundColor: '#161b22',
        borderRadius: '12px',
        padding: '24px',
        border: '1px solid #30363d',
        marginBottom: '24px',
      }}
    >
      {/* Header */}
      <div style={{ marginBottom: '20px', display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: '12px' }}>
        <div>
          <h2 style={{ margin: '0 0 4px 0', fontSize: '16px', fontWeight: '600', color: '#c9d1d9', display: 'flex', alignItems: 'center', gap: '8px' }}>
            <Upload size={16} color="#58a6ff" />
            Batch Import
          </h2>
          <p style={{ margin: 0, fontSize: '13px', color: '#8b949e' }}>
            Upload a CSV or JSON file to analyze multiple contract calls at once.
          </p>
        </div>

        {rows.length > 0 && (
          <div style={{ display: 'flex', gap: '8px' }}>
            {!running && successCount + errorCount > 0 && (
              <button
                onClick={() => downloadCsv(rows)}
                style={{
                  display: 'flex', alignItems: 'center', gap: '6px',
                  padding: '7px 14px', borderRadius: '6px',
                  border: '1px solid #30363d', backgroundColor: '#21262d',
                  color: '#c9d1d9', fontSize: '13px', cursor: 'pointer',
                }}
                title="Export results as CSV"
              >
                <Download size={13} />
                Export CSV
              </button>
            )}
            <button
              onClick={reset}
              disabled={running}
              style={{
                display: 'flex', alignItems: 'center', gap: '6px',
                padding: '7px 14px', borderRadius: '6px',
                border: '1px solid #30363d', backgroundColor: '#21262d',
                color: '#8b949e', fontSize: '13px', cursor: running ? 'not-allowed' : 'pointer',
                opacity: running ? 0.5 : 1,
              }}
            >
              <X size={13} />
              Clear
            </button>
          </div>
        )}
      </div>

      {/* Upload area — shown when no file is loaded */}
      {rows.length === 0 && !parseError && (
        <div
          onDrop={handleDrop}
          onDragOver={(e) => { e.preventDefault(); setDragOver(true); }}
          onDragLeave={() => setDragOver(false)}
          onClick={() => fileInputRef.current?.click()}
          role="button"
          aria-label="Upload batch call definitions file"
          tabIndex={0}
          onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') fileInputRef.current?.click(); }}
          style={{
            border: `2px dashed ${dragOver ? '#58a6ff' : '#30363d'}`,
            borderRadius: '8px',
            padding: '36px 24px',
            textAlign: 'center',
            cursor: 'pointer',
            backgroundColor: dragOver ? '#0d1117' : 'transparent',
            transition: 'border-color 0.2s, background-color 0.2s',
          }}
        >
          <FileText size={32} color="#8b949e" style={{ marginBottom: '12px' }} />
          <p style={{ margin: '0 0 8px 0', color: '#c9d1d9', fontSize: '14px', fontWeight: '500' }}>
            Drop a CSV or JSON file here, or click to browse
          </p>
          <p style={{ margin: 0, color: '#8b949e', fontSize: '12px' }}>
            CSV columns: <code style={{ color: '#58a6ff' }}>contract_id, function_name, args</code>
            &nbsp;·&nbsp;
            JSON: array of <code style={{ color: '#58a6ff' }}>{`{ contract_id, function_name, args? }`}</code>
          </p>
          <input
            ref={fileInputRef}
            type="file"
            accept=".csv,.json,text/csv,application/json"
            onChange={handleFileInput}
            style={{ display: 'none' }}
            aria-hidden="true"
          />
        </div>
      )}

      {/* Parse error */}
      {parseError && (
        <div
          style={{
            display: 'flex', alignItems: 'flex-start', gap: '10px',
            backgroundColor: '#2d1810', border: '1px solid #f85149',
            borderRadius: '8px', padding: '14px 16px', marginBottom: '16px',
          }}
        >
          <AlertTriangle size={16} color="#f85149" style={{ flexShrink: 0, marginTop: '1px' }} />
          <div>
            <p style={{ margin: '0 0 8px 0', color: '#f85149', fontWeight: '600', fontSize: '13px' }}>
              File parse error
            </p>
            <p style={{ margin: 0, color: '#f0883e', fontSize: '13px' }}>{parseError}</p>
          </div>
          <button
            onClick={reset}
            style={{ marginLeft: 'auto', background: 'none', border: 'none', cursor: 'pointer', color: '#8b949e', flexShrink: 0 }}
            aria-label="Dismiss error and reset"
          >
            <X size={14} />
          </button>
        </div>
      )}

      {/* Warnings */}
      {warnings.length > 0 && (
        <div
          style={{
            backgroundColor: '#1f1a10', border: '1px solid #d29922',
            borderRadius: '8px', padding: '12px 16px', marginBottom: '16px',
          }}
        >
          <p style={{ margin: '0 0 6px 0', color: '#d29922', fontWeight: '600', fontSize: '13px', display: 'flex', alignItems: 'center', gap: '6px' }}>
            <AlertTriangle size={14} />
            {warnings.length} warning{warnings.length > 1 ? 's' : ''}
          </p>
          <ul style={{ margin: 0, paddingLeft: '18px', color: '#e3b341', fontSize: '12px', display: 'flex', flexDirection: 'column', gap: '3px' }}>
            {warnings.map((w, i) => <li key={i}>{w}</li>)}
          </ul>
        </div>
      )}

      {/* File loaded — summary + run button */}
      {rows.length > 0 && (
        <>
          <div
            style={{
              display: 'flex', alignItems: 'center', justifyContent: 'space-between',
              flexWrap: 'wrap', gap: '12px', marginBottom: '16px',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'center', gap: '12px', flexWrap: 'wrap' }}>
              {fileName && (
                <span style={{ color: '#58a6ff', fontSize: '13px', display: 'flex', alignItems: 'center', gap: '6px' }}>
                  <FileText size={13} />
                  {fileName}
                </span>
              )}
              <span style={{ color: '#8b949e', fontSize: '13px' }}>{rows.length} call{rows.length > 1 ? 's' : ''}</span>
              {successCount > 0 && <span style={{ color: '#3fb950', fontSize: '13px' }}>✓ {successCount} passed</span>}
              {errorCount > 0 && <span style={{ color: '#f85149', fontSize: '13px' }}>✗ {errorCount} failed</span>}
              {pendingCount > 0 && running && <span style={{ color: '#58a6ff', fontSize: '13px' }}>{pendingCount} pending</span>}
            </div>

            {!running && pendingCount === rows.length && (
              <button
                onClick={() => void runBatch()}
                style={{
                  display: 'flex', alignItems: 'center', gap: '8px',
                  padding: '8px 20px', borderRadius: '6px',
                  border: 'none', backgroundColor: '#238636',
                  color: '#ffffff', fontSize: '13px', fontWeight: '600',
                  cursor: 'pointer', transition: 'background-color 0.2s',
                }}
                onMouseOver={(e) => (e.currentTarget.style.backgroundColor = '#2ea043')}
                onMouseOut={(e) => (e.currentTarget.style.backgroundColor = '#238636')}
              >
                <Upload size={14} />
                Run {rows.length} Call{rows.length > 1 ? 's' : ''}
              </button>
            )}

            {running && (
              <span style={{ display: 'flex', alignItems: 'center', gap: '8px', color: '#58a6ff', fontSize: '13px' }}>
                <Loader2 size={14} style={{ animation: 'spin 1s linear infinite' }} />
                Running…
              </span>
            )}
          </div>

          {/* Results table */}
          <div style={{ overflowX: 'auto' }}>
            <table
              style={{
                width: '100%', borderCollapse: 'collapse',
                fontSize: '13px', color: '#c9d1d9',
              }}
              aria-label="Batch call results"
            >
              <thead>
                <tr style={{ borderBottom: '1px solid #30363d' }}>
                  {['#', 'Contract ID', 'Function', 'CPU', 'RAM', 'Fee', 'Status'].map((h) => (
                    <th
                      key={h}
                      style={{
                        padding: '8px 12px', textAlign: 'left',
                        color: '#8b949e', fontWeight: '600', fontSize: '12px',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {h}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((row, idx) => (
                  <tr
                    key={row.id}
                    style={{
                      borderBottom: '1px solid #21262d',
                      backgroundColor: row.status === 'running' ? '#0d2340' : 'transparent',
                    }}
                  >
                    <td style={{ padding: '8px 12px', color: '#8b949e' }}>{idx + 1}</td>
                    <td
                      style={{
                        padding: '8px 12px', fontFamily: 'monospace',
                        fontSize: '12px', maxWidth: '180px',
                        overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap',
                      }}
                      title={row.call.contract_id}
                    >
                      {row.call.contract_id}
                    </td>
                    <td style={{ padding: '8px 12px', fontFamily: 'monospace', fontSize: '12px' }}>
                      {row.call.function_name}
                    </td>
                    <td style={{ padding: '8px 12px', textAlign: 'right', fontFamily: 'monospace' }}>
                      {formatNumber(row.report?.cpu_instructions)}
                    </td>
                    <td style={{ padding: '8px 12px', textAlign: 'right', fontFamily: 'monospace' }}>
                      {formatNumber(row.report?.ram_bytes)}
                    </td>
                    <td style={{ padding: '8px 12px', textAlign: 'right', fontFamily: 'monospace' }}>
                      {formatFee(row.report?.cost_stroops)}
                    </td>
                    <td style={{ padding: '8px 12px' }}>
                      {row.status === 'error' ? (
                        <span
                          title={row.error}
                          style={{ cursor: 'help' }}
                        >
                          <StatusBadge status={row.status} />
                        </span>
                      ) : (
                        <StatusBadge status={row.status} />
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      {/* Spinner keyframes injected once */}
      <style>{`
        @keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }
      `}</style>
'use client';

import React, { useCallback, useEffect, useMemo, useState } from 'react';
import ReactFlow, {
  Background,
  Controls,
  MiniMap,
  Handle,
  Position,
  type Edge,
  type Node,
  type NodeProps,
  type NodeMouseHandler,
} from 'reactflow';
import 'reactflow/dist/style.css';

import {
  buildFlowElements,
  callStackFor,
  formatGas,
  totalGas,
  GAS_COLORS,
  GAS_THRESHOLDS,
  type CallGraphInput,
  type CallNodeData,
} from '../lib/callGraphLayout';

interface CallGraphVisualizerProps {
  /** Structured call graph from the `/analyze` response. */
  callGraph?: CallGraphInput | null;
  /**
   * Mermaid definition kept for backward compatibility. It is only used to
   * decide whether to show the empty state when no structured graph is
   * supplied; the graph itself is rendered from `callGraph`.
   */
  mermaidDefinition?: string;
}

/** Human-readable description of each gas band, used in the legend. */
const LEGEND = [
  { band: 'low' as const, label: `< ${formatGas(GAS_THRESHOLDS.LOW)}` },
  { band: 'medium' as const, label: `< ${formatGas(GAS_THRESHOLDS.HIGH)}` },
  { band: 'high' as const, label: `>= ${formatGas(GAS_THRESHOLDS.HIGH)}` },
];

/**
 * Custom node renderer: a contract card showing the invoked function and its
 * gas reading, tinted by the gas band so hot spots are visible at a glance.
 */
function CallNode({ data, selected }: NodeProps<CallNodeData>) {
  const color = GAS_COLORS[data.band];

  return (
    <div
      className="rounded-md border-2 bg-[var(--bg-card)] px-3 py-2 text-left shadow-sm transition-shadow"
      style={{
        borderColor: selected ? color : 'var(--border-default)',
        boxShadow: selected ? `0 0 0 2px ${color}55` : undefined,
        minWidth: 170,
      }}
    >
      {!data.isRoot && <Handle type="target" position={Position.Left} />}

      <div className="flex items-center gap-1.5">
        <span
          className="inline-block h-2 w-2 shrink-0 rounded-full"
          style={{ backgroundColor: color }}
          aria-hidden="true"
        />
        <span className="font-mono text-[11px] text-[var(--text-secondary)]">
          {data.label}
        </span>
      </div>

      <div className="mt-0.5 font-mono text-sm font-semibold text-[var(--text-primary)]">
        {data.functionName || '(unnamed)'}
      </div>

      <div className="mt-0.5 font-mono text-[10px]" style={{ color }}>
        {data.gas === null ? 'gas n/a' : `${formatGas(data.gas)} gas`}
      </div>

      <Handle type="source" position={Position.Right} />
    </div>
  );
}

const NODE_TYPES = { callNode: CallNode };

export function CallGraphVisualizer({
  callGraph,
  mermaidDefinition,
}: CallGraphVisualizerProps) {
  const { nodes, edges } = useMemo(() => buildFlowElements(callGraph), [callGraph]);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  // Drop a stale selection when a new simulation replaces the graph.
  useEffect(() => {
    setSelectedId(null);
  }, [callGraph]);

  const handleNodeClick = useCallback<NodeMouseHandler>((_event, node) => {
    setSelectedId((current) => (current === node.id ? null : node.id));
  }, []);

  const selectedStack = useMemo(
    () => (selectedId ? callStackFor(nodes, edges, selectedId) : []),
    [nodes, edges, selectedId],
  );

  const selected = selectedStack.length > 0 ? selectedStack[selectedStack.length - 1] : null;
  const aggregateGas = useMemo(() => totalGas(nodes), [nodes]);

  const flowNodes = useMemo(
    () => nodes.map((node) => ({ ...node, selected: node.id === selectedId })),
    [nodes, selectedId],
  );

  if (nodes.length === 0) {
    return (
      <div className="mt-5">
        <h4 className="mb-3 text-sm font-semibold text-[var(--text-primary)]">
          Cross-Contract Call Graph
        </h4>
        <div className="rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-6 text-center text-sm text-[var(--text-secondary)]">
          {mermaidDefinition
            ? 'This result predates structured call graphs, so it cannot be rendered interactively.'
            : 'This invocation made no cross-contract calls.'}
        </div>
      </div>
    );
  }

  return (
    <div className="mt-5">
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h4 className="text-sm font-semibold text-[var(--text-primary)]">
          Cross-Contract Call Graph
        </h4>
        <span className="font-mono text-xs text-[var(--text-secondary)]">
          {nodes.length} calls
          {aggregateGas > 0 ? ` · ${formatGas(aggregateGas)} gas total` : ''}
        </span>
      </div>

      {/* Gas legend */}
      <div className="mb-2 flex flex-wrap items-center gap-3 text-[10px] text-[var(--text-secondary)]">
        {LEGEND.map((entry) => (
          <span key={entry.band} className="inline-flex items-center gap-1.5">
            <span
              className="inline-block h-0.5 w-4 rounded"
              style={{ backgroundColor: GAS_COLORS[entry.band] }}
              aria-hidden="true"
            />
            {entry.label} gas
          </span>
        ))}
      </div>

      <div
        className="overflow-hidden rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)]"
        style={{ height: 380 }}
      >
        <ReactFlow
          nodes={flowNodes as Node<CallNodeData>[]}
          edges={edges as unknown as Edge[]}
          nodeTypes={NODE_TYPES}
          onNodeClick={handleNodeClick}
          onPaneClick={() => setSelectedId(null)}
          fitView
          fitViewOptions={{ padding: 0.2 }}
          minZoom={0.2}
          maxZoom={1.75}
          proOptions={{ hideAttribution: true }}
        >
          <Background gap={16} color="var(--border-subtle)" />
          <Controls showInteractive={false} />
          <MiniMap
            pannable
            zoomable
            nodeColor={(node) => GAS_COLORS[(node.data as CallNodeData).band]}
            style={{ backgroundColor: 'var(--bg-card)' }}
          />
        </ReactFlow>
      </div>

      {/* Call stack inspector */}
      {selected ? (
        <div className="mt-3 rounded-lg border border-[var(--border-default)] bg-[var(--bg-card)] p-3">
          <div className="mb-2 flex items-center justify-between gap-2">
            <h5 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-primary)]">
              Call Stack
            </h5>
            <button
              type="button"
              onClick={() => setSelectedId(null)}
              className="text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              Clear
            </button>
          </div>

          <ol className="m-0 list-none p-0 font-mono text-xs">
            {selectedStack.map((node, index) => (
              <li
                key={node.id}
                className="flex items-baseline gap-2 py-0.5 text-[var(--text-secondary)]"
                style={{ paddingLeft: index * 12 }}
              >
                <span aria-hidden="true">{index === 0 ? '>' : '└'}</span>
                <span className="text-[var(--text-primary)]">
                  {node.data.functionName || '(unnamed)'}
                </span>
                <span className="text-[10px]">{node.data.label}</span>
                <span
                  className="ml-auto text-[10px]"
                  style={{ color: GAS_COLORS[node.data.band] }}
                >
                  {node.data.gas === null ? 'n/a' : formatGas(node.data.gas)}
                </span>
              </li>
            ))}
          </ol>

          <dl className="mt-3 grid grid-cols-1 gap-x-4 gap-y-1 border-t border-[var(--border-default)] pt-2 text-xs sm:grid-cols-2">
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-secondary)]">Contract</dt>
              <dd
                className="truncate font-mono text-[var(--text-primary)]"
                title={selected.data.contractId}
              >
                {selected.data.label}
              </dd>
            </div>
            <div className="flex justify-between gap-2">
              <dt className="text-[var(--text-secondary)]">Depth</dt>
              <dd className="font-mono text-[var(--text-primary)]">{selected.data.depth}</dd>
            </div>
          </dl>

          <div className="mt-2">
            <span className="text-xs text-[var(--text-secondary)]">Parameters</span>
            {selected.data.args.length > 0 ? (
              <pre className="mt-1 max-h-40 overflow-auto rounded border border-[var(--border-default)] bg-[var(--bg-elevated)] p-2 font-mono text-[11px] text-[var(--text-primary)]">
                {JSON.stringify(selected.data.args, null, 2)}
              </pre>
            ) : (
              <p className="mt-1 text-[11px] italic text-[var(--text-secondary)]">
                No decoded parameters available for this call.
              </p>
            )}
          </div>

          {selected.data.returnValue !== null && (
            <div className="mt-2">
              <span className="text-xs text-[var(--text-secondary)]">Returns</span>
              <pre className="mt-1 max-h-32 overflow-auto rounded border border-[var(--border-default)] bg-[var(--bg-elevated)] p-2 font-mono text-[11px] text-[var(--text-primary)]">
                {JSON.stringify(selected.data.returnValue, null, 2)}
              </pre>
            </div>
          )}
        </div>
      ) : (
        <p className="mt-2 text-xs text-[var(--text-secondary)]">
          Select a node to inspect its call stack and parameters.
        </p>
      )}
    </div>
  );
}
