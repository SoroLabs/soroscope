/**
 * Machine-readable analysis report exports: JSON, Markdown and SARIF (#1583).
 *
 * Every format is generated from one normalized report object
 * (`buildAnalysisReport`) whose shape is the documented, versioned schema in
 * docs/ANALYSIS_REPORT_SCHEMA.md. Keys are always emitted in the same order
 * and missing values are `null`, never omitted, so diffs between two exports
 * only show real changes.
 *
 * Pure and DOM-free so each format can be unit tested directly.
 */

const REPORT_SCHEMA_ID = 'soroscope.analysis-report';
const REPORT_SCHEMA_VERSION = '1.0.0';
const SARIF_SCHEMA_URI = 'https://json.schemastore.org/sarif-2.1.0.json';
const TOOL_NAME = 'SoroScope';
const TOOL_INFORMATION_URI = 'https://github.com/SoroLabs/soroscope';

const REPORT_FORMATS = Object.freeze({
  json: Object.freeze({ extension: 'json', mimeType: 'application/json', label: 'JSON' }),
  markdown: Object.freeze({ extension: 'md', mimeType: 'text/markdown', label: 'Markdown' }),
  sarif: Object.freeze({ extension: 'sarif', mimeType: 'application/sarif+json', label: 'SARIF' }),
});

const SEVERITIES = ['high', 'medium', 'low', 'info'];

function numberOrNull(value) {
  const n = typeof value === 'string' && value.trim() !== '' ? Number(value) : value;
  return typeof n === 'number' && Number.isFinite(n) ? n : null;
}

function stringOrNull(value) {
  return typeof value === 'string' && value !== '' ? value : null;
}

function isoOrNull(value) {
  if (value === undefined || value === null || value === '') return null;
  const date = value instanceof Date ? value : new Date(value);
  return Number.isNaN(date.getTime()) ? null : date.toISOString();
}

function normalizeSeverity(value) {
  const s = String(value == null ? '' : value).toLowerCase();
  if (SEVERITIES.includes(s)) return s;
  if (s === 'critical' || s === 'error') return 'high';
  if (s === 'warning' || s === 'moderate') return 'medium';
  return 'info';
}

