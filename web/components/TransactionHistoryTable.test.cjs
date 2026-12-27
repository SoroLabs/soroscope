const test = require('node:test');
const assert = require('node:assert/strict');

const {
  DEFAULT_HISTORY_FILTERS,
  filterHistoryRecords,
  buildReplayPayload,
  loadSessionHistoryFilters,
  saveSessionHistoryFilters,
  clearSessionHistoryFilters,
  saveReplayPayload,
  loadReplayPayload,
} = require('../lib/historyStorage');

function createMockStorage() {
  const store = new Map();
  return {
    getItem: (k) => (store.has(k) ? store.get(k) : null),
    setItem: (k, v) => store.set(k, String(v)),
    removeItem: (k) => store.delete(k),
  };
}

const SAMPLE_RECORDS = [
  {
    hash: 'tx-001',
    contractId: 'CALPHA111111',
    functionName: 'transfer',
    status: 'success',
    timestamp: Date.parse('2026-11-10T10:00:00.000Z'),
    fee: '0.00120',
    inputs: { from: 'GALICE', to: 'GBOB', amount: 100 },
  },
  {
    hash: 'tx-002',
    contractId: 'CBETA222222',
    functionName: 'mint',
    status: 'failed',
    timestamp: Date.parse('2026-11-15T14:30:00.000Z'),
    fee: '0.00210',
    error: 'HostError: Error(Contract, #1) Unauthorized',
    inputs: { to: 'GBOB', amount: 5000 },
  },
  {
    hash: 'tx-003',
    contractId: 'CALPHA111111',
    functionName: 'swap',
    status: 'pending',
    timestamp: Date.parse('2026-11-20T09:15:00.000Z'),
    fee: '0.00300',
    inputs: { tokenIn: 'USDC', tokenOut: 'XLM' },
  },
];

test('filterHistoryRecords: filters by status, contract, function, and date range', () => {
  const byContract = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    contract: 'alpha',
  });
  assert.deepEqual(
    byContract.map((r) => r.hash),
    ['tx-001', 'tx-003']
  );

  const byDateRange = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    dateFrom: '2026-11-12',
    dateTo: '2026-11-18',
  });
  assert.deepEqual(
    byDateRange.map((r) => r.hash),
    ['tx-002']
  );

  const combined = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    status: 'success',
    contract: 'CALPHA',
    functionName: 'trans',
    dateFrom: '2026-11-01',
    dateTo: '2026-11-15',
  });
  assert.deepEqual(
    combined.map((r) => r.hash),
    ['tx-001']
  );
});

test('filterHistoryRecords: searches across contract, function, and error text', () => {
  const byError = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    searchQuery: 'unauthorized',
  });
  assert.deepEqual(
    byError.map((r) => r.hash),
    ['tx-002']
  );

  const byContract = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    searchQuery: 'cbeta',
  });
  assert.deepEqual(
    byContract.map((r) => r.hash),
    ['tx-002']
  );

  const byFunction = filterHistoryRecords(SAMPLE_RECORDS, {
    ...DEFAULT_HISTORY_FILTERS,
    searchQuery: 'swap',
  });
  assert.deepEqual(
    byFunction.map((r) => r.hash),
    ['tx-003']
  );
});

test('filterHistoryRecords: scales cleanly with 150+ entries', () => {
  const largeHistory = Array.from({ length: 150 }, (_, i) => ({
    hash: `tx-${String(i).padStart(4, '0')}`,
    contractId: i % 3 === 0 ? 'CCONTRACT_A' : 'CCONTRACT_B',
    functionName: i % 2 === 0 ? 'transfer' : 'mint',
    status: i % 5 === 0 ? 'failed' : 'success',
    timestamp: Date.parse('2026-11-01T00:00:00.000Z') + i * 3600_000,
    error: i % 5 === 0 ? 'InsufficientBalance' : undefined,
  }));

  const failedA = filterHistoryRecords(largeHistory, {
    ...DEFAULT_HISTORY_FILTERS,
    status: 'failed',
    contract: 'CCONTRACT_A',
    searchQuery: 'insufficient',
  });
  // Indices divisible by both 3 and 5 => 0, 15, 30, ..., 135 (10 items)
  assert.equal(failedA.length, 10);
});

test('buildReplayPayload: restores contractId, functionName, and cloned inputs', () => {
  const payload = buildReplayPayload(SAMPLE_RECORDS[0]);
  assert.ok(payload);
  assert.equal(payload.contractId, 'CALPHA111111');
  assert.equal(payload.functionName, 'transfer');
  assert.deepEqual(payload.inputs, { from: 'GALICE', to: 'GBOB', amount: 100 });
  assert.equal(payload.sourceHash, 'tx-001');

  // Ensure inputs object is cloned so mutating form state doesn't mutate history
  payload.inputs.amount = 999;
  assert.equal(SAMPLE_RECORDS[0].inputs.amount, 100);
});

test('session filter persistence: saves, loads, and clears filters in session storage', () => {
  const storage = createMockStorage();
  const filters = {
    status: 'failed',
    contract: 'CBETA',
    functionName: 'mint',
    dateFrom: '2026-11-01',
    dateTo: '2026-11-30',
    searchQuery: 'Unauthorized',
  };

  assert.equal(saveSessionHistoryFilters(filters, storage), true);
  assert.deepEqual(loadSessionHistoryFilters(storage), filters);

  assert.equal(clearSessionHistoryFilters(storage), true);
  assert.deepEqual(loadSessionHistoryFilters(storage), DEFAULT_HISTORY_FILTERS);
});

test('replay payload persistence: saves and loads replay payload in session storage', () => {
  const storage = createMockStorage();
  const payload = buildReplayPayload(SAMPLE_RECORDS[1]);
  assert.equal(saveReplayPayload(payload, storage), true);
  assert.deepEqual(loadReplayPayload(storage), payload);
});
