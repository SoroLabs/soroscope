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
