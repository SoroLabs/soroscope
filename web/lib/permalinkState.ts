/**
 * Shareable `?state=` permalink codec.
 *
 * Restores the simulator (network, contract, function, raw inputs and the
 * active tab) from a URL so a session can be shared as a plain link. The
 * payload is untrusted: it arrives in the query string, so decoding is
 * defensive (length caps, field caps, structured validation) and malformed
 * input decodes to `null` instead of throwing.
 *
 * Kept separate from `lib/localStorage.ts` (which owns the older
 * array-args `SimulationState` codec) because permalinks carry the raw
 * input map, not a positional argument list.
 */

/** Longest accepted encoded payload; anything larger is treated as invalid. */
const MAX_ENCODED_LENGTH = 8_192;
/** Cap on decoded input entries so a crafted link cannot bloat render state. */
const MAX_ARGS = 50;
/** Cap on any single decoded string field. */
const MAX_FIELD_LENGTH = 4_096;
/** Cap on the serialized JSON before encoding. */
const MAX_JSON_LENGTH = 16_384;

export interface PermalinkState {
  network?: string;
  contractId?: string;
  fnName?: string;
  args?: Record<string, string>;
  viewTab?: string;
}

function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 1) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function base64UrlToBytes(value: string): Uint8Array {
  const normalized = value.replace(/-/g, '+').replace(/_/g, '/');
  const padded = normalized + '='.repeat((4 - (normalized.length % 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function isSafeString(value: unknown, maxLength = MAX_FIELD_LENGTH): value is string {
  return typeof value === 'string' && value.length <= maxLength;
}

/**
 * Encode simulator state into a compact base64url string for `?state=`.
 * Returns an empty string when the state cannot be serialized so callers
 * can fall back to a plain URL.
 */
export function encodePermalinkState(state: PermalinkState): string {
  try {
    const payload: Record<string, unknown> = {};
    if (isSafeString(state.network)) payload.network = state.network;
    if (isSafeString(state.contractId)) payload.contractId = state.contractId;
    if (isSafeString(state.fnName)) payload.fnName = state.fnName;
    if (isSafeString(state.viewTab)) payload.viewTab = state.viewTab;

    if (state.args && typeof state.args === 'object') {
      const args: Record<string, string> = {};
      for (const [name, value] of Object.entries(state.args).slice(0, MAX_ARGS)) {
        if (!isSafeString(name, 256)) continue;
        if (typeof value === 'string') {
          args[name] = value;
        } else if (typeof value === 'number' || typeof value === 'boolean') {
          args[name] = String(value);
        }
      }
      if (Object.keys(args).length > 0) payload.args = args;
    }

    const json = JSON.stringify(payload);
    if (json.length > MAX_JSON_LENGTH) return '';
    return bytesToBase64Url(new TextEncoder().encode(json));
  } catch {
    return '';
  }
}

/**
 * Decode a `?state=` value back into validated simulator state.
 * Malformed, oversized or tampered input returns `null`.
 */
export function decodePermalinkState(value: unknown): PermalinkState | null {
  if (typeof value !== 'string' || value.length === 0 || value.length > MAX_ENCODED_LENGTH) {
    return null;
  }

  try {
    const json = new TextDecoder().decode(base64UrlToBytes(value));
    if (json.length > MAX_JSON_LENGTH) return null;

    const parsed = JSON.parse(json) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
    const source = parsed as Record<string, unknown>;

    const state: PermalinkState = {};
    if (isSafeString(source.network)) state.network = source.network;
    if (isSafeString(source.contractId)) state.contractId = source.contractId;
    if (isSafeString(source.fnName)) state.fnName = source.fnName;
    if (isSafeString(source.viewTab)) state.viewTab = source.viewTab;

    if (source.args && typeof source.args === 'object' && !Array.isArray(source.args)) {
      const args: Record<string, string> = {};
      for (const [name, value] of Object.entries(source.args as Record<string, unknown>).slice(
        0,
        MAX_ARGS,
      )) {
        if (!isSafeString(name, 256)) continue;
        if (typeof value === 'string') {
          args[name] = value;
        } else if (typeof value === 'number' || typeof value === 'boolean') {
          args[name] = String(value);
        }
      }
      state.args = args;
    }

    return Object.keys(state).length > 0 ? state : null;
  } catch {
    return null;
  }
}
