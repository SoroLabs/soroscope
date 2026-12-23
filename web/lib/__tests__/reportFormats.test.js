// reportFormats.test.js — JSON / Markdown / SARIF report exports (#1583)
// Runs with: node --test lib/__tests__/reportFormats.test.js

const test = require('node:test');
const assert = require('node:assert/strict');

const {
  REPORT_SCHEMA_ID,
  REPORT_SCHEMA_VERSION,
  SARIF_SCHEMA_URI,
  buildAnalysisReport,
  buildReportFilename,
  generateJsonReport,
  generateMarkdownReport,
  generateSarifReport,
  renderReport,
} = require('../reportFormats.js');

const CONTRACT = 'CAEZJVJ4N7P7GRUVD5NG5LYYH23AQHJUKQEUHW54LR5PGQX3V7FXD7Q';
const GENERATED_AT = '2026-01-01T12:00:00.000Z';

const result = {
  id: 'inv-1',
  functionName: 'transfer',
  inputs: { to: 'GABC', amount: 5000000n },
  timestamp: Date.parse('2026-01-01T11:59:58Z'),
  success: true,
  simulationId: 'sim-42',
  analysisReport: {
    cpu_instructions: 14500000,
    ram_bytes: 2097152,
    ledger_read_bytes: 4096,
    ledger_write_bytes: 1024,
    transaction_size_bytes: 640,
    cost_stroops: 50000,
  },
};

const suggestions = [
  {
    id: 's1',
    title: 'Redundant storage read',
    severity: 'high',
    description: 'The same key is read twice.',
    recommendation: 'Cache the value | reuse it.',
    location: 'transfer',
    pattern_type: 'redundant-storage-read',
    gas_saved_estimate: 1200,
  },
  { id: 's2', title: 'Large instance storage', severity: 'medium' },
  { id: 's3', title: 'Another redundant read', severity: 'high', pattern_type: 'redundant-storage-read' },
  { id: 's4', title: 'Odd severity', severity: 'critical' },
];

const metadata = { contractId: CONTRACT, network: 'testnet', toolVersion: '1.4.0', generatedAt: GENERATED_AT };
const report = buildAnalysisReport(result, metadata, suggestions);

test('the report has the documented top-level shape, in a fixed key order', () => {
  assert.deepEqual(Object.keys(report), ['schema', 'schemaVersion', 'generatedAt', 'tool', 'contract', 'simulation', 'costs', 'findings']);
  assert.equal(report.schema, REPORT_SCHEMA_ID);
  assert.equal(report.schemaVersion, REPORT_SCHEMA_VERSION);
  assert.match(REPORT_SCHEMA_VERSION, /^\d+\.\d+\.\d+$/);
  assert.deepEqual(Object.keys(report.contract), ['id', 'network', 'wasmHash', 'protocolVersion']);
  assert.deepEqual(Object.keys(report.simulation), ['functionName', 'inputs', 'success', 'timestamp', 'simulationId', 'error', 'errorType', 'signature']);
  assert.deepEqual(Object.keys(report.costs), ['cpuInstructions', 'ramBytes', 'ledgerReadBytes', 'ledgerWriteBytes', 'transactionSizeBytes', 'costStroops']);
  assert.deepEqual(Object.keys(report.findings[0]), ['id', 'ruleId', 'category', 'severity', 'title', 'description', 'recommendation', 'location', 'gasSavedEstimate']);
});

test('values are normalized: costs, timestamps, bigints, nulls', () => {
  assert.equal(report.costs.cpuInstructions, 14500000);
  assert.equal(report.costs.costStroops, 50000);
  assert.equal(report.simulation.timestamp, '2026-01-01T11:59:58.000Z');
  assert.equal(report.simulation.inputs.amount, '5000000');
  assert.equal(report.contract.wasmHash, null);
  assert.equal(report.simulation.error, null);
});

test('missing data yields nulls, never missing keys', () => {
  const empty = buildAnalysisReport({ functionName: 'x', success: false, error: 'boom' }, { generatedAt: GENERATED_AT });
  assert.equal(empty.contract.id, null);
  assert.equal(empty.costs.ramBytes, null);
  assert.equal(empty.simulation.error, 'boom');
  assert.deepEqual(empty.findings, []);
  assert.deepEqual(Object.keys(empty), Object.keys(report));
});

test('findings: rule ids and severities are normalized', () => {
  assert.equal(report.findings[0].ruleId, 'redundant-storage-read');
  assert.equal(report.findings[0].gasSavedEstimate, 1200);
  assert.equal(report.findings[1].ruleId, 'large-instance-storage');
  assert.equal(report.findings[3].severity, 'high');
});

test('the same input always produces the same JSON', () => {
  const again = buildAnalysisReport(result, metadata, suggestions);
  assert.equal(generateJsonReport(again), generateJsonReport(report));
  assert.deepEqual(JSON.parse(generateJsonReport(report)), report);
});

