'use strict';

/**
 * Builds reproducible JSON / cURL exports of a simulation request (#1603).
 *
 * Auth headers are never included in exported output; sensitive header values
 * are redacted to `[REDACTED]` if explicitly passed in.
 */

const DEFAULT_API_BASE_URL = 'http://localhost:8080';
const REDACTED = '[REDACTED]';
const SENSITIVE_HEADER_PATTERN =
  /^(authorization|proxy-authorization|cookie|set-cookie|x-api-key|x-auth-token|x-access-token)$/i;

function normalizeBaseUrl(baseUrl) {
  const trimmed = String(baseUrl || '').trim();
  return (trimmed || DEFAULT_API_BASE_URL).replace(/\/+$/, '');
}

function serializeArgument(value) {
  if (typeof value === 'string') return value;
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  if (value === null || value === undefined) return '';
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

function serializeInputs(inputs) {
  if (!inputs || typeof inputs !== 'object') return [];
  return Object.values(inputs).map(serializeArgument);
}

function buildSimulationRequest(options) {
  const opts = options || {};
  const baseUrl = normalizeBaseUrl(opts.baseUrl);
  const functionName = String(opts.functionName || '');
  const args = serializeInputs(opts.inputs);
  const wasmBytes = opts.wasmBytes;

  if (wasmBytes) {
    return {
      method: 'POST',
      url: `${baseUrl}/analyze/wasm`,
      headers: { 'Content-Type': 'application/json' },
      payload: {
        wasm_bytes: String(wasmBytes),
        function_name: functionName,
        args,
      },
    };
  }

  return {
    method: 'POST',
    url: `${baseUrl}/analyze`,
    headers: { 'Content-Type': 'application/json' },
    payload: {
      contract_id: String(opts.contractId || ''),
      function_name: functionName,
      args,
    },
  };
}

function sanitizeHeaders(headers) {
  const source = headers || {};
  const safe = {};
  for (const [key, value] of Object.entries(source)) {
    if (value === undefined || value === null) continue;
    safe[key] = SENSITIVE_HEADER_PATTERN.test(key) ? REDACTED : String(value);
  }
  return safe;
}

function formatRequestJson(request) {
  const req = request || {};
  const output = { ...(req.payload || {}) };
  return JSON.stringify(output, null, 2);
}

function shellQuote(value) {
  return `'${String(value).replace(/'/g, "'\\''")}'`;
}

function buildCurlCommand(request, extraHeaders) {
  const req = request || {};
  const headers = sanitizeHeaders({ ...(req.headers || {}), ...(extraHeaders || {}) });
  const method = String(req.method || 'POST').toUpperCase();
  const lines = [`curl -X ${method} ${shellQuote(req.url || '')}`];
  for (const [key, value] of Object.entries(headers)) {
    lines.push(`  -H ${shellQuote(`${key}: ${value}`)}`);
  }
  lines.push(`  --data-raw ${shellQuote(JSON.stringify(req.payload || {}))}`);
  return lines.join(' \\\n');
}

module.exports = {
  DEFAULT_API_BASE_URL,
  REDACTED,
  normalizeBaseUrl,
  serializeInputs,
  buildSimulationRequest,
  sanitizeHeaders,
  formatRequestJson,
  buildCurlCommand,
};
