'use client';

import React, { useMemo, useState } from 'react';
import {
  BarChart3,
  Cpu,
  Database,
  HardDrive,
  Activity,
  DollarSign,
  Pin,
  PinOff,
  Download,
} from 'lucide-react';
import type { TestnetAverages, SorobanResources } from '../lib/sorobantypes';
import {
  calculateGasDeltas,
  formatGasDeltaCsv,
  type GasBaselineRun,
  type MetricDelta,
} from '../lib/export/gasDelta';

export type { GasBaselineRun };

interface GasMetric {
  key: keyof SorobanResources;
  label: string;
  simulated: number;
  average: number;
  unit: string;
  color: string;
  icon: React.ElementType;
}

const DEFAULT_TESTNET_AVERAGES: TestnetAverages = {
  cpu_instructions: 3_000_000,
  ram_bytes: 512_000,
  ledger_read_bytes: 2_048,
  ledger_write_bytes: 1_024,
  transaction_size_bytes: 600,
};

interface GasUsageChartProps {
  cpu_instructions: number;
  ram_bytes: number;
  ledger_read_bytes: number;
  ledger_write_bytes: number;
  transaction_size_bytes: number;
  cost_stroops?: number;
  testnetAverages?: TestnetAverages;
  runLabel?: string;
  baselineRuns?: GasBaselineRun[];
  initialBaseline?: GasBaselineRun | null;
  onBaselineChange?: (baseline: GasBaselineRun | null) => void;
}

const formatCompact = (num: number) =>
  new Intl.NumberFormat('en-US', { notation: 'compact', compactDisplay: 'short' }).format(num);

const formatCompactSigned = (num: number) => {
  if (num === 0) return '0';
  const sign = num > 0 ? '+' : '-';
  return `${sign}${formatCompact(Math.abs(num))}`;
};

const formatStroops = (stroops: number) => {
  const xlm = stroops / 10_000_000;
  return `${xlm.toFixed(7)} XLM`;
};

const DELTA_BADGE_STYLES: Record<MetricDelta['status'], string> = {
  regression:
    'bg-red-100 text-red-800 border-red-300 dark:bg-red-950/70 dark:text-red-300 dark:border-red-800',
  improvement:
    'bg-emerald-100 text-emerald-800 border-emerald-300 dark:bg-emerald-950/70 dark:text-emerald-300 dark:border-emerald-800',
  unchanged:
    'bg-slate-100 text-slate-700 border-slate-300 dark:bg-slate-800/70 dark:text-slate-300 dark:border-slate-700',
};

const DELTA_SYMBOL: Record<MetricDelta['status'], string> = {
  regression: '▲',
  improvement: '▼',
  unchanged: '=',
};

const DELTA_STATUS_LABEL: Record<MetricDelta['status'], string> = {
  regression: 'Regression',
  improvement: 'Improvement',
  unchanged: 'No change',
};