test('Markdown contains every section and escapes table cells', () => {
  const md = generateMarkdownReport(report);
  for (const heading of ['# SoroScope analysis report', '## Contract', '## Simulation', '### Inputs', '## Resource costs', '## Findings (4)']) {
    assert.ok(md.includes(heading), heading);
  }
  assert.ok(md.includes(`| Contract ID | ${CONTRACT} |`));
  assert.ok(md.includes('| CPU instructions | 14,500,000 |'));
  assert.ok(md.includes('**Recommendation:** Cache the value | reuse it.'));
  assert.ok(md.includes('| WASM hash | — |'));
  assert.ok(md.endsWith('\n') && !md.endsWith('\n\n'));
});

test('Markdown without findings says so', () => {
  const md = generateMarkdownReport(buildAnalysisReport(result, metadata, []));
  assert.ok(md.includes('## Findings (0)'));
  assert.ok(md.includes('No findings.'));
});

test('SARIF meets the basic 2.1.0 schema expectations', () => {
  const sarif = JSON.parse(generateSarifReport(report));
  assert.equal(sarif.$schema, SARIF_SCHEMA_URI);
  assert.equal(sarif.version, '2.1.0');
  assert.equal(sarif.runs.length, 1);
  const [run] = sarif.runs;
  assert.equal(run.tool.driver.name, 'SoroScope');
  assert.equal(run.tool.driver.version, '1.4.0');
  assert.ok(run.tool.driver.informationUri.startsWith('https://'));

  // One rule per distinct rule id; every result points at a real rule.
  const ruleIds = run.tool.driver.rules.map((r) => r.id);
  assert.equal(new Set(ruleIds).size, ruleIds.length);
  assert.equal(ruleIds.length, 3);
  assert.equal(run.results.length, 4);
  for (const r of run.results) {
    assert.ok(Number.isInteger(r.ruleIndex));
    assert.equal(run.tool.driver.rules[r.ruleIndex].id, r.ruleId);
    assert.ok(['error', 'warning', 'note', 'none'].includes(r.level));
    assert.equal(typeof r.message.text, 'string');
    assert.ok(r.message.text.length > 0);
    assert.ok(r.locations.length >= 1);
    assert.equal(typeof r.locations[0].physicalLocation.artifactLocation.uri, 'string');
  }
  for (const rule of run.tool.driver.rules) {
    assert.equal(typeof rule.shortDescription.text, 'string');
    assert.ok(['error', 'warning', 'note', 'none'].includes(rule.defaultConfiguration.level));
  }
});

test('SARIF maps severities to levels and carries locations', () => {
  const run = JSON.parse(generateSarifReport(report)).runs[0];
  assert.deepEqual(run.results.map((r) => r.level), ['error', 'warning', 'error', 'error']);
  assert.deepEqual(run.results[0].locations[0].logicalLocations, [{ fullyQualifiedName: 'transfer' }]);
  assert.equal(run.results[0].locations[0].physicalLocation.artifactLocation.uri, `contract/${CONTRACT}`);
  assert.equal(run.properties.costs.cpuInstructions, 14500000);
});

test('a report without findings is still a valid SARIF log', () => {
  const run = JSON.parse(generateSarifReport(buildAnalysisReport(result, metadata, []))).runs[0];
  assert.deepEqual(run.results, []);
  assert.deepEqual(run.tool.driver.rules, []);
});

test('file names follow the convention for each format', () => {
  assert.equal(buildReportFilename(report, 'json'), 'soroscope-report-caezjvj4-transfer-20260101-120000.json');
  assert.equal(buildReportFilename(report, 'markdown'), 'soroscope-report-caezjvj4-transfer-20260101-120000.md');
  assert.equal(buildReportFilename(report, 'sarif'), 'soroscope-report-caezjvj4-transfer-20260101-120000.sarif');
  const wasm = buildAnalysisReport({ functionName: 'Do Thing!', success: true }, { generatedAt: GENERATED_AT });
  assert.equal(buildReportFilename(wasm, 'json'), 'soroscope-report-wasm-do-thing-20260101-120000.json');
  assert.throws(() => buildReportFilename(report, 'pdf'), /Unknown report format/);
});

test('renderReport returns content, filename and MIME type', () => {
  const { content, filename, mimeType } = renderReport(report, 'sarif');
  assert.equal(mimeType, 'application/sarif+json');
  assert.ok(filename.endsWith('.sarif'));
  assert.equal(JSON.parse(content).version, '2.1.0');
  assert.equal(renderReport(report, 'markdown').mimeType, 'text/markdown');
});

test('exportAnalysisReport (CommonJS build) returns the generated file without a browser', () => {
  const { exportAnalysisReport } = require('../exportReport.js');
  const out = exportAnalysisReport(result, 'json', metadata, suggestions);
  assert.equal(out.filename, 'soroscope-report-caezjvj4-transfer-20260101-120000.json');
  assert.equal(JSON.parse(out.content).schema, REPORT_SCHEMA_ID);
});
