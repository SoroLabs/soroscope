'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');

const requestExport = require('../requestExport');

test('buildSimulationRequest builds a /analyze payload from form state', () => {
  const request = requestExport.buildSimulationRequest({
    baseUrl: 'http://localhost:8080/',
    contractId: 'CABC123',
    functionName: 'transfer',
    inputs: { to: 'GXYZ', amount: 100, approved: true },
  });

  assert.equal(request.method, 'POST');
  assert.equal(request.url, 'http://localhost:8080/analyze');
  assert.deepEqual(request.payload, {
    contract_id: 'CABC123',
    function_name: 'transfer',
    args: ['GXYZ', '100', 'true'],
  });
});

test('buildSimulationRequest uses /analyze/wasm when wasm bytes are active', () => {
  const request = requestExport.buildSimulationRequest({
    baseUrl: 'https://testnet.api.example',
    functionName: 'mint',
    inputs: { amount: '50' },
    wasmBytes: 'AGFzbQEAAAA=',
  });

  assert.equal(request.url, 'https://testnet.api.example/analyze/wasm');
  assert.deepEqual(request.payload, {
    wasm_bytes: 'AGFzbQEAAAA=',
    function_name: 'mint',
    args: ['50'],
  });
});

test('buildSimulationRequest falls back to the local API URL', () => {
  const request = requestExport.buildSimulationRequest({
    contractId: 'C1',
    functionName: 'balance',
  });
  assert.equal(request.url, 'http://localhost:8080/analyze');
  assert.deepEqual(request.payload.args, []);
});

test('formatRequestJson returns a pretty JSON body identical to the payload', () => {
  const request = requestExport.buildSimulationRequest({
    contractId: 'C1',
    functionName: 'transfer',
    inputs: { amount: 5 },
  });
  const json = requestExport.formatRequestJson(request);
  assert.deepEqual(JSON.parse(json), request.payload);
  assert.ok(json.includes('\n  "contract_id": "C1"'));
});

test('buildCurlCommand produces a runnable curl command with JSON body', () => {
  const request = requestExport.buildSimulationRequest({
    baseUrl: 'http://localhost:8080',
    contractId: 'C1',
    functionName: 'transfer',
    inputs: { note: "it's fine" },
  });
  const curl = requestExport.buildCurlCommand(request);

  assert.ok(curl.startsWith("curl -X POST 'http://localhost:8080/analyze'"));
  assert.ok(curl.includes("-H 'Content-Type: application/json'"));
  assert.ok(curl.includes('--data-raw'));
  assert.ok(curl.includes('\\\n'));
  assert.ok(!curl.includes('Authorization'));
});

test('auth headers and tokens are redacted or omitted from exported output', () => {
  const request = requestExport.buildSimulationRequest({
    baseUrl: 'http://localhost:8080',
    contractId: 'C1',
    functionName: 'transfer',
  });
  const curl = requestExport.buildCurlCommand(request, {
    Authorization: 'Bearer super-secret-token',
    'X-API-Key': 'key-123',
    'X-Request-Id': 'req-1',
  });

  assert.ok(!curl.includes('super-secret-token'));
  assert.ok(!curl.includes('key-123'));
  assert.ok(curl.includes("-H 'X-Request-Id: req-1'"));
  assert.ok(curl.includes(`-H 'Authorization: ${requestExport.REDACTED}'`));
  assert.ok(curl.includes(`-H 'X-Api-Key: ${requestExport.REDACTED}'`));
});

test('sanitizeHeaders never exposes sensitive header values', () => {
  const headers = requestExport.sanitizeHeaders({
    authorization: 'Bearer abc',
    Cookie: 'session=123',
    'Content-Type': 'application/json',
  });
  assert.equal(headers.authorization, '[REDACTED]');
  assert.equal(headers.Cookie, '[REDACTED]');
  assert.equal(headers['Content-Type'], 'application/json');
});

test('single quotes in payload and URL are shell escaped', () => {
  const request = {
    method: 'POST',
    url: "http://localhost:8080/analyze?x='y'",
    headers: { 'Content-Type': 'application/json' },
    payload: { contract_id: "C'1", function_name: 'transfer', args: ["a'b"] },
  };
  const curl = requestExport.buildCurlCommand(request);
  assert.ok(curl.includes("'http://localhost:8080/analyze?x='\\''y'\\'''"));
  assert.ok(curl.includes("C'\\''1"));
});
