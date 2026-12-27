const test = require('node:test');
const assert = require('node:assert/strict');

const {
  calculateMetricDelta,
  calculateGasDeltas,
  formatGasDeltaCsv,
  buildGasDeltaExportPayload,
} = require('../lib/export/gasDelta');

test('calculateMetricDelta: identifies regression when current > baseline', () => {
  const delta = calculateMetricDelta(12_000_000, 10_000_000);
  assert.equal(delta.absoluteDelta, 2_000_000);
  assert.equal(delta.percentDelta, 20);
  assert.equal(delta.status, 'regression');
  assert.equal(delta.formattedAbsolute, '+2000000');
  assert.equal(delta.formattedPercent, '+20.0%');
});

test('calculateMetricDelta: identifies improvement when current < baseline', () => {
  const delta = calculateMetricDelta(750, 1000);
  assert.equal(delta.absoluteDelta, -250);
  assert.equal(delta.percentDelta, -25);
  assert.equal(delta.status, 'improvement');
  assert.equal(delta.formattedAbsolute, '-250');
  assert.equal(delta.formattedPercent, '-25.0%');
});

test('calculateMetricDelta: identifies unchanged when current === baseline', () => {
  const delta = calculateMetricDelta(512_000, 512_000);
  assert.equal(delta.absoluteDelta, 0);
  assert.equal(delta.percentDelta, 0);
  assert.equal(delta.status, 'unchanged');
  assert.equal(delta.formattedAbsolute, '0');
  assert.equal(delta.formattedPercent, '0.0%');
});

test('calculateMetricDelta: handles zero baseline safely', () => {
  const zeroBoth = calculateMetricDelta(0, 0);
  assert.equal(zeroBoth.percentDelta, 0);
  assert.equal(zeroBoth.status, 'unchanged');
  assert.equal(zeroBoth.formattedPercent, '0.0%');

  const regFromZero = calculateMetricDelta(500, 0);
  assert.equal(regFromZero.absoluteDelta, 500);
  assert.equal(regFromZero.percentDelta, null);
  assert.equal(regFromZero.status, 'regression');
  assert.equal(regFromZero.formattedPercent, 'N/A');
});

test('calculateGasDeltas: computes all resource metrics, cost delta, and summary', () => {
  const current = {
    cpu_instructions: 4_000_000, // +1M regression
    ram_bytes: 400_000, // -100K improvement
    ledger_read_bytes: 2_048, // unchanged
    ledger_write_bytes: 1_536, // +512 regression
    transaction_size_bytes: 500, // -100 improvement
    cost_stroops: 60_000, // +10K regression
  };
  const baseline = {
    id: 'run-1',
    label: 'v1.0 Baseline',
    cpu_instructions: 3_000_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
    cost_stroops: 50_000,
  };

  const report = calculateGasDeltas(current, baseline);
  assert.ok(report);
  assert.equal(report.baselineLabel, 'v1.0 Baseline');
  assert.equal(report.metrics.length, 5);
  assert.deepEqual(report.summary, {
    regressions: 2,
    improvements: 2,
    unchanged: 1,
  });

  const cpu = report.metrics.find((m) => m.key === 'cpu_instructions');
  assert.equal(cpu.absoluteDelta, 1_000_000);
  assert.equal(cpu.status, 'regression');

  const ram = report.metrics.find((m) => m.key === 'ram_bytes');
  assert.equal(ram.absoluteDelta, -100_000);
  assert.equal(ram.percentDelta, -20);
  assert.equal(ram.status, 'improvement');

  assert.ok(report.costDelta);
  assert.equal(report.costDelta.absoluteDelta, 10_000);
  assert.equal(report.costDelta.percentDelta, 20);
  assert.equal(report.costDelta.status, 'regression');
});

test('calculateGasDeltas: returns null when baseline is cleared/missing', () => {
  const current = {
    cpu_instructions: 100,
    ram_bytes: 100,
    ledger_read_bytes: 100,
    ledger_write_bytes: 100,
    transaction_size_bytes: 100,
  };
  assert.equal(calculateGasDeltas(current, null), null);
  assert.equal(calculateGasDeltas(current, undefined), null);
});

test('formatGasDeltaCsv: includes baseline and delta columns when baseline is pinned', () => {
  const current = {
    cpu_instructions: 3_600_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
    cost_stroops: 55_000,
  };
  const baseline = {
    id: 'base-1',
    label: 'Release 0.9',
    cpu_instructions: 3_000_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
    cost_stroops: 50_000,
  };

  const csv = formatGasDeltaCsv(current, baseline, { runLabel: 'PR #42' });
  assert.ok(csv.includes('Run,PR #42'));
  assert.ok(csv.includes('Baseline,Release 0.9'));
  assert.ok(
    csv.includes('Metric,Current,Baseline,Absolute Delta,Percent Delta,Status,Unit')
  );
  assert.ok(
    csv.includes('CPU Instructions,3600000,3000000,+600000,+20.0%,regression,instr')
  );
  assert.ok(
    csv.includes('Total Simulated Cost,55000,50000,+5000,+10.0%,regression,stroops')
  );
});

test('formatGasDeltaCsv: omits delta columns when no baseline is pinned', () => {
  const current = {
    cpu_instructions: 3_000_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
  };
  const csv = formatGasDeltaCsv(current, null);
  assert.ok(csv.includes('Metric,Current,Unit'));
  assert.ok(!csv.includes('Absolute Delta'));
});

test('buildGasDeltaExportPayload: returns structured payload with deltas', () => {
  const current = {
    cpu_instructions: 2_000_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
  };
  const baseline = {
    id: 'b-1',
    label: 'Main',
    cpu_instructions: 2_500_000,
    ram_bytes: 500_000,
    ledger_read_bytes: 2_048,
    ledger_write_bytes: 1_024,
    transaction_size_bytes: 600,
  };

  const payload = buildGasDeltaExportPayload(current, baseline, {
    runLabel: 'Optimized',
    exportedAt: '2026-12-20T00:00:00.000Z',
  });

  assert.equal(payload.exportedAt, '2026-12-20T00:00:00.000Z');
  assert.equal(payload.runLabel, 'Optimized');
  assert.equal(payload.baseline.label, 'Main');
  assert.equal(payload.deltas.summary.improvements, 1);
});
