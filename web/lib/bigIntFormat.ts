/**
 * Big-int safe formatting for simulation results and contract inputs.
 *
 * Soroban u64/i64/u128/i128 values routinely exceed `Number.MAX_SAFE_INTEGER`,
 * and the backend may hand them back as `bigint`, as numeric strings, or as
 * nested JSON. These helpers render them for display without ever passing
 * through `Number()` (which would lose precision or produce scientific
 * notation).
 */

/** Deep JSON stringify that renders `bigint` values as decimal strings. */
function jsonReplacer(_key: string, value: unknown): unknown {
  if (typeof value === 'bigint') return value.toString();
  if (value instanceof Map) return Object.fromEntries(value);
  if (value instanceof Set) return Array.from(value);
  return value;
}

function groupDigits(digits: string): string {
  const negative = digits.startsWith('-');
  const body = negative ? digits.slice(1) : digits;
  const grouped = body.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  return negative ? `-${grouped}` : grouped;
}

/**
 * Render an arbitrary simulation result as copyable text.
 * Objects/arrays are pretty-printed; bigints keep full precision.
 */
export function stringifyResult(value: unknown): string {
  if (value === undefined || value === null) return '';
  if (typeof value === 'string') return value;
  if (typeof value === 'bigint') return value.toString();
  if (typeof value === 'number') return String(value);
  if (typeof value === 'boolean') return String(value);

  try {
    const json = JSON.stringify(value, jsonReplacer, 2);
    return json === undefined ? String(value) : json;
  } catch {
    return String(value);
  }
}

/**
 * Render a single contract input for display: bigints and long integer
 * strings are grouped for readability, everything else falls back to
 * {@link stringifyResult}.
 */
export function formatAmount(value: unknown): string {
  if (value === undefined || value === null) return '—';

  if (typeof value === 'bigint') return groupDigits(value.toString());
  if (typeof value === 'number') {
    return Number.isInteger(value) ? groupDigits(String(value)) : String(value);
  }
  if (typeof value === 'string') {
    // Only group pure integer strings; anything else is displayed verbatim.
    return /^-?\d{4,}$/.test(value.trim()) ? groupDigits(value.trim()) : value;
  }

  return stringifyResult(value);
}
