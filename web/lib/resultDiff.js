/**
 * Structural JSON and chunked XDR/hex diff utility for simulation results
 * (CommonJS / ES compatible).
 *
 * Designed with entry/depth caps so large payloads never freeze the UI.
 */

const DEFAULT_MAX_ENTRIES = 500;
const DEFAULT_MAX_DEPTH = 12;
const DEFAULT_CHUNK_SIZE = 64;

function isPlainObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

/**
 * Heuristic to detect whether a value looks like an XDR (base64) or hex string.
 */
function detectPayloadFormat(value) {
  if (typeof value === 'string') {
    const trimmed = value.trim();
    if (trimmed.length === 0) return 'xdr';
    // If it parses as a JSON object or array, treat as JSON
    if (
      (trimmed.startsWith('{') && trimmed.endsWith('}')) ||
      (trimmed.startsWith('[') && trimmed.endsWith(']'))
    ) {
      try {
        JSON.parse(trimmed);
        return 'json';
      } catch {
        // fall through to xdr/text
      }
    }
    return 'xdr';
  }
  return 'json';
}

/**
 * Computes a structural diff between two JSON-compatible values.
 */
function diffJsonValues(baseline, current, options = {}) {
  const maxEntries = options.maxEntries ?? DEFAULT_MAX_ENTRIES;
  const maxDepth = options.maxDepth ?? DEFAULT_MAX_DEPTH;

  const entries = [];
  let truncated = false;

  function pushEntry(entry) {
    if (entries.length >= maxEntries) {
      truncated = true;
      return false;
    }
    entries.push(entry);
    return true;
  }

  function walk(path, a, b, depth) {
    if (truncated) return;

    if (Object.is(a, b)) {
      pushEntry({ path, kind: 'unchanged', before: a, after: b });
      return;
    }

    if (depth >= maxDepth) {
      const same = JSON.stringify(a) === JSON.stringify(b);
      pushEntry({
        path,
        kind: same ? 'unchanged' : 'changed',
        before: a,
        after: b,
      });
      return;
    }

    if (Array.isArray(a) && Array.isArray(b)) {
      const maxLen = Math.max(a.length, b.length);
      if (maxLen === 0) {
        pushEntry({ path, kind: 'unchanged', before: a, after: b });
        return;
      }
      for (let i = 0; i < maxLen; i++) {
        if (truncated) return;
        const childPath = `${path}[${i}]`;
        if (i >= a.length) {
          pushEntry({ path: childPath, kind: 'added', before: undefined, after: b[i] });
        } else if (i >= b.length) {
          pushEntry({ path: childPath, kind: 'removed', before: a[i], after: undefined });
        } else {
          walk(childPath, a[i], b[i], depth + 1);
        }
      }
      return;
    }

    if (isPlainObject(a) && isPlainObject(b)) {
      const keys = Array.from(new Set([...Object.keys(a), ...Object.keys(b)])).sort();
      if (keys.length === 0) {
        pushEntry({ path, kind: 'unchanged', before: a, after: b });
        return;
      }
      for (const key of keys) {
        if (truncated) return;
        const childPath = path ? `${path}.${key}` : key;
        const inA = Object.prototype.hasOwnProperty.call(a, key);
        const inB = Object.prototype.hasOwnProperty.call(b, key);
        if (!inA && inB) {
          pushEntry({ path: childPath, kind: 'added', before: undefined, after: b[key] });
        } else if (inA && !inB) {
          pushEntry({ path: childPath, kind: 'removed', before: a[key], after: undefined });
        } else {
          walk(childPath, a[key], b[key], depth + 1);
        }
      }
      return;
    }

    pushEntry({ path: path || '(root)', kind: 'changed', before: a, after: b });
  }

  walk('', baseline, current, 0);

  const summary = {
    added: entries.filter((e) => e.kind === 'added').length,
    removed: entries.filter((e) => e.kind === 'removed').length,
    changed: entries.filter((e) => e.kind === 'changed').length,
    unchanged: entries.filter((e) => e.kind === 'unchanged').length,
  };

  return { entries, summary, truncated };
}

