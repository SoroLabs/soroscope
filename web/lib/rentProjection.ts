/**
 * TTL rent projection helpers for the nutrition label.
 *
 * The protocol charges rent per byte per ledger an entry stays live. This
 * module turns the selected TTL (in days) plus the entry's ledger footprint
 * into a stroop-denominated projection, and splits the total fee into the
 * inclusion fee, resource execution fee and TTL rent fee so the label can
 * render a proportional breakdown.
 *
 * Values mirror `lib/nutritionLabel.js` (rent rates, ledgers per day) but
 * expose the day-based shape the UI works with.
 */

/** Ledgers closed per day (~5s ledgers). */
const LEDGERS_PER_DAY = 17_280;

/** Stroops in one XLM (1 XLM = 10^7 stroops). */
const STROOPS_PER_XLM = 10_000_000;

/** Rent rates in stroops per byte per ledger. */
const PERSISTENT_RATE = 1.0;
const TEMPORARY_RATE = 0.5;

/** Default inclusion (base) fee in stroops. */
const DEFAULT_INCLUSION_FEE = 100;

/** Selectable TTL durations, in days. */
export type TtlOption = number;

export const TTL_OPTIONS: readonly TtlOption[] = [1, 7, 30, 90, 365];

export interface RentProjection {
  /** Total ledger footprint (reads + writes) in bytes. */
  footprintBytes: number;
  /** Selected TTL in days. */
  ttlDays: number;
  /** TTL window expressed in ledgers. */
  ledgers: number;
  /** Projected persistent rent in stroops. */
  persistentStroops: number;
  /** Projected temporary rent in stroops. */
  temporaryStroops: number;
}

export interface FeeBreakdown {
  inclusionStroops: number;
  executionStroops: number;
  rentStroops: number;
  totalStroops: number;
  inclusionPercent: number;
  executionPercent: number;
  rentPercent: number;
}

function toSafeNumber(value: unknown): number {
  const n = Number(value);
  return Number.isFinite(n) ? n : 0;
}

/**
 * Project rent for the given ledger footprint over a TTL window.
 *
 * @param footprint entry footprint as reported by the analyzer
 * @param ttlDays selected TTL in days (falls back to the first option)
 */
export function projectRent(
  footprint: { ledger_read_bytes?: number; ledger_write_bytes?: number },
  ttlDays: TtlOption,
): RentProjection {
  const days = TTL_OPTIONS.includes(ttlDays) ? ttlDays : TTL_OPTIONS[0];
  const footprintBytes =
    toSafeNumber(footprint?.ledger_read_bytes) + toSafeNumber(footprint?.ledger_write_bytes);
  const ledgers = days * LEDGERS_PER_DAY;

  return {
    footprintBytes,
    ttlDays: days,
    ledgers,
    persistentStroops: footprintBytes * ledgers * PERSISTENT_RATE,
    temporaryStroops: footprintBytes * ledgers * TEMPORARY_RATE,
  };
}

/**
 * Split the total fee (inclusion + resource execution + TTL rent) into the
 * three buckets the gas breakdown renders, with percentages of the total.
 */
export function buildFeeBreakdown(costStroops: number, rent: RentProjection): FeeBreakdown {
  const inclusionStroops = DEFAULT_INCLUSION_FEE;
  const executionStroops = Math.max(toSafeNumber(costStroops), 0);
  const rentStroops = Math.max(toSafeNumber(rent?.persistentStroops), 0);
  const totalStroops = inclusionStroops + executionStroops + rentStroops;

  const percent = (value: number) => (totalStroops > 0 ? (value / totalStroops) * 100 : 0);

  return {
    inclusionStroops,
    executionStroops,
    rentStroops,
    totalStroops,
    inclusionPercent: percent(inclusionStroops),
    executionPercent: percent(executionStroops),
    rentPercent: percent(rentStroops),
  };
}

/** Convert stroops to XLM (7 decimal places). */
export function stroopsToXlm(stroops: number): number {
  return toSafeNumber(stroops) / STROOPS_PER_XLM;
}
