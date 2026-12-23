/**
 * Gas baseline delta calculation and export utilities (CommonJS / ES compatible).
 * Used by GasUsageChart and report exporters to compute and serialize
 * regression/improvement deltas against a pinned baseline run.
 */

const GAS_METRIC_DEFINITIONS = [
  { key: 'cpu_instructions', label: 'CPU Instructions', unit: 'instr' },
  { key: 'ram_bytes', label: 'Memory (RAM)', unit: 'bytes' },
  { key: 'ledger_read_bytes', label: 'Ledger Reads', unit: 'bytes' },
  { key: 'ledger_write_bytes', label: 'Ledger Writes', unit: 'bytes' },
  { key: 'transaction_size_bytes', label: 'Transaction Size', unit: 'bytes' },
];

/**
 * Computes absolute and percentage delta for a single gas metric.
 * Higher values represent regressions; lower values represent improvements.
 *
 * @param {number} current
 * @param {number} baseline
 */
function calculateMetricDelta(current, baseline) {
  const safeCurrent = Number.isFinite(current) ? current : 0;
  const safeBaseline = Number.isFinite(baseline) ? baseline : 0;
  const absoluteDelta = safeCurrent - safeBaseline;

  let percentDelta = null;
  if (safeBaseline === 0) {
    percentDelta = safeCurrent === 0 ? 0 : null;
  } else {
    percentDelta = Number(((absoluteDelta / safeBaseline) * 100).toFixed(2));
  }

  let status = 'unchanged';
  if (absoluteDelta > 0) {
    status = 'regression';
  } else if (absoluteDelta < 0) {
    status = 'improvement';
  }

  const sign = absoluteDelta > 0 ? '+' : '';
  const formattedAbsolute = `${sign}${absoluteDelta}`;
  const formattedPercent =
    percentDelta === null
      ? 'N/A'
      : `${percentDelta > 0 ? '+' : ''}${percentDelta.toFixed(1)}%`;

  return {
    current: safeCurrent,
    baseline: safeBaseline,
    absoluteDelta,
    percentDelta,
    status,
    formattedAbsolute,
    formattedPercent,
  };
}

/**
 * Computes deltas across all gas resource metrics (and optional cost_stroops)
 * between a current run and a pinned baseline run.
 */
function calculateGasDeltas(current, baseline) {
  if (!current || !baseline) {
    return null;
  }

  const metrics = GAS_METRIC_DEFINITIONS.map((def) => {
    const delta = calculateMetricDelta(current[def.key], baseline[def.key]);
    return {
      key: def.key,
      label: def.label,
      unit: def.unit,
      ...delta,
    };
  });

  const costDelta =
    current.cost_stroops != null && baseline.cost_stroops != null
      ? calculateMetricDelta(current.cost_stroops, baseline.cost_stroops)
      : null;

  const summary = {
    regressions: metrics.filter((m) => m.status === 'regression').length,
    improvements: metrics.filter((m) => m.status === 'improvement').length,
    unchanged: metrics.filter((m) => m.status === 'unchanged').length,
  };

  return {
    baselineLabel: baseline.label || baseline.id || 'Pinned Baseline',
    metrics,
    costDelta,
    summary,
  };
}

function escapeCsvCell(val) {
  if (val === null || val === undefined) return '';
  const str = String(val);
  if (str.includes(',') || str.includes('"') || str.includes('\n') || str.includes('\r')) {
    return `"${str.replace(/"/g, '""')}"`;
  }
  return str;
}

/**
 * Generates a CSV string containing gas usage and baseline regression deltas.
 */
function formatGasDeltaCsv(current, baseline, options = {}) {
  const deltas = baseline ? calculateGasDeltas(current, baseline) : null;
  const lines = [];

  if (options.runLabel) {
    lines.push(`Run,${escapeCsvCell(options.runLabel)}`);
  }
  if (deltas) {
    lines.push(`Baseline,${escapeCsvCell(deltas.baselineLabel)}`);
    lines.push(
      'Metric,Current,Baseline,Absolute Delta,Percent Delta,Status,Unit'
    );
    for (const m of deltas.metrics) {
      lines.push(
        [
          escapeCsvCell(m.label),
          m.current,
          m.baseline,
          escapeCsvCell(m.formattedAbsolute),
          escapeCsvCell(m.formattedPercent),
          m.status,
          escapeCsvCell(m.unit),
        ].join(',')
      );
    }
    if (deltas.costDelta) {
      lines.push(
        [
          'Total Simulated Cost',
          deltas.costDelta.current,
          deltas.costDelta.baseline,
          escapeCsvCell(deltas.costDelta.formattedAbsolute),
          escapeCsvCell(deltas.costDelta.formattedPercent),
          deltas.costDelta.status,
          'stroops',
        ].join(',')
      );
    }
  } else {
    lines.push('Metric,Current,Unit');
    for (const def of GAS_METRIC_DEFINITIONS) {
      lines.push(
        [
          escapeCsvCell(def.label),
          current && current[def.key] != null ? current[def.key] : 0,
          escapeCsvCell(def.unit),
        ].join(',')
      );
    }
    if (current && current.cost_stroops != null) {
      lines.push(['Total Simulated Cost', current.cost_stroops, 'stroops'].join(','));
    }
  }

  return lines.join('\n');
}

/**
 * Builds a structured JSON export payload including baseline delta data.
 */
function buildGasDeltaExportPayload(current, baseline, options = {}) {
  const deltas = baseline ? calculateGasDeltas(current, baseline) : null;
  return {
    exportedAt: options.exportedAt || new Date().toISOString(),
    runLabel: options.runLabel || 'Current Run',
    baseline: baseline
      ? {
          id: baseline.id || null,
          label: baseline.label || baseline.id || 'Pinned Baseline',
          timestamp: baseline.timestamp || null,
        }
      : null,
    current,
    deltas,
  };
}

module.exports = {
  GAS_METRIC_DEFINITIONS,
  calculateMetricDelta,
  calculateGasDeltas,
  formatGasDeltaCsv,
  buildGasDeltaExportPayload,
};