function slug(value) {
  return String(value == null ? '' : value)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/** Values in `inputs` are kept as JSON-safe data (bigints become strings). */
function jsonSafe(value) {
  return JSON.parse(JSON.stringify(value === undefined ? null : value, (_k, v) => (typeof v === 'bigint' ? v.toString() : v)));
}

/** Gas golfing suggestions (or any similar findings) → schema findings. */
function normalizeFindings(findings) {
  return (Array.isArray(findings) ? findings : []).map((finding, index) => {
    const title = stringOrNull(finding && finding.title) || `Finding ${index + 1}`;
    const ruleId = stringOrNull(finding && (finding.ruleId || finding.pattern_type)) || slug(title) || `finding-${index + 1}`;
    return {
      id: stringOrNull(finding && finding.id) || `${ruleId}-${index + 1}`,
      ruleId,
      category: stringOrNull(finding && finding.category) || 'gas',
      severity: normalizeSeverity(finding && finding.severity),
      title,
      description: stringOrNull(finding && finding.description),
      recommendation: stringOrNull(finding && finding.recommendation),
      location: stringOrNull(finding && finding.location),
      gasSavedEstimate: numberOrNull(finding && (finding.gasSavedEstimate ?? finding.gas_saved_estimate)),
    };
  });
}

/**
 * Normalize a simulation result into the stable report schema.
 *
 * @param {object} result       InvocationResult
 * @param {object} [metadata]   { contractId, network, wasmHash, protocolVersion, signature, toolVersion, generatedAt }
 * @param {Array}  [findings]   gas golfing suggestions or similar
 */
function buildAnalysisReport(result, metadata = {}, findings = []) {
  const r = result || {};
  const cost = r.analysisReport || r.resourceCost || {};
  return {
    schema: REPORT_SCHEMA_ID,
    schemaVersion: REPORT_SCHEMA_VERSION,
    generatedAt: isoOrNull(metadata.generatedAt) || new Date().toISOString(),
    tool: {
      name: TOOL_NAME,
      version: stringOrNull(metadata.toolVersion) || 'dev',
    },
    contract: {
      id: stringOrNull(metadata.contractId),
      network: stringOrNull(metadata.network),
      wasmHash: stringOrNull(metadata.wasmHash),
      protocolVersion: numberOrNull(metadata.protocolVersion),
    },
    simulation: {
      functionName: stringOrNull(r.functionName),
      inputs: jsonSafe(r.inputs || {}),
      success: Boolean(r.success),
      timestamp: isoOrNull(r.timestamp),
      simulationId: stringOrNull(r.simulationId),
      error: stringOrNull(r.error),
      errorType: stringOrNull(r.errorType),
      signature: stringOrNull(metadata.signature),
    },
    costs: {
      cpuInstructions: numberOrNull(cost.cpu_instructions),
      ramBytes: numberOrNull(cost.ram_bytes),
      ledgerReadBytes: numberOrNull(cost.ledger_read_bytes),
      ledgerWriteBytes: numberOrNull(cost.ledger_write_bytes),
      transactionSizeBytes: numberOrNull(cost.transaction_size_bytes),
      costStroops: numberOrNull(cost.cost_stroops),
    },
    findings: normalizeFindings(findings),
  };
}

function generateJsonReport(report) {
  return `${JSON.stringify(report, null, 2)}\n`;
}

function mdCell(value) {
  if (value === null || value === undefined) return '—';
  return String(value).replace(/\|/g, '\\|').replace(/\r?\n/g, ' ');
}

function formatNumber(value) {
  return value === null ? '—' : value.toLocaleString('en-US');
}

function generateMarkdownReport(report) {
  const { contract, simulation, costs, findings } = report;
  const lines = [
    `# ${TOOL_NAME} analysis report`,
    '',
    `- **Schema:** \`${report.schema}\` v${report.schemaVersion}`,
    `- **Generated:** ${report.generatedAt}`,
    `- **Tool:** ${report.tool.name} ${report.tool.version}`,
    '',
    '## Contract',
    '',
    '| Field | Value |',
    '| --- | --- |',
    `| Contract ID | ${mdCell(contract.id)} |`,
    `| Network | ${mdCell(contract.network)} |`,
    `| WASM hash | ${mdCell(contract.wasmHash)} |`,
    `| Protocol version | ${mdCell(contract.protocolVersion)} |`,
    '',
    '## Simulation',
    '',
    '| Field | Value |',
    '| --- | --- |',
    `| Function | ${mdCell(simulation.functionName)} |`,
    `| Status | ${simulation.success ? 'Success' : 'Failed'} |`,
    `| Timestamp | ${mdCell(simulation.timestamp)} |`,
    `| Simulation ID | ${mdCell(simulation.simulationId)} |`,
  ];
  if (simulation.error) lines.push(`| Error | ${mdCell(simulation.errorType ? `${simulation.errorType}: ${simulation.error}` : simulation.error)} |`);
  lines.push('', '### Inputs', '', '```json', JSON.stringify(simulation.inputs, null, 2), '```', '');
  lines.push(
    '## Resource costs',
    '',
    '| Metric | Value |',
    '| --- | ---: |',
    `| CPU instructions | ${formatNumber(costs.cpuInstructions)} |`,
    `| RAM (bytes) | ${formatNumber(costs.ramBytes)} |`,
    `| Ledger read (bytes) | ${formatNumber(costs.ledgerReadBytes)} |`,
    `| Ledger write (bytes) | ${formatNumber(costs.ledgerWriteBytes)} |`,
    `| Transaction size (bytes) | ${formatNumber(costs.transactionSizeBytes)} |`,
    `| Fee (stroops) | ${formatNumber(costs.costStroops)} |`,
    '',
    `## Findings (${findings.length})`,
    '',
  );
  if (findings.length === 0) {
    lines.push('No findings.', '');
  } else {
    lines.push('| Severity | Rule | Finding | Location | Est. gas saved |', '| --- | --- | --- | --- | ---: |');
    for (const f of findings) {
      lines.push(`| ${f.severity} | ${mdCell(f.ruleId)} | ${mdCell(f.title)} | ${mdCell(f.location)} | ${f.gasSavedEstimate === null ? '—' : formatNumber(f.gasSavedEstimate)} |`);
    }
    lines.push('');
    for (const f of findings) {
      if (!f.description && !f.recommendation) continue;
      lines.push(`### ${f.title}`, '');
      if (f.description) lines.push(f.description, '');
      if (f.recommendation) lines.push(`**Recommendation:** ${f.recommendation}`, '');
    }
  }
  return `${lines.join('\n').replace(/\n+$/, '')}\n`;
}

const SARIF_LEVELS = { high: 'error', medium: 'warning', low: 'note', info: 'note' };

/** SARIF 2.1.0 log with one rule per distinct finding rule id. */
function generateSarifReport(report) {
  const rules = [];
  const ruleIndex = new Map();
  for (const f of report.findings) {
    if (ruleIndex.has(f.ruleId)) continue;
    ruleIndex.set(f.ruleId, rules.length);
    const rule = {
      id: f.ruleId,
      name: f.title,
      shortDescription: { text: f.title },
      defaultConfiguration: { level: SARIF_LEVELS[f.severity] },
      properties: { category: f.category },
    };
    if (f.description) rule.fullDescription = { text: f.description };
    if (f.recommendation) rule.help = { text: f.recommendation };
    rules.push(rule);
  }

  const artifactUri = report.contract.id ? `contract/${report.contract.id}` : 'contract.wasm';
  const results = report.findings.map((f) => {
    const location = { physicalLocation: { artifactLocation: { uri: artifactUri } } };
    if (f.location) location.logicalLocations = [{ fullyQualifiedName: f.location }];
    const result = {
      ruleId: f.ruleId,
      ruleIndex: ruleIndex.get(f.ruleId),
      level: SARIF_LEVELS[f.severity],
      message: { text: f.description ? `${f.title}: ${f.description}` : f.title },
      locations: [location],
      properties: { severity: f.severity, gasSavedEstimate: f.gasSavedEstimate },
    };
    return result;
  });

  const log = {
    $schema: SARIF_SCHEMA_URI,
    version: '2.1.0',
    runs: [
      {
        tool: {
          driver: {
            name: TOOL_NAME,
            version: report.tool.version,
            informationUri: TOOL_INFORMATION_URI,
            rules,
          },
        },
        results,
        properties: {
          reportSchema: report.schema,
          reportSchemaVersion: report.schemaVersion,
          contractId: report.contract.id,
          network: report.contract.network,
          functionName: report.simulation.functionName,
          costs: report.costs,
        },
      },
    ],
  };
  return `${JSON.stringify(log, null, 2)}\n`;
}

/** `soroscope-report-<contract>-<function>-<YYYYMMDD-HHMMSS>.<ext>`, filesystem safe. */
function buildReportFilename(report, format) {
  const spec = REPORT_FORMATS[format];
  if (!spec) throw new Error(`Unknown report format: ${format}`);
  const contract = report.contract.id ? slug(report.contract.id).slice(0, 8) : 'wasm';
  const fn = slug(report.simulation.functionName) || 'simulation';
  const stamp = (report.generatedAt || new Date().toISOString()).replace(/\.\d+Z$/, 'Z').replace(/[-:]/g, '').replace('T', '-').replace('Z', '');
  return `soroscope-report-${contract}-${fn}-${stamp}.${spec.extension}`;
}

/** Content, filename and MIME type for a format. */
function renderReport(report, format) {
  const spec = REPORT_FORMATS[format];
  if (!spec) throw new Error(`Unknown report format: ${format}`);
  const content =
    format === 'json' ? generateJsonReport(report) : format === 'markdown' ? generateMarkdownReport(report) : generateSarifReport(report);
  return { content, filename: buildReportFilename(report, format), mimeType: spec.mimeType };
}

module.exports = {
  REPORT_FORMATS,
  REPORT_SCHEMA_ID,
  REPORT_SCHEMA_VERSION,
  SARIF_SCHEMA_URI,
  buildAnalysisReport,
  buildReportFilename,
  generateJsonReport,
  generateMarkdownReport,
  generateSarifReport,
  normalizeFindings,
  renderReport,
};