/**
 * Splits a string into lines, chunking long single-line XDR/hex payloads
 * into fixed-width segments for readable line-by-line comparison.
 */
function splitForTextDiff(text, chunkSize = DEFAULT_CHUNK_SIZE) {
  const str = String(text ?? '');
  if (!str) return [];
  if (str.includes('\n')) {
    return str.split(/\r?\n/);
  }
  if (str.length <= chunkSize) {
    return [str];
  }
  const chunks = [];
  for (let i = 0; i < str.length; i += chunkSize) {
    chunks.push(str.slice(i, i + chunkSize));
  }
  return chunks;
}

/**
 * Computes a line/chunk diff for XDR, base64, hex, or plain text payloads.
 */
function diffTextLines(baselineText, currentText, options = {}) {
  const maxLines = options.maxEntries ?? DEFAULT_MAX_ENTRIES;
  const chunkSize = options.chunkSize ?? DEFAULT_CHUNK_SIZE;

  const left = splitForTextDiff(baselineText, chunkSize);
  const right = splitForTextDiff(currentText, chunkSize);
  const maxLen = Math.max(left.length, right.length);

  const lines = [];
  let truncated = false;

  for (let i = 0; i < maxLen; i++) {
    if (lines.length >= maxLines) {
      truncated = true;
      break;
    }
    const hasLeft = i < left.length;
    const hasRight = i < right.length;
    if (hasLeft && hasRight) {
      if (left[i] === right[i]) {
        lines.push({ index: i, kind: 'unchanged', before: left[i], after: right[i] });
      } else {
        lines.push({ index: i, kind: 'changed', before: left[i], after: right[i] });
      }
    } else if (!hasLeft && hasRight) {
      lines.push({ index: i, kind: 'added', before: undefined, after: right[i] });
    } else {
      lines.push({ index: i, kind: 'removed', before: left[i], after: undefined });
    }
  }

  const summary = {
    added: lines.filter((l) => l.kind === 'added').length,
    removed: lines.filter((l) => l.kind === 'removed').length,
    changed: lines.filter((l) => l.kind === 'changed').length,
    unchanged: lines.filter((l) => l.kind === 'unchanged').length,
  };

  return { lines, summary, truncated };
}

/**
 * High-level comparison helper for two simulation results (JSON or XDR/hex).
 */
function compareSimulationResults(baseline, current, options = {}) {
  const requestedMode = options.mode || 'auto';
  let format = requestedMode;

  if (format === 'auto') {
    const baseFmt = detectPayloadFormat(baseline);
    const currFmt = detectPayloadFormat(current);
    format = baseFmt === 'xdr' && currFmt === 'xdr' ? 'xdr' : 'json';
  }

  if (format === 'xdr') {
    const baseStr = typeof baseline === 'string' ? baseline : JSON.stringify(baseline ?? '', null, 2);
    const currStr = typeof current === 'string' ? current : JSON.stringify(current ?? '', null, 2);
    const textDiff = diffTextLines(baseStr, currStr, options);
    return {
      format: 'xdr',
      ...textDiff,
    };
  }

  const parseIfJsonString = (val) => {
    if (typeof val === 'string') {
      try {
        return JSON.parse(val);
      } catch {
        return val;
      }
    }
    return val;
  };

  const jsonDiff = diffJsonValues(
    parseIfJsonString(baseline),
    parseIfJsonString(current),
    options
  );
  return {
    format: 'json',
    ...jsonDiff,
  };
}

module.exports = {
  DEFAULT_MAX_ENTRIES,
  DEFAULT_MAX_DEPTH,
  DEFAULT_CHUNK_SIZE,
  detectPayloadFormat,
  diffJsonValues,
  diffTextLines,
  compareSimulationResults,
};