function DeltaBadge({ delta, unit }: { delta: MetricDelta; unit: string }) {
  const symbol = DELTA_SYMBOL[delta.status];
  const statusLabel = DELTA_STATUS_LABEL[delta.status];
  const absText = formatCompactSigned(delta.absoluteDelta);
  return (
    <span
      className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded border text-[11px] font-semibold ${DELTA_BADGE_STYLES[delta.status]}`}
      aria-label={`${statusLabel}: ${delta.formattedAbsolute} ${unit} (${delta.formattedPercent})`}
      title={`${statusLabel}: ${delta.formattedAbsolute} ${unit} (${delta.formattedPercent})`}
    >
      <span aria-hidden="true">{symbol}</span>
      <span>{absText}</span>
      <span className="opacity-85">({delta.formattedPercent})</span>
    </span>
  );
}

export const GasUsageChart: React.FC<GasUsageChartProps> = ({
  cpu_instructions,
  ram_bytes,
  ledger_read_bytes,
  ledger_write_bytes,
  transaction_size_bytes,
  cost_stroops,
  testnetAverages,
  runLabel = 'Current Run',
  baselineRuns = [],
  initialBaseline = null,
  onBaselineChange,
}) => {
  const [pinnedBaseline, setPinnedBaseline] = useState<GasBaselineRun | null>(initialBaseline);

  const avg = testnetAverages ?? DEFAULT_TESTNET_AVERAGES;

  const currentRunData = useMemo(
    () => ({
      cpu_instructions,
      ram_bytes,
      ledger_read_bytes,
      ledger_write_bytes,
      transaction_size_bytes,
      cost_stroops,
    }),
    [
      cpu_instructions,
      ram_bytes,
      ledger_read_bytes,
      ledger_write_bytes,
      transaction_size_bytes,
      cost_stroops,
    ]
  );

  const deltaReport = useMemo(
    () => (pinnedBaseline ? calculateGasDeltas(currentRunData, pinnedBaseline) : null),
    [currentRunData, pinnedBaseline]
  );

  const deltaByKey = useMemo(() => {
    const map = new Map<keyof SorobanResources, MetricDelta>();
    if (deltaReport) {
      for (const m of deltaReport.metrics) {
        map.set(m.key, m);
      }
    }
    return map;
  }, [deltaReport]);

  const updateBaseline = (next: GasBaselineRun | null) => {
    setPinnedBaseline(next);
    onBaselineChange?.(next);
  };

  const handlePinCurrent = () => {
    const snapshot: GasBaselineRun = {
      id: `pinned-${Date.now()}`,
      label: `${runLabel} (Pinned)`,
      cpu_instructions,
      ram_bytes,
      ledger_read_bytes,
      ledger_write_bytes,
      transaction_size_bytes,
      cost_stroops,
      timestamp: Date.now(),
    };
    updateBaseline(snapshot);
  };

  const handleSelectBaseline = (e: React.ChangeEvent<HTMLSelectElement>) => {
    const selectedId = e.target.value;
    if (!selectedId) {
      updateBaseline(null);
      return;
    }
    const found = baselineRuns.find((run) => run.id === selectedId) ?? null;
    updateBaseline(found);
  };

  const handleExportCsv = () => {
    const csv = formatGasDeltaCsv(currentRunData, pinnedBaseline, { runLabel });
    const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `gas-usage${pinnedBaseline ? '-delta' : ''}.csv`;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  };

  const metrics: GasMetric[] = [
    {
      key: 'cpu_instructions',
      label: 'CPU Instructions',
      simulated: cpu_instructions,
      average: avg.cpu_instructions,
      unit: 'instr',
      color: '#ef4444',
      icon: Cpu,
    },
    {
      key: 'ram_bytes',
      label: 'Memory (RAM)',
      simulated: ram_bytes,
      average: avg.ram_bytes,
      unit: 'bytes',
      color: '#eab308',
      icon: Activity,
    },
    {
      key: 'ledger_read_bytes',
      label: 'Ledger Reads',
      simulated: ledger_read_bytes,
      average: avg.ledger_read_bytes,
      unit: 'bytes',
      color: '#3b82f6',
      icon: Database,
    },
    {
      key: 'ledger_write_bytes',
      label: 'Ledger Writes',
      simulated: ledger_write_bytes,
      average: avg.ledger_write_bytes,
      unit: 'bytes',
      color: '#10b981',
      icon: HardDrive,
    },
    {
      key: 'transaction_size_bytes',
      label: 'Transaction Size',
      simulated: transaction_size_bytes,
      average: avg.transaction_size_bytes,
      unit: 'bytes',
      color: '#a371f7',
      icon: Activity,
    },
  ];

  const maxValue = Math.max(
    ...metrics.map((m) => {
      const baseVal = pinnedBaseline ? pinnedBaseline[m.key] : 0;
      return Math.max(m.simulated, m.average, baseVal);
    }),
    1
  );

  const selectedRunId =
    pinnedBaseline && baselineRuns.some((r) => r.id === pinnedBaseline.id)
      ? pinnedBaseline.id
      : '';

  return (
    <div
      role="region"
      aria-label="Gas usage versus testnet averages"
      className="bg-[var(--bg-card)] border border-[var(--border-default)] rounded-lg p-6 font-mono text-slate-900 dark:text-[#c9d1d9]"
    >
      <div className="border-b-2 border-[var(--border-default)] pb-3 mb-4 flex flex-wrap justify-between items-end gap-3">
        <div className="flex items-center gap-2">
          <BarChart3 size={18} className="text-slate-500 dark:text-[#8b949e]" />
          <h2 id="gas-usage-chart-title" className="text-xl sm:text-2xl font-black text-slate-900 dark:text-[#c9d1d9] uppercase tracking-wider">
            {pinnedBaseline ? 'Gas Usage vs Baseline' : 'Gas Usage vs Testnet Avg'}
          </h2>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-xs text-slate-600 dark:text-[#8b949e]">Per Transaction</span>
          <button
            type="button"
            onClick={handleExportCsv}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-semibold rounded border border-[var(--border-default)] bg-[var(--bg-elevated)] text-slate-800 dark:text-[#c9d1d9] hover:border-sky-500 dark:hover:border-[#00d9ff] transition-colors"
            title="Export gas metrics and baseline deltas as CSV"
          >
            <Download size={12} />
            <span>Export CSV</span>
          </button>
        </div>
      </div>

      {/* Baseline Pinning Controls */}
      <div className="mb-5 p-3 rounded-md bg-[var(--bg-elevated)] border border-[var(--border-default)] flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Pin size={14} className="text-amber-600 dark:text-amber-400" />
          <span className="text-xs font-bold text-slate-800 dark:text-[#c9d1d9]">
            Baseline:
          </span>
          {baselineRuns.length > 0 && (
            <select
              aria-label="Select baseline run"
              value={selectedRunId}
              onChange={handleSelectBaseline}
              className="text-xs px-2 py-1 rounded border border-[var(--border-default)] bg-[var(--bg-card)] text-slate-900 dark:text-[#c9d1d9] focus:outline-none focus:ring-2 focus:ring-sky-500"
            >
              <option value="">None (Testnet Avg only)</option>
              {baselineRuns.map((run) => (
                <option key={run.id} value={run.id}>
                  {run.label}
                </option>
              ))}
            </select>
          )}
          {pinnedBaseline ? (
            <span className="text-xs px-2 py-0.5 rounded bg-amber-100 text-amber-900 border border-amber-300 dark:bg-amber-950/60 dark:text-amber-200 dark:border-amber-700 font-semibold">
              Pinned: {pinnedBaseline.label}
            </span>
          ) : (
            <span className="text-xs text-slate-600 dark:text-[#8b949e]">
              No baseline pinned
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handlePinCurrent}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-semibold rounded border border-amber-400 dark:border-amber-600 bg-amber-50 dark:bg-amber-950/40 text-amber-900 dark:text-amber-200 hover:bg-amber-100 dark:hover:bg-amber-900/50 transition-colors"
          >
            <Pin size={12} />
            <span>Pin Current</span>
          </button>
          {pinnedBaseline && (
            <button
              type="button"
              onClick={() => updateBaseline(null)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 text-xs font-semibold rounded border border-[var(--border-default)] bg-[var(--bg-card)] text-slate-700 dark:text-[#c9d1d9] hover:border-red-400 dark:hover:border-red-500 transition-colors"
            >
              <PinOff size={12} />
              <span>Clear</span>
            </button>
          )}
        </div>
      </div>

      {/* Delta Summary Strip */}
      {deltaReport && (
        <div
          className="mb-5 flex flex-wrap items-center gap-3 text-xs"
          role="status"
          aria-live="polite"
        >
          <span className="font-semibold text-slate-700 dark:text-[#8b949e]">
            Delta Summary:
          </span>
          <span className="px-2 py-0.5 rounded border bg-red-100 text-red-800 border-red-300 dark:bg-red-950/70 dark:text-red-300 dark:border-red-800 font-semibold">
            ▲ {deltaReport.summary.regressions} Regression
            {deltaReport.summary.regressions === 1 ? '' : 's'}
          </span>
          <span className="px-2 py-0.5 rounded border bg-emerald-100 text-emerald-800 border-emerald-300 dark:bg-emerald-950/70 dark:text-emerald-300 dark:border-emerald-800 font-semibold">
            ▼ {deltaReport.summary.improvements} Improvement
            {deltaReport.summary.improvements === 1 ? '' : 's'}
          </span>
          <span className="px-2 py-0.5 rounded border bg-slate-100 text-slate-700 border-slate-300 dark:bg-slate-800/70 dark:text-slate-300 dark:border-slate-700 font-semibold">
            = {deltaReport.summary.unchanged} Unchanged
          </span>
        </div>
      )}

      {/* Legend */}
      <div className="flex flex-wrap gap-6 mb-6 text-xs" aria-label="Chart legend">
        <div className="flex items-center gap-2">
          <div aria-hidden="true" className="w-3 h-3 rounded-sm bg-sky-600 dark:bg-[#00d9ff]" />
          <span className="text-slate-800 dark:text-[#c9d1d9]">Simulated</span>
        </div>
        {pinnedBaseline && (
          <div className="flex items-center gap-2">
            <div aria-hidden="true" className="w-3 h-3 rounded-sm bg-amber-500 dark:bg-amber-400" />
            <span className="text-amber-800 dark:text-amber-300">
              Baseline ({pinnedBaseline.label})
            </span>
          </div>
        )}
        <div className="flex items-center gap-2">
          <div aria-hidden="true" className="w-3 h-3 rounded-sm bg-slate-400 dark:bg-[#8b949e]" />
          <span className="text-slate-600 dark:text-[#8b949e]">Testnet Avg</span>
        </div>
      </div>

      <div className="space-y-5">
        {metrics.map((metric) => {
          const simulatedPct = (metric.simulated / maxValue) * 100;
          const averagePct = (metric.average / maxValue) * 100;
          const metricDelta = deltaByKey.get(metric.key);
          const baselineVal = pinnedBaseline ? pinnedBaseline[metric.key] : null;
          const baselinePct = baselineVal !== null ? (baselineVal / maxValue) * 100 : 0;

          return (
            <div
              key={metric.key}
              role="group"
              aria-label={`${metric.label}: simulated ${formatCompact(metric.simulated)} ${metric.unit}, testnet average ${formatCompact(metric.average)} ${metric.unit}`}
            >
              {/* Label Row */}
              <div className="flex flex-wrap justify-between items-center gap-2 mb-1">
                <div className="flex items-center gap-2 text-slate-900 dark:text-[#c9d1d9]">
                  <metric.icon size={14} className="text-slate-500 dark:text-[#8b949e]" />
                  <span className="font-bold text-sm">{metric.label}</span>
                  {metricDelta && <DeltaBadge delta={metricDelta} unit={metric.unit} />}
                </div>
                <div className="flex flex-wrap gap-4 text-xs">
                  <span className="text-sky-700 dark:text-[#00d9ff] font-semibold">
                    {formatCompact(metric.simulated)}
                    <span className="text-slate-500 dark:text-[#8b949e] font-normal ml-1">
                      {metric.unit}
                    </span>
                  </span>
                  {baselineVal !== null && (
                    <span className="text-amber-700 dark:text-amber-300 font-medium">
                      base {formatCompact(baselineVal)}
                      <span className="ml-1">{metric.unit}</span>
                    </span>
                  )}
                  <span className="text-slate-600 dark:text-[#8b949e]">
                    avg {formatCompact(metric.average)}
                    <span className="ml-1">{metric.unit}</span>
                  </span>
                </div>
              </div>

              {/* Simulated bar */}
              <div aria-hidden="true" className="h-3 w-full bg-[var(--bg-elevated)] rounded-sm overflow-hidden border border-[var(--border-default)] mb-0.5">
                <div
                  className="h-full rounded-sm transition-all duration-500 ease-out bg-sky-600 dark:bg-[#00d9ff] opacity-90"
                  style={{ width: `${Math.min(simulatedPct, 100)}%` }}
                />
              </div>

              {/* Pinned baseline bar */}
              {baselineVal !== null && (
                <div className="h-2.5 w-full bg-[var(--bg-elevated)] rounded-sm overflow-hidden border border-[var(--border-default)] mb-0.5">
                  <div
                    className="h-full rounded-sm transition-all duration-500 ease-out bg-amber-500 dark:bg-amber-400 opacity-80"
                    style={{ width: `${Math.min(baselinePct, 100)}%` }}
                  />
                </div>
              )}

              {/* Testnet average bar */}
              <div aria-hidden="true" className="h-2 w-full bg-[var(--bg-elevated)] rounded-sm overflow-hidden border border-[var(--border-default)]">
                <div
                  className="h-full rounded-sm transition-all duration-500 ease-out bg-slate-400 dark:bg-[#8b949e] opacity-65"
                  style={{ width: `${Math.min(averagePct, 100)}%` }}
                />
              </div>

              <div className="h-[1px] bg-slate-200 dark:bg-[#30363d] mt-3" />
            </div>
          );
        })}
      </div>

      {/* Screen-reader table fallback for the bar chart */}
      <table className="sr-only">
        <caption>Gas usage vs testnet averages</caption>
        <thead>
          <tr>
            <th scope="col">Metric</th>
            <th scope="col">Simulated</th>
            <th scope="col">Testnet average</th>
            <th scope="col">Unit</th>
          </tr>
        </thead>
        <tbody>
          {metrics.map((metric) => (
            <tr key={metric.key}>
              <th scope="row">{metric.label}</th>
              <td>{metric.simulated}</td>
              <td>{metric.average}</td>
              <td>{metric.unit}</td>
            </tr>
          ))}
        </tbody>
      </table>

      {/* Cost Summary */}
      {cost_stroops !== undefined && (
        <div className="mt-6 pt-4 border-t-[4px] border-[var(--border-default)]" role="group" aria-label={`Total simulated cost: ${formatStroops(cost_stroops)} (${formatCompact(cost_stroops)} stroops)`}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-slate-900 dark:text-[#c9d1d9]">
              <DollarSign size={16} className="text-sky-700 dark:text-[#00d9ff]" />
              <span className="font-bold text-sm">Total Simulated Cost</span>
              {deltaReport?.costDelta && (
                <DeltaBadge delta={deltaReport.costDelta} unit="stroops" />
              )}
            </div>
            <div className="text-right">
              <span className="font-bold text-sky-700 dark:text-[#00d9ff] text-base">
                {formatStroops(cost_stroops)}
              </span>
              <span className="text-xs text-slate-600 dark:text-[#8b949e] ml-2">
                ({formatCompact(cost_stroops)} stroops)
              </span>
            </div>
          </div>
        </div>
      )}

      <div className="mt-4 pt-4 border-t border-[var(--border-default)]">
        <p className="text-[10px] text-slate-600 dark:text-[#8b949e] leading-tight">
          * Testnet averages are approximate and based on typical Soroban contract executions. Actual values may vary by contract complexity and network conditions.
        </p>
      </div>
    </div>
  );
};
