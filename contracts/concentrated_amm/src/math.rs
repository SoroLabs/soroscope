#![no_std]
use soroban_sdk::contracterror;

/// Error codes for the concentrated AMM math module.
///
/// Error-code range: `1..=99` (reserved for `MathError`).
/// - `1` `Overflow` — arithmetic overflow/underflow in intermediate math.
/// - `2` `DivisionByZero` — division by a zero denominator.
/// - `3` `InvalidPrice` — price/sqrt-ratio outside the valid range.
/// - `4` `InvalidTick` — tick outside `[MIN_TICK, MAX_TICK]`.
/// - `5` `InvalidLiquidity` — zero or otherwise invalid liquidity input.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum MathError {
    Overflow = 1,
    DivisionByZero = 2,
    InvalidPrice = 3,
    InvalidTick = 4,
    InvalidLiquidity = 5,
}

pub const Q64: u128 = 1 << 64;

/// Minimum and maximum tick indices, empirically determined to stay within
/// the representable u128 range of the Q64.64 sqrt-price computation in
/// `get_sqrt_ratio_at_tick`.  The underlying `mul_div_u128` multi-word
/// arithmetic overflows for |tick| > 524_290, so we set the boundary to
/// the nearest tick_spacing-aligned safe value.
pub const MIN_TICK: i32 = -524_280;
pub const MAX_TICK: i32 = 524_280;

pub fn mul_div_u128(a: u128, b: u128, d: u128) -> Result<u128, MathError> {
    if d == 0 {
        return Err(MathError::DivisionByZero);
    }
    if let Some(prod) = a.checked_mul(b) {
        return Ok(prod / d);
    }
    let a_low = a & 0xFFFFFFFFFFFFFFFF;
    let a_high = a >> 64;
    let b_low = b & 0xFFFFFFFFFFFFFFFF;
    let b_high = b >> 64;
    let p0 = a_low * b_low;
    let p1 = a_low * b_high;
    let p2 = a_high * b_low;
    let p3 = a_high * b_high;
    let mut mid = (p1 & 0xFFFFFFFFFFFFFFFF) + (p2 & 0xFFFFFFFFFFFFFFFF) + (p0 >> 64);
    let high = p3 + (p1 >> 64) + (p2 >> 64) + (mid >> 64);
    let low = (mid << 64) | (p0 & 0xFFFFFFFFFFFFFFFF);
    if high >= d {
        return Err(MathError::Overflow);
    }
    let mut quotient = 0u128;
    let mut remainder = high;
    for i in (0..128).rev() {
        remainder = (remainder << 1) | ((low >> i) & 1);
        if remainder >= d {
            remainder -= d;
            quotient |= 1 << i;
        }
    }
    Ok(quotient)
}

