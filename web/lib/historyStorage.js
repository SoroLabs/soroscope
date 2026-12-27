/**
 * Simulation history filtering, session filter persistence, and replay helpers
 * (CommonJS / ES compatible).
 */

const SESSION_FILTERS_KEY = 'soroscope.history.filters.v1';
const SESSION_REPLAY_KEY = 'soroscope.history.replay.v1';

const DEFAULT_HISTORY_FILTERS = Object.freeze({
  status: 'all',
  contract: '',
  functionName: '',
  dateFrom: '',
  dateTo: '',
  searchQuery: '',
});

/**
 * Parses a date boundary string (YYYY-MM-DD or ISO) or numeric timestamp into epoch ms.
 * @param {string | number | undefined | null} value
 * @param {'start' | 'end'} boundary
 * @returns {number | null}
 */
function parseDateBoundary(value, boundary) {
  if (value === undefined || value === null || value === '') return null;
  if (typeof value === 'number' && Number.isFinite(value)) {
    return value;
  }
  const str = String(value).trim();
  if (!str) return null;

  // Date-only YYYY-MM-DD: treat start as 00:00:00.000 UTC and end as 23:59:59.999 UTC
  if (/^\d{4}-\d{2}-\d{2}$/.test(str)) {
    const suffix = boundary === 'end' ? 'T23:59:59.999Z' : 'T00:00:00.000Z';
    const ms = Date.parse(`${str}${suffix}`);
    return Number.isNaN(ms) ? null : ms;
  }

  const ms = Date.parse(str);
  return Number.isNaN(ms) ? null : ms;
}

/**
 * Filters simulation/transaction history records by status, contract, function,
 * date range, and free-text search (contract, function, error text, hash).
 */
function filterHistoryRecords(records, filters = DEFAULT_HISTORY_FILTERS) {
  if (!Array.isArray(records) || records.length === 0) return [];

  const status = filters.status || 'all';
  const contractQuery = (filters.contract || '').trim().toLowerCase();
  const functionQuery = (filters.functionName || '').trim().toLowerCase();
  const searchQuery = (filters.searchQuery || '').trim().toLowerCase();
  const fromMs = parseDateBoundary(filters.dateFrom, 'start');
  const toMs = parseDateBoundary(filters.dateTo, 'end');

  return records.filter((tx) => {
    if (status !== 'all' && tx.status !== status) {
      return false;
    }

    const contractId = String(tx.contractId || tx.contractAddress || '').toLowerCase();
    const functionName = String(tx.functionName || '').toLowerCase();
    const errorText = String(tx.error || tx.errorMessage || '').toLowerCase();
    const hash = String(tx.hash || '').toLowerCase();

    if (contractQuery && !contractId.includes(contractQuery)) {
      return false;
    }

    if (functionQuery && !functionName.includes(functionQuery)) {
      return false;
    }

    if (searchQuery) {
      const matchesSearch =
        contractId.includes(searchQuery) ||
        functionName.includes(searchQuery) ||
        errorText.includes(searchQuery) ||
        hash.includes(searchQuery);
      if (!matchesSearch) return false;
    }

    if (fromMs !== null || toMs !== null) {
      const txMs =
        typeof tx.timestamp === 'number' ? tx.timestamp : Date.parse(String(tx.timestamp));
      if (Number.isNaN(txMs)) return false;
      if (fromMs !== null && txMs < fromMs) return false;
      if (toMs !== null && txMs > toMs) return false;
    }

    return true;
  });
}

/**
 * Builds a normalized replay payload from a history record to prefill the simulation form.
 */
function buildReplayPayload(tx) {
  if (!tx) return null;
  const inputs =
    tx.inputs && typeof tx.inputs === 'object' && !Array.isArray(tx.inputs)
      ? { ...tx.inputs }
      : {};

  return {
    contractId: tx.contractId || tx.contractAddress || '',
    functionName: tx.functionName || '',
    inputs,
    sourceHash: tx.hash || undefined,
    sourceTimestamp: tx.timestamp,
  };
}

function getDefaultSessionStorage() {
  if (typeof window !== 'undefined' && window.sessionStorage) {
    return window.sessionStorage;
  }
  return null;
}

/**
 * Loads persisted history filters from sessionStorage.
 */
function loadSessionHistoryFilters(storage = getDefaultSessionStorage()) {
  if (!storage) return { ...DEFAULT_HISTORY_FILTERS };
  try {
    const raw = storage.getItem(SESSION_FILTERS_KEY);
    if (!raw) return { ...DEFAULT_HISTORY_FILTERS };
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object') {
      return { ...DEFAULT_HISTORY_FILTERS };
    }
    const validStatuses = new Set(['all', 'success', 'failed', 'pending']);
    return {
      status: validStatuses.has(parsed.status) ? parsed.status : 'all',
      contract: typeof parsed.contract === 'string' ? parsed.contract : '',
      functionName: typeof parsed.functionName === 'string' ? parsed.functionName : '',
      dateFrom: typeof parsed.dateFrom === 'string' ? parsed.dateFrom : '',
      dateTo: typeof parsed.dateTo === 'string' ? parsed.dateTo : '',
      searchQuery: typeof parsed.searchQuery === 'string' ? parsed.searchQuery : '',
    };
  } catch {
    return { ...DEFAULT_HISTORY_FILTERS };
  }
}

/**
 * Saves history filters to sessionStorage for persistence during the session.
 */
function saveSessionHistoryFilters(filters, storage = getDefaultSessionStorage()) {
  if (!storage) return false;
  try {
    storage.setItem(
      SESSION_FILTERS_KEY,
      JSON.stringify({
        ...DEFAULT_HISTORY_FILTERS,
        ...filters,
      })
    );
    return true;
  } catch {
    return false;
  }
}

/**
 * Clears persisted history filters from sessionStorage.
 */
function clearSessionHistoryFilters(storage = getDefaultSessionStorage()) {
  if (!storage) return false;
  try {
    storage.removeItem(SESSION_FILTERS_KEY);
    return true;
  } catch {
    return false;
  }
}

/**
 * Persists a replay payload in sessionStorage so the simulation form can restore it.
 */
function saveReplayPayload(payload, storage = getDefaultSessionStorage()) {
  if (!storage || !payload) return false;
  try {
    storage.setItem(SESSION_REPLAY_KEY, JSON.stringify(payload));
    return true;
  } catch {
    return false;
  }
}

/**
 * Reads and optionally clears the stored replay payload from sessionStorage.
 */
function loadReplayPayload(storage = getDefaultSessionStorage()) {
  if (!storage) return null;
  try {
    const raw = storage.getItem(SESSION_REPLAY_KEY);
    if (!raw) return null;
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

module.exports = {
  SESSION_FILTERS_KEY,
  SESSION_REPLAY_KEY,
  DEFAULT_HISTORY_FILTERS,
  parseDateBoundary,
  filterHistoryRecords,
  buildReplayPayload,
  loadSessionHistoryFilters,
  saveSessionHistoryFilters,
  clearSessionHistoryFilters,
  saveReplayPayload,
  loadReplayPayload,
};
