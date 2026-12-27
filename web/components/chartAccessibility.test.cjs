// chartAccessibility.test.cjs — static accessibility checks for chart components
// Runs with: node --test ./components/chartAccessibility.test.cjs

'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const gasChart = fs.readFileSync(path.join(__dirname, 'GasUsageChart.tsx'), 'utf8');
const heatmap = fs.readFileSync(path.join(__dirname, 'ResourceHeatmap.tsx'), 'utf8');

test('GasUsageChart exposes an accessible region label and table fallback', () => {
  assert.match(gasChart, /role="region"/);
  assert.match(gasChart, /aria-label="Gas usage versus testnet averages"/);
  assert.match(gasChart, /<table className="sr-only">/);
  assert.match(gasChart, /aria-hidden="true" className="w-3 h-3 rounded-sm"/);
  assert.match(gasChart, /role="group"/);
  assert.match(gasChart, /testnet average \$\{formatCompact/);
});

test('GasUsageChart legend keeps text labels beside colour swatches', () => {
  assert.match(gasChart, />Simulated</);
  assert.match(gasChart, />Testnet Avg</);
  assert.match(gasChart, /aria-label="Chart legend"/);
});

test('ResourceHeatmap exposes tab semantics and labelled regions', () => {
  assert.match(heatmap, /role="region"/);
  assert.match(heatmap, /aria-label="Resource execution analytics"/);
  assert.match(heatmap, /role="tablist"/);
  assert.match(heatmap, /role="tab"/);
  assert.match(heatmap, /aria-selected=\{activeTab === tab\.key\}/);
  assert.match(heatmap, /role="tabpanel"/);
  assert.match(heatmap, /role="img"[\s\S]*aria-label=\{`\$\{label\}, \$\{sublabel\}: \$\{pct\.toFixed\(1\)\}% of budget used`\}/);
});

test('ResourceHeatmap includes a screen-reader summary table with numeric values', () => {
  const start = heatmap.indexOf('Screen-reader summary table fallback');
  assert.ok(start > -1, 'summary table comment should exist');
  const section = heatmap.slice(start, start + 2500);
  assert.match(section, /className="sr-only"/);
  assert.match(section, /<caption>Resource execution summary<\/caption>/);
  assert.match(section, /CPU instructions/);
  assert.match(section, /Memory \(RAM\)/);
  assert.match(section, /Ledger reads/);
  assert.match(section, /Ledger writes/);
  assert.match(section, /Transaction size/);
  assert.match(section, /Estimated fee/);
});

test('ResourceHeatmap footprint buttons and decorative SVGs are labelled', () => {
  assert.match(heatmap, /aria-label=\{`Touched key \$\{formatKey\(item\.key\)\}/);
  assert.match(heatmap, /<svg aria-hidden="true"/);
});