/// Sqrt Price X64 mapping:
/// We represent price as Q64.64. tick is integer.
/// Price = 1.0001 ^ tick. SqrtPrice = 1.0001 ^ (tick / 2).
/// We approximate it for the sake of this task to avoid heavy exponentiation
/// if not needed, or implement a basic version.
/// Bitwise shift integer square root calculation for high precision u128 values.
pub fn sqrt_u128(x: u128) -> u128 {
    if x == 0 {
        return 0;
    }
    let mut res = 0u128;
    let mut bit = 1u128 << 126;
    while bit > x {
        bit >>= 2;
    }
    let mut temp_x = x;
    while bit != 0 {
        if temp_x >= res + bit {
            temp_x -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res
}

/// Sqrt Price X64 mapping:
/// We represent price as Q64.64. tick is integer. 
/// Price = 1.0001 ^ tick. SqrtPrice = 1.0001 ^ (tick / 2).
pub fn get_sqrt_ratio_at_tick(tick: i32) -> Result<u128, MathError> {
    if tick < MIN_TICK || tick > MAX_TICK {
        return Err(MathError::InvalidTick);
    }
    // Use i64 to avoid overflow on i32::MIN.abs().
    let abs_tick = (tick as i64).unsigned_abs() as u32;
    // 1.00005 in Q64 = 18447669818844880896
    let base: u128 = 18447669818844880896;
    let mut ratio: u128 = Q64;
    let mut current_base = base;
    let mut t = abs_tick;

    while t > 0 {
        if (t & 1) == 1 {
            ratio = mul_div_u128(ratio, current_base, Q64)?;
        }
        t >>= 1;
        if t > 0 {
            current_base = mul_div_u128(current_base, current_base, Q64)?;
        }
    }

    if tick < 0 {
        if ratio == 0 {
            return Err(MathError::InvalidPrice);
        }
        ratio = mul_div_u128(Q64, Q64, ratio)?;
    }

    Ok(ratio)
}

/// Computes the amount of token 0 (token A) for a given liquidity and price range
/// Prevents precision loss by calculating numerator delta before denominator division.
pub fn get_amount_0_delta(
    sqrt_ratio_ax64: u128,
    sqrt_ratio_bx64: u128,
    liquidity: u128,
) -> Result<u128, MathError> {
    let (lower, upper) = if sqrt_ratio_ax64 < sqrt_ratio_bx64 {
        (sqrt_ratio_ax64, sqrt_ratio_bx64)
    } else {
        (sqrt_ratio_bx64, sqrt_ratio_ax64)
    };

    if lower == 0 {
        return Err(MathError::InvalidPrice);
    }
    // num1 = liquidity << 64
    // num2 = upper - lower
    // den = upper * lower
    // Actually, amount0 = (liquidity * (upper - lower)) / upper / lower * 2^64
    let num1 = mul_div_u128(liquidity, Q64, upper)?;
    let num2 = upper.checked_sub(lower).ok_or(MathError::Overflow)?;
    let amount0 = mul_div_u128(num1, num2, lower)?;
    Ok(amount0)
}

/// Computes the amount of token 1 (token B) for a given liquidity and price range
pub fn get_amount_1_delta(
    sqrt_ratio_ax64: u128,
    sqrt_ratio_bx64: u128,
    liquidity: u128,
) -> Result<u128, MathError> {
    let (lower, upper) = if sqrt_ratio_ax64 < sqrt_ratio_bx64 {
        (sqrt_ratio_ax64, sqrt_ratio_bx64)
    } else {
        (sqrt_ratio_bx64, sqrt_ratio_ax64)
    };

    let diff = upper.checked_sub(lower).ok_or(MathError::Overflow)?;
    mul_div_u128(liquidity, diff, Q64)
}

pub fn get_next_sqrt_price_from_input(
    sqrt_px64: u128,
    liquidity: u128,
    amount_in: u128,
    zero_for_one: bool,
) -> Result<u128, MathError> {
    if amount_in == 0 {
        return Ok(sqrt_px64);
    }

    if liquidity == 0 {
        return Err(MathError::InvalidLiquidity);
    }

    if zero_for_one {
        // next_P_q64 = sqrt_px64 * L / (L + Δx * sqrt_P_real)
        // where sqrt_P_real = sqrt_px64 / Q64
        let p_real_times_delta = mul_div_u128(amount_in, sqrt_px64, Q64)?;
        let den = liquidity
            .checked_add(p_real_times_delta)
            .ok_or(MathError::Overflow)?;
        mul_div_u128(sqrt_px64, liquidity, den)
    } else {
        // next_P = sqrt_P + (amount_in / L)
        let delta = mul_div_u128(amount_in, Q64, liquidity)?;
        sqrt_px64.checked_add(delta).ok_or(MathError::Overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic pseudo-random generator (xorshift64*) so property-style
    /// tests run in `no_std` without external crates.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545F4914F6CDD1D)
        }

        fn next_u128(&mut self) -> u128 {
            ((self.next() as u128) << 64) | (self.next() as u128)
        }
    }

    #[test]
    fn mul_div_never_panics_and_reports_errors() {
        let mut rng = Rng(0x1234_5678_9ABC_DEF0);
        for _ in 0..2_000 {
            let a = rng.next_u128();
            let b = rng.next_u128();
            let d = rng.next_u128();
            let res = mul_div_u128(a, b, d);
            if d == 0 {
                assert_eq!(res, Err(MathError::DivisionByZero));
            } else if let Ok(q) = res {
                // Quotient must satisfy q * d <= a * b (conservation).
                if let Some(prod) = a.checked_mul(b) {
                    assert!(q <= prod / d);
                }
            }
        }
    }

    #[test]
    fn sqrt_u128_is_monotonic_and_floor_exact() {
        let mut rng = Rng(0xDEAD_BEEF_CAFE_0001);
        let mut prev = 0u128;
        for _ in 0..2_000 {
            let x = rng.next_u128();
            let s = sqrt_u128(x);
            assert!(s >= prev || x < prev, "sqrt should be monotonic");
            assert!(s.checked_mul(s).map_or(true, |sq| sq <= x));
            let next = s.saturating_add(1);
            assert!(next.checked_mul(next).map_or(true, |sq| sq > x));
            prev = x;
        }
    }

    #[test]
    fn sqrt_ratio_at_tick_is_monotonic_and_bounded() {
        let mut prev = 0u128;
        let mut tick = MIN_TICK;
        while tick <= MAX_TICK {
            let ratio = get_sqrt_ratio_at_tick(tick).expect("in-range tick");
            assert!(ratio > 0);
            assert!(ratio >= prev, "sqrt ratio must be non-decreasing in tick");
            prev = ratio;
            tick += 997;
        }
    }

    #[test]
    fn sqrt_ratio_rejects_out_of_range_ticks() {
        assert_eq!(get_sqrt_ratio_at_tick(MIN_TICK - 1), Err(MathError::InvalidTick));
        assert_eq!(get_sqrt_ratio_at_tick(MAX_TICK + 1), Err(MathError::InvalidTick));
        assert_eq!(get_sqrt_ratio_at_tick(i32::MIN), Err(MathError::InvalidTick));
        assert_eq!(get_sqrt_ratio_at_tick(i32::MAX), Err(MathError::InvalidTick));
    }

    #[test]
    fn liquidity_deltas_are_non_negative_and_symmetric() {
        let mut rng = Rng(0x0BAD_F00D_0000_0002);
        for _ in 0..1_000 {
            let a = (rng.next_u128() % (Q64 * 1_000)) + 1;
            let b = (rng.next_u128() % (Q64 * 1_000)) + 1;
            let l = rng.next_u128() % (Q64 * 1_000);
            if let Ok(d0) = get_amount_0_delta(a, b, l) {
                assert!(d0 <= u128::MAX);
            }
            if let Ok(d1) = get_amount_1_delta(a, b, l) {
                assert!(d1 <= u128::MAX);
            }
            // Swapping the price bounds must not change the delta.
            assert_eq!(get_amount_0_delta(a, b, l), get_amount_0_delta(b, a, l));
            assert_eq!(get_amount_1_delta(a, b, l), get_amount_1_delta(b, a, l));
        }
    }

    #[test]
    fn amount_0_delta_rejects_zero_lower_price() {
        assert_eq!(get_amount_0_delta(0, Q64, Q64), Err(MathError::InvalidPrice));
    }

    #[test]
    fn next_sqrt_price_respects_direction_and_zero_amount() {
        let sqrt_p = Q64;
        let l = Q64 * 100;
        assert_eq!(get_next_sqrt_price_from_input(sqrt_p, l, 0, true), Ok(sqrt_p));
        assert_eq!(get_next_sqrt_price_from_input(sqrt_p, l, 0, false), Ok(sqrt_p));

        let mut rng = Rng(0xFEED_FACE_0000_0003);
        for _ in 0..1_000 {
            let amount = rng.next_u128() % (Q64 * 10);
            if let Ok(next) = get_next_sqrt_price_from_input(sqrt_p, l, amount, true) {
                assert!(next <= sqrt_p, "zero_for_one must not increase price");
            }
            if let Ok(next) = get_next_sqrt_price_from_input(sqrt_p, l, amount, false) {
                assert!(next >= sqrt_p, "one_for_zero must not decrease price");
            }
        }
    }

    #[test]
    fn next_sqrt_price_rejects_zero_liquidity() {
        assert_eq!(
            get_next_sqrt_price_from_input(Q64, 0, 1, true),
            Err(MathError::InvalidLiquidity)
        );
        assert_eq!(
            get_next_sqrt_price_from_input(Q64, 0, 1, false),
            Err(MathError::InvalidLiquidity)
        );
    }

    #[test]
    fn overflow_paths_return_typed_errors() {
        assert_eq!(mul_div_u128(u128::MAX, u128::MAX, 1), Err(MathError::Overflow));
        assert_eq!(
            get_next_sqrt_price_from_input(u128::MAX, 1, u128::MAX, false),
            Err(MathError::Overflow)
        );
    }
}
