#![no_std]
use emergency_guard::{
    DefaultEmergencyGuard, EmergencyGuard, EmergencyGuardTrait, GuardError, PauseType,
};
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, vec, Address, Env, String, Symbol, Vec,
};
#[cfg(test)]
mod fuzz_test;
#[cfg(test)]
mod invariant_test;
#[cfg(test)]
mod reentrancy_test;
#[cfg(test)]
mod test;

// Errors
//
// Error code ranges (shared convention across contracts):
//   1..=99    Lifecycle / authorization (init, auth, pause)
//   100..=199 Arithmetic / balance / liquidity failures
//   200..=299 Configuration / oracle / timelock failures
//
// Codes are stable: never renumber an existing variant, only append.

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    // 1..=99: lifecycle / authorization
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    Paused = 14,
    // 100..=199: arithmetic / balance / liquidity
    InsufficientBalance = 104,
    InsufficientLiquidity = 105,
    InsufficientShares = 106,
    InsufficientAllowance = 107,
    SlippageExceeded = 108,
    InvalidAmount = 115,
    // 200..=299: configuration / oracle / timelock
    InvalidFee = 209,
    OracleNotConfigured = 210,
    InvalidOraclePrice = 211,
    TimelockNotElapsed = 212,
    NoPendingFeeUpdate = 213,
}

// Events

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DepositEvent {
    pub user: Address,
    pub amount_a: i128,
    pub amount_b: i128,
    pub shares_minted: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapEvent {
    pub user: Address,
    pub token_in: Address,
    pub token_out: Address,
    pub amount_in: i128,
    pub amount_out: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WithdrawEvent {
    pub user: Address,
    pub shares_burned: i128,
    pub amount_a: i128,
    pub amount_b: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BurnEvent {
    pub user: Address,
    pub shares_burned: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StakeEvent {
    pub user: Address,
    pub amount_staked: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnstakeEvent {
    pub user: Address,
    pub amount_unstaked: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimRewardsEvent {
    pub user: Address,
    pub rewards_amount: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeChangedEvent {
    pub admin: Address,
    pub old_fee_bps: i128,
    pub new_fee_bps: i128,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeeUpdateScheduledEvent {
    pub scheduled_by: Address,
    pub old_fee_bps: i128,
    pub new_fee_bps: i128,
    pub executable_after_ledger: u32,
    pub volatility_bps: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitializedEvent {
    pub admin: Address,
    pub token_a: Address,
    pub token_b: Address,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseChangedEvent {
    pub admin: Address,
    pub operation: u32,
    pub paused: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LpDepositFeeEvent {
    pub user: Address,
    pub fee_shares: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LpWithdrawFeeEvent {
    pub user: Address,
    pub fee_a: i128,
    pub fee_b: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JitPenaltyEvent {
    pub user: Address,
    pub penalty_a: i128,
    pub penalty_b: i128,
}

/// Slippage one fill realized, measured against the fee-free spot quote of the
/// reserves that fill executed against.
///
/// `spot_amount_out` is what `amount_in` would have bought if the trade had not
/// moved the price and no fee had been charged, so `amount_out` can never beat
/// it. The shortfall is the pool fee plus price impact, reported in basis points
/// so dashboards can chart realized slippage per swap without replaying pool
/// state. `limit_amount` records the caller's own guard (`min_amount_out` for
/// `swap_exact_in`, `in_max` for `swap`) so the metric can be compared with the
/// protection that was actually requested.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlippageMetricEvent {
    pub user: Address,
    pub buy_a: bool,
    pub amount_in: i128,
    pub amount_out: i128,
    pub spot_amount_out: i128,
    pub slippage_bps: i128,
    pub limit_amount: i128,
}

/// Result of `inspect_swap`: what an exact-input swap would do against the
/// current reserves, without moving them.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlippageReport {
    pub buy_a: bool,
    pub amount_in: i128,
    pub amount_out: i128,
    pub spot_amount_out: i128,
    pub slippage_bps: i128,
    pub min_amount_out: i128,
    /// Slippage the floor tolerates, in basis points of `spot_amount_out`;
    /// `10_000` when `min_amount_out` is zero, i.e. no floor at all.
    pub tolerance_bps: i128,
    /// Whether the fill would clear `min_amount_out` instead of reverting.
    pub within_tolerance: bool,
}

// Constants

pub const MAX_FEE_BPS: i128 = 100;
pub const DEFAULT_BASE_FEE_BPS: i128 = 30;
pub const DEFAULT_FEE_TIMELOCK_LEDGERS: u32 = 120;
pub const DEFAULT_LP_FEE_BPS: i128 = 5;
pub const MAX_LP_FEE_BPS: i128 = 100;
pub const MIN_HOLDING_PERIOD: u32 = 10;
pub const EARLY_WITHDRAWAL_PENALTY_BPS: i128 = 100;

pub const LOW_VOLATILITY_THRESHOLD_BPS: i128 = 100;
pub const MEDIUM_VOLATILITY_THRESHOLD_BPS: i128 = 250;
pub const HIGH_VOLATILITY_THRESHOLD_BPS: i128 = 500;
pub const LOW_VOLATILITY_FEE_BPS: i128 = 40;
pub const MEDIUM_VOLATILITY_FEE_BPS: i128 = 70;
pub const HIGH_VOLATILITY_FEE_BPS: i128 = 100;
pub const REWARDS_PER_LEDGER: i128 = 10_000_000;
pub const REWARD_PRECISION: i128 = 1_000_000_000_000;

// Oracle interface

#[soroban_sdk::contractclient(name = "PriceOracleClient")]
pub trait PriceOracle {
    fn latest_price(e: Env) -> i128;
}

// On-chain data types

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolState {
    pub token_a: Address,
    pub token_b: Address,
    pub reserve_a: i128,
    pub reserve_b: i128,
    pub total_shares: i128,
    pub fee_bps: i128,
    pub base_fee_bps: i128,
    pub admin: Address,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OracleConfig {
    pub oracle: Address,
    pub last_price: i128,
    pub last_volatility_bps: i128,
    pub timelock_ledgers: u32,
}
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingFeeUpdate {
    pub new_fee_bps: i128,
    pub executable_after_ledger: u32,
    pub based_on_volatility_bps: i128,
}
#[derive(Clone)]
#[contracttype]
pub struct AllowanceDataKey {
    pub from: Address,
    pub spender: Address,
}
#[derive(Clone)]
#[contracttype]
pub struct AllowanceValue {
    pub amount: i128,
    pub expiration_ledger: u32,
}
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Pool,
    Admin,
    Balance(Address),
    Allowance(AllowanceDataKey),
    Oracle,
    PendingFeeUpdate,
    StakedBalance(Address),
    TotalStaked,
    UserRewards(Address),
    LastRewardLedger,
    AccumulatedRewardPerShare,
    LpFeeBps,
    DepositLedger(Address),
}

fn sqrt(x: i128) -> i128 {
    if x == 0 {
        return 0;
    }
    let mut z = (x + 1) / 2;
    let mut y = x;
    while z < y {
        y = z;
        z = (x / z + z) / 2;
    }
    y
}
fn load_pool(e: &Env) -> Result<PoolState, Error> {
    e.storage()
        .instance()
        .get(&DataKey::Pool)
        .ok_or(Error::NotInitialized)
}
fn save_pool(e: &Env, pool: &PoolState) {
    e.storage().instance().set(&DataKey::Pool, pool);
}
fn load_admin(e: &Env) -> Result<Address, Error> {
    e.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(Error::NotInitialized)
}
fn map_guard_err(err: GuardError) -> Error {
    match err {
        GuardError::Paused => Error::Paused,
        GuardError::NotInitialized => Error::NotInitialized,
        GuardError::Unauthorized
        | GuardError::InsufficientSignatures
        | GuardError::AdminNotFound
        | GuardError::GuardianNotFound
        | GuardError::InvalidThreshold => Error::Unauthorized,
        GuardError::AlreadyInitialized => Error::AlreadyInitialized,

        GuardError::TimelockNotElapsed => Error::TimelockNotElapsed,
    }
}
fn require_not_paused(e: &Env, operation: u32) -> Result<(), Error> {
    if EmergencyGuard::is_paused(e.clone(), operation) {
        Err(Error::Paused)
    } else {
        Ok(())
    }
}
/// Collapse guard membership and threshold refusals into `Unauthorized`.
///
/// From a caller's point of view "you are not an admin", "that address is not an
/// admin" and "this would drop the admin set below the threshold" are all the
/// same answer: the request is not permitted.
fn as_unauthorized(err: GuardError) -> GuardError {
    match err {
        GuardError::AdminNotFound | GuardError::InvalidThreshold => GuardError::Unauthorized,
        other => other,
    }
}
/// Which reserve and token sits on each side of a swap.
struct SwapSides {
    reserve_in: i128,
    reserve_out: i128,
    token_in: Address,
    token_out: Address,
}
/// `buy_a` means token B goes in and token A comes out.
fn swap_sides(pool: &PoolState, buy_a: bool) -> SwapSides {
    if buy_a {
        SwapSides {
            reserve_in: pool.reserve_b,
            reserve_out: pool.reserve_a,
            token_in: pool.token_b.clone(),
            token_out: pool.token_a.clone(),
        }
    } else {
        SwapSides {
            reserve_in: pool.reserve_a,
            reserve_out: pool.reserve_b,
            token_in: pool.token_a.clone(),
            token_out: pool.token_b.clone(),
        }
    }
}
/// Output produced by `amount_in`, constant product net of the pool fee.
///
/// `out = (in_after_fee * reserve_out) / (reserve_in * 10_000 + in_after_fee)`
/// with `in_after_fee = amount_in * (10_000 - fee_bps)`. Integer division
/// truncates toward zero, so dust stays with the pool rather than the caller.
fn amount_out_for_in(
    amount_in: i128,
    reserve_in: i128,
    reserve_out: i128,
    fee_bps: i128,
) -> Result<i128, Error> {
    if amount_in <= 0 || reserve_in <= 0 || reserve_out <= 0 {
        return Err(Error::InsufficientLiquidity);
    }
    let in_after_fee = amount_in
        .checked_mul(10_000 - fee_bps)
        .ok_or(Error::InsufficientLiquidity)?;
    let numerator = in_after_fee
        .checked_mul(reserve_out)
        .ok_or(Error::InsufficientLiquidity)?;
    let denominator = reserve_in
        .checked_mul(10_000)
        .ok_or(Error::InsufficientLiquidity)?
        .checked_add(in_after_fee)
        .ok_or(Error::InsufficientLiquidity)?;
    Ok(numerator / denominator)
}

/// Input required to receive exactly `amount_out`, rounded up so the pool never
/// loses value due to integer truncation.
fn amount_in_for_out(
    amount_out: i128,
    reserve_in: i128,
    reserve_out: i128,
    fee_bps: i128,
) -> Result<i128, Error> {
    if amount_out <= 0 || amount_out >= reserve_out || reserve_in <= 0 || reserve_out <= 0 {
        return Err(Error::InsufficientLiquidity);
    }
    let numerator = reserve_in
        .checked_mul(amount_out)
        .ok_or(Error::InsufficientLiquidity)?
        .checked_mul(10_000)
        .ok_or(Error::InsufficientLiquidity)?;
    let denominator = (reserve_out - amount_out)
        .checked_mul(10_000 - fee_bps)
        .ok_or(Error::InsufficientLiquidity)?;
    let quotient = numerator / denominator;
    Ok(if numerator % denominator == 0 {
        quotient
    } else {
        quotient + 1
    })
}

/// Output `amount_in` buys at the pre-trade spot price: `reserve_out` per
/// `reserve_in`, with the curve and the fee both ignored.
fn spot_amount_out(amount_in: i128, reserve_in: i128, reserve_out: i128) -> i128 {
    if amount_in <= 0 || reserve_in <= 0 || reserve_out <= 0 {
        return 0;
    }
    amount_in.saturating_mul(reserve_out) / reserve_in
}

/// Slippage a fill realized against the spot quote it executed against, in
/// basis points.
///
/// Returns `(spot_amount_out, slippage_bps)`. Constant product can never beat
/// spot, so the difference is the fee plus price impact; it is reported as `0`
/// for dust input, where there is no spot quote to measure against. The
/// arithmetic saturates instead of panicking because the metric is pure
/// reporting and must not be able to fail a swap that already settled.
fn realized_slippage_bps(
    amount_in: i128,
    amount_out: i128,
    reserve_in: i128,
    reserve_out: i128,
) -> (i128, i128) {
    let spot = spot_amount_out(amount_in, reserve_in, reserve_out);
    if spot <= 0 || amount_out >= spot {
        return (spot, 0);
    }
    (
        spot,
        spot.saturating_sub(amount_out).saturating_mul(10_000) / spot,
    )
}

/// Slippage an output floor tolerates, in basis points of the spot quote.
///
/// A zero floor is no floor at all, so it tolerates everything; a floor at or
/// above spot can never be met.
fn tolerated_slippage_bps(min_amount_out: i128, spot_amount_out: i128) -> i128 {
    if min_amount_out <= 0 {
        return 10_000;
    }
    if spot_amount_out <= 0 || min_amount_out >= spot_amount_out {
        return 0;
    }
    (spot_amount_out - min_amount_out).saturating_mul(10_000) / spot_amount_out
}

/// Point `DataKey::Admin` (and `PoolState::admin`) at `replacement` when
/// `departing` is the current primary admin. No-op otherwise.
fn reassign_primary_admin_if(e: &Env, departing: &Address, replacement: Option<Address>) {
    let Some(replacement) = replacement else {
        return;
    };
    if load_admin(e).as_ref() != Ok(departing) {
        return;
    }
    e.storage().instance().set(&DataKey::Admin, &replacement);
    if let Ok(mut pool) = load_pool(e) {
        pool.admin = replacement;
        save_pool(e, &pool);
    }
}
fn target_fee_from_volatility(base_fee_bps: i128, volatility_bps: i128) -> i128 {
    let dynamic = if volatility_bps >= HIGH_VOLATILITY_THRESHOLD_BPS {
        HIGH_VOLATILITY_FEE_BPS
    } else if volatility_bps >= MEDIUM_VOLATILITY_THRESHOLD_BPS {
        MEDIUM_VOLATILITY_FEE_BPS
    } else if volatility_bps >= LOW_VOLATILITY_THRESHOLD_BPS {
        LOW_VOLATILITY_FEE_BPS
    } else {
        base_fee_bps
    };
    if dynamic > MAX_FEE_BPS {
        MAX_FEE_BPS
    } else {
        dynamic
    }
}

/// Effective swap fee given the pool's base fee and the last observed
/// volatility. Falls back to the pool's stored `fee_bps` when no oracle
/// volatility has been recorded yet, so behaviour is unchanged pre-oracle.
fn effective_fee_bps(e: &Env, pool: &PoolState) -> i128 {
    let volatility_bps = e
        .storage()
        .instance()
        .get::<_, OracleConfig>(&DataKey::Oracle)
        .map(|cfg| cfg.last_volatility_bps)
        .unwrap_or(0);
    target_fee_from_volatility(pool.base_fee_bps, volatility_bps)
}

// pause_op aliases (kept for backwards compat with tests)

pub mod pause_op {
    pub use emergency_guard::PauseType;
    pub const SWAP: u32 = emergency_guard::PauseType::SWAP;
    pub const DEPOSIT: u32 = emergency_guard::PauseType::DEPOSIT;
    pub const WITHDRAW: u32 = emergency_guard::PauseType::WITHDRAW;
    pub const TRANSFER: u32 = emergency_guard::PauseType::TRANSFER;
    pub const MINT: u32 = emergency_guard::PauseType::MINT;
    pub const BURN: u32 = emergency_guard::PauseType::BURN;
    pub const ALL: u32 = u32::MAX;
}
/// Every operation `set_paused` toggles, as a single bitmask.
const CORE_PAUSE_OPS: u32 = PauseType::SWAP
    | PauseType::DEPOSIT
    | PauseType::WITHDRAW
    | PauseType::BURN
    | PauseType::STAKE
    | PauseType::CLAIM_REWARDS;

// Contract

#[contract]
pub struct LiquidityPool;
#[contractimpl]
impl LiquidityPool {
    // Initialisation

    pub fn initialize(
        e: Env,
        admin: Address,
        token_a: Address,
        token_b: Address,
    ) -> Result<(), Error> {
        if e.storage().instance().has(&DataKey::Pool) {
            return Err(Error::AlreadyInitialized);
        }
        e.storage().instance().set(&DataKey::Admin, &admin);
        save_pool(
            &e,
            &PoolState {
                token_a,
                token_b,
                reserve_a: 0,
                reserve_b: 0,
                total_shares: 0,
                fee_bps: DEFAULT_BASE_FEE_BPS,
                base_fee_bps: DEFAULT_BASE_FEE_BPS,
                admin: admin.clone(),
            },
        );
        // Issue #419: initialize EmergencyGuard so all multi-sig checks have a threshold.
        EmergencyGuard::initialize(e.clone(), vec![&e, admin.clone()], 1)
            .map_err(map_guard_err)?;
        let pool = load_pool(&e)?;
        e.events().publish(
            (Symbol::new(&e, "initialized"), admin.clone()),
            InitializedEvent {
                admin,
                token_a: pool.token_a,
                token_b: pool.token_b,
            },
        );
        Ok(())
    }

    // Admin accessors

    pub fn get_admin(e: Env) -> Result<Address, Error> {
        load_admin(&e)
    }
    pub fn get_admin_threshold(e: Env) -> u32 {
        EmergencyGuard::get_threshold(e)
    }

    // EmergencyGuard pause interface

    /// Pause or resume one operation bit. Any current guard admin may call this.
    pub fn guard_pause(e: Env, admin: Address, operation: u32, paused: bool) -> Result<(), Error> {
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), operation, paused)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation,
                paused,
            },
        );
        Ok(())
    }
    pub fn guard_is_paused(e: Env, operation: u32) -> bool {
        EmergencyGuard::is_paused(e, operation)
    }
    pub fn set_operation_paused(
        e: Env,
        admin: Address,
        operation: u32,
        paused: bool,
    ) -> Result<(), Error> {
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), operation, paused)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation,
                paused,
            },
        );
        Ok(())
    }
    /// Pause or resume every core pool operation in one call.
    ///
    /// The whole mask is applied in a single `set_pause` so the admin is
    /// authorized once — repeating `require_auth` for the same address inside
    /// one frame is rejected by the host as `Auth(ExistingValue)`.
    pub fn set_paused(e: Env, paused: bool) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), CORE_PAUSE_OPS, paused)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: CORE_PAUSE_OPS,
                paused,
            },
        );
        Ok(())
    }
    pub fn pause_swaps(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::SWAP, true)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::SWAP,
                paused: true,
            },
        );
        Ok(())
    }
    pub fn resume_swaps(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::SWAP, false)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::SWAP,
                paused: false,
            },
        );
        Ok(())
    }
    pub fn pause_deposits(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::DEPOSIT, true)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::DEPOSIT,
                paused: true,
            },
        );
        Ok(())
    }
    pub fn resume_deposits(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::DEPOSIT, false)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::DEPOSIT,
                paused: false,
            },
        );
        Ok(())
    }
    pub fn pause_withdrawals(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::WITHDRAW, true)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::WITHDRAW,
                paused: true,
            },
        );
        Ok(())
    }
    pub fn resume_withdrawals(e: Env) -> Result<(), Error> {
        let admin = load_admin(&e)?;
        admin.require_auth();
        EmergencyGuard::set_pause(e.clone(), admin.clone(), PauseType::WITHDRAW, false)
            .map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), admin.clone()),
            PauseChangedEvent {
                admin,
                operation: PauseType::WITHDRAW,
                paused: false,
            },
        );
        Ok(())
    }
    /// Issue #419: Emergency pause all operations — requires multi-sig via EmergencyGuard::check_multi_sig.
    pub fn emergency_pause(e: Env, approvers: Vec<Address>) -> Result<(), Error> {
        EmergencyGuard::emergency_pause(e, approvers).map_err(map_guard_err)
    }
    /// Let one authorized guard admin stop new deposits and swaps while
    /// preserving LP exits during an emergency.
    pub fn emergency_pause_by_guardian(e: Env, guardian: Address) -> Result<(), Error> {
        guardian.require_auth();
        let ops = PauseType::SWAP | PauseType::DEPOSIT;
        EmergencyGuard::set_pause(e.clone(), guardian.clone(), ops, true).map_err(map_guard_err)?;
        e.events().publish(
            (Symbol::new(&e, "pause_changed"), guardian.clone()),
            PauseChangedEvent {
                admin: guardian,
                operation: ops,
                paused: true,
            },
        );
        Ok(())
    }
    pub fn resume(e: Env, approvers: Vec<Address>) -> Result<(), Error> {
        EmergencyGuard::resume(e, approvers).map_err(map_guard_err)
    }
    pub fn get_pause_mask(e: Env) -> u32 {
        EmergencyGuard::get_pause_state(e)
    }
    /// Unpause all via multi-sig approvers (backward-compatible resume entry point).
    pub fn guard_unpause(e: Env, approvers: Vec<Address>) -> Result<(), Error> {
        EmergencyGuard::resume(e, approvers).map_err(map_guard_err)
    }
    pub fn is_paused_op(e: Env, operation: u32) -> bool {
        EmergencyGuard::is_paused(e, operation)
    }
    pub fn add_guard_admin(
        e: Env,
        approvers: Vec<Address>,
        new_admin: Address,
    ) -> Result<(), Error> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        EmergencyGuard::add_admin(e, approvers, new_admin).map_err(map_guard_err)
    }
    pub fn remove_guard_admin(
        e: Env,
        approvers: Vec<Address>,
        admin: Address,
    ) -> Result<(), Error> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        EmergencyGuard::remove_admin(e, approvers, admin).map_err(map_guard_err)
    }
    pub fn get_guard_admins(e: Env) -> Vec<Address> {
        EmergencyGuard::get_admins(e)
    }
    pub fn get_guard_threshold(e: Env) -> u32 {
        EmergencyGuard::get_threshold(e)
    }

    // Fee management

    pub fn get_fee(e: Env) -> i128 {
        load_pool(&e)
            .map(|p| p.fee_bps)
            .unwrap_or(DEFAULT_BASE_FEE_BPS)
    }
    pub fn set_fee(e: Env, fee_bps: i128) -> Result<(), Error> {
        if !(0..=MAX_FEE_BPS).contains(&fee_bps) {
            return Err(Error::InvalidFee);
        }
        let admin = load_admin(&e)?;
        admin.require_auth();
        let mut pool = load_pool(&e)?;
        let old_fee = pool.fee_bps;
        pool.fee_bps = fee_bps;
        // Keep manual fee authoritative for quoting/swaps when no oracle-driven
        // volatility tier is active; oracle sync can still schedule/apply updates.
        pool.base_fee_bps = fee_bps;
        save_pool(&e, &pool);
        e.events().publish(
            (Symbol::new(&e, "fee_changed"), admin.clone()),
            FeeChangedEvent {
                admin,
                old_fee_bps: old_fee,
                new_fee_bps: fee_bps,
            },
        );
        Ok(())
    }

    pub fn get_lp_fee_bps(e: Env) -> i128 {
        e.storage()
            .instance()
            .get(&DataKey::LpFeeBps)
            .unwrap_or(DEFAULT_LP_FEE_BPS)
    }

    pub fn set_lp_fee_bps(e: Env, fee_bps: i128) -> Result<(), Error> {
        if !(0..=MAX_LP_FEE_BPS).contains(&fee_bps) {
            return Err(Error::InvalidFee);
        }
        let admin = load_admin(&e)?;
        admin.require_auth();
        let old_fee_bps = Self::get_lp_fee_bps(e.clone());
        e.storage().instance().set(&DataKey::LpFeeBps, &fee_bps);
        e.events().publish(
            (Symbol::new(&e, "lp_fee_changed"), admin.clone()),
            FeeChangedEvent {
                admin,
                old_fee_bps,
                new_fee_bps: fee_bps,
            },
        );
        Ok(())
    }

    pub fn configure_fee_oracle(
        e: Env,
        oracle: Address,
        base_fee_bps: i128,
        timelock_ledgers: u32,
    ) -> Result<(), Error> {
        if !(0..=MAX_FEE_BPS).contains(&base_fee_bps) {
            return Err(Error::InvalidFee);
        }
        let mut pool = load_pool(&e)?;
        pool.admin.require_auth();
        let old_fee_bps = pool.base_fee_bps;
        pool.base_fee_bps = base_fee_bps;
        save_pool(&e, &pool);
        e.storage().instance().set(
            &DataKey::Oracle,
            &OracleConfig {
                oracle,
                last_price: 0,
                last_volatility_bps: 0,
                timelock_ledgers,
            },
        );
        e.events().publish(
            (Symbol::new(&e, "fee_changed"), pool.admin.clone()),
            FeeChangedEvent {
                admin: pool.admin,
                old_fee_bps,
                new_fee_bps: base_fee_bps,
            },
        );
        Ok(())
    }
    pub fn get_last_volatility_bps(e: Env) -> i128 {
        e.storage()
            .instance()
            .get::<_, OracleConfig>(&DataKey::Oracle)
            .map(|cfg| cfg.last_volatility_bps)
            .unwrap_or(0)
    }
    pub fn get_pending_fee_update(e: Env) -> Option<PendingFeeUpdate> {
        e.storage().instance().get(&DataKey::PendingFeeUpdate)
    }
    pub fn sync_fee_from_oracle(e: Env) -> Result<Option<PendingFeeUpdate>, Error> {
        let mut cfg: OracleConfig = e
            .storage()
            .instance()
            .get(&DataKey::Oracle)
            .ok_or(Error::OracleNotConfigured)?;
        let oracle_client = PriceOracleClient::new(&e, &cfg.oracle);
        let current_price = oracle_client.latest_price();
        if current_price <= 0 {
            return Err(Error::InvalidOraclePrice);
        }
        let previous_price = cfg.last_price;
        cfg.last_price = current_price;
        if previous_price <= 0 {
            cfg.last_volatility_bps = 0;
            e.storage().instance().set(&DataKey::Oracle, &cfg);
            return Ok(None);
        }
        let price_delta = if current_price >= previous_price {
            current_price - previous_price
        } else {
            previous_price - current_price
        };
        let volatility_bps = price_delta
            .checked_mul(10_000)
            .ok_or(Error::InvalidOraclePrice)?
            / previous_price;
        cfg.last_volatility_bps = volatility_bps;
        e.storage().instance().set(&DataKey::Oracle, &cfg);
        let pool = load_pool(&e)?;
        let target_fee = target_fee_from_volatility(pool.base_fee_bps, volatility_bps);
        if target_fee == pool.fee_bps {
            return Ok(None);
        }
        let execute_after = e.ledger().sequence().saturating_add(cfg.timelock_ledgers);
        let pending = PendingFeeUpdate {
            new_fee_bps: target_fee,
            executable_after_ledger: execute_after,
            based_on_volatility_bps: volatility_bps,
        };
        e.storage()
            .instance()
            .set(&DataKey::PendingFeeUpdate, &pending);
        let scheduled_by = e.current_contract_address();
        e.events().publish(
            (
                Symbol::new(&e, "fee_update_scheduled"),
                scheduled_by.clone(),
            ),
            FeeUpdateScheduledEvent {
                scheduled_by,
                old_fee_bps: pool.fee_bps,
                new_fee_bps: target_fee,
                executable_after_ledger: execute_after,
                volatility_bps,
            },
        );
        Ok(Some(pending))
    }
    pub fn execute_fee_update(e: Env) -> Result<i128, Error> {
        let pending: PendingFeeUpdate = e
            .storage()
            .instance()
            .get(&DataKey::PendingFeeUpdate)
            .ok_or(Error::NoPendingFeeUpdate)?;
        if e.ledger().sequence() < pending.executable_after_ledger {
            return Err(Error::TimelockNotElapsed);
        }
        if !(0..=MAX_FEE_BPS).contains(&pending.new_fee_bps) {
            return Err(Error::InvalidFee);
        }
        let mut pool = load_pool(&e)?;
        let old_fee = pool.fee_bps;
        pool.fee_bps = pending.new_fee_bps;
        save_pool(&e, &pool);
        e.storage().instance().remove(&DataKey::PendingFeeUpdate);
        e.events().publish(
            (Symbol::new(&e, "fee_changed"), pool.admin.clone()),
            FeeChangedEvent {
                admin: pool.admin,
                old_fee_bps: old_fee,
                new_fee_bps: pending.new_fee_bps,
            },
        );
        Ok(pending.new_fee_bps)
    }

    // Staking rewards

    /// Reward-per-share accumulator brought forward to the current ledger.
    ///
    /// Read-only: view functions need the up-to-date value without writing, and
    /// `update_reward_state` persists exactly what this returns.
    fn projected_reward_per_share(e: &Env) -> i128 {
        let accumulated: i128 = e
            .storage()
            .instance()
            .get(&DataKey::AccumulatedRewardPerShare)
            .unwrap_or(0);
        // No checkpoint yet means nothing has ever been staked, so nothing accrued.
        let Some(last_reward_ledger) = e
            .storage()
            .instance()
            .get::<_, u32>(&DataKey::LastRewardLedger)
        else {
            return accumulated;
        };
        let current_ledger = e.ledger().sequence();
        let total_staked: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        if current_ledger <= last_reward_ledger || total_staked <= 0 {
            return accumulated;
        }
        let ledgers_elapsed = (current_ledger - last_reward_ledger) as i128;
        let increment = ledgers_elapsed
            .checked_mul(REWARDS_PER_LEDGER)
            .and_then(|new_rewards| new_rewards.checked_mul(REWARD_PRECISION))
            .map(|scaled| scaled / total_staked)
            .unwrap_or(0);
        accumulated.saturating_add(increment)
    }
    fn update_reward_state(e: &Env) {
        let current_ledger = e.ledger().sequence();
        // Seed the checkpoint on the first staking action. Defaulting it to the
        // current ledger on every read instead would make `current <= last`
        // permanently true, so rewards would never accrue.
        if !e.storage().instance().has(&DataKey::LastRewardLedger) {
            e.storage()
                .instance()
                .set(&DataKey::LastRewardLedger, &current_ledger);
            return;
        }
        let accumulated = Self::projected_reward_per_share(e);
        e.storage()
            .instance()
            .set(&DataKey::AccumulatedRewardPerShare, &accumulated);
        e.storage()
            .instance()
            .set(&DataKey::LastRewardLedger, &current_ledger);
    }
    fn calculate_pending_rewards(e: &Env, user: &Address, staked_amount: i128) -> i128 {
        let accumulated_per_share = Self::projected_reward_per_share(e);
        let earned = staked_amount
            .checked_mul(accumulated_per_share)
            .map(|v| v / REWARD_PRECISION)
            .unwrap_or(0);
        let claimed: i128 = e
            .storage()
            .persistent()
            .get::<_, i128>(&DataKey::UserRewards(user.clone()))
            .unwrap_or(0);
        earned.saturating_sub(claimed)
    }
    pub fn stake(e: Env, user: Address, amount: i128) -> Result<(), Error> {
        require_not_paused(&e, PauseType::STAKE)?;
        user.require_auth();
        let balance_key = DataKey::Balance(user.clone());
        let user_balance: i128 = e.storage().persistent().get(&balance_key).unwrap_or(0);
        if user_balance < amount {
            return Err(Error::InsufficientBalance);
        }
        Self::update_reward_state(&e);
        let staked_key = DataKey::StakedBalance(user.clone());
        let current_staked: i128 = e.storage().persistent().get(&staked_key).unwrap_or(0);
        e.storage()
            .persistent()
            .set(&balance_key, &(user_balance - amount));
        e.storage().persistent().extend_ttl(&balance_key, 100, 100);
        e.storage()
            .persistent()
            .set(&staked_key, &(current_staked + amount));
        e.storage().persistent().extend_ttl(&staked_key, 100, 100);
        let total_staked: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        e.storage()
            .instance()
            .set(&DataKey::TotalStaked, &(total_staked + amount));
        e.events().publish(
            (Symbol::new(&e, "stake"), user.clone()),
            StakeEvent {
                user,
                amount_staked: amount,
            },
        );
        Ok(())
    }
    pub fn unstake(e: Env, user: Address, amount: i128) -> Result<(), Error> {
        require_not_paused(&e, PauseType::STAKE)?;
        user.require_auth();
        let staked_key = DataKey::StakedBalance(user.clone());
        let current_staked: i128 = e.storage().persistent().get(&staked_key).unwrap_or(0);
        if current_staked < amount {
            return Err(Error::InsufficientShares);
        }
        Self::update_reward_state(&e);
        let balance_key = DataKey::Balance(user.clone());
        let user_balance: i128 = e.storage().persistent().get(&balance_key).unwrap_or(0);
        e.storage()
            .persistent()
            .set(&balance_key, &(user_balance + amount));
        e.storage().persistent().extend_ttl(&balance_key, 100, 100);
        e.storage()
            .persistent()
            .set(&staked_key, &(current_staked - amount));
        e.storage().persistent().extend_ttl(&staked_key, 100, 100);
        let total_staked: i128 = e
            .storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0);
        e.storage()
            .instance()
            .set(&DataKey::TotalStaked, &(total_staked - amount));
        e.events().publish(
            (Symbol::new(&e, "unstake"), user.clone()),
            UnstakeEvent {
                user,
                amount_unstaked: amount,
            },
        );
        Ok(())
    }
    pub fn claim_rewards(e: Env, user: Address) -> Result<i128, Error> {
        require_not_paused(&e, PauseType::CLAIM_REWARDS)?;
        user.require_auth();
        Self::update_reward_state(&e);
        let staked_key = DataKey::StakedBalance(user.clone());
        let staked_amount: i128 = e.storage().persistent().get(&staked_key).unwrap_or(0);
        let pending = Self::calculate_pending_rewards(&e, &user, staked_amount);
        if pending <= 0 {
            return Ok(0);
        }
        let accumulated_per_share = Self::projected_reward_per_share(&e);
        let new_claimed = staked_amount
            .checked_mul(accumulated_per_share)
            .map(|v| v / REWARD_PRECISION)
            .unwrap_or(0);
        e.storage()
            .persistent()
            .set(&DataKey::UserRewards(user.clone()), &new_claimed);
        e.storage()
            .persistent()
            .extend_ttl(&DataKey::UserRewards(user.clone()), 100, 100);
        e.events().publish(
            (Symbol::new(&e, "claim_rewards"), user.clone()),
            ClaimRewardsEvent {
                user,
                rewards_amount: pending,
            },
        );
        Ok(pending)
    }
    pub fn get_staked_balance(e: Env, user: Address) -> i128 {
        e.storage()
            .persistent()
            .get(&DataKey::StakedBalance(user))
            .unwrap_or(0)
    }
    pub fn get_pending_rewards(e: Env, user: Address) -> i128 {
        let staked_key = DataKey::StakedBalance(user.clone());
        let staked_amount: i128 = e.storage().persistent().get(&staked_key).unwrap_or(0);
        Self::calculate_pending_rewards(&e, &user, staked_amount)
    }
    pub fn get_total_staked(e: Env) -> i128 {
        e.storage()
            .instance()
            .get(&DataKey::TotalStaked)
            .unwrap_or(0)
    }

    // Core AMM operations

    pub fn deposit(e: Env, to: Address, amount_a: i128, amount_b: i128) -> Result<i128, Error> {
        require_not_paused(&e, PauseType::DEPOSIT)?;
        to.require_auth();
        if amount_a <= 0 || amount_b <= 0 {
            return Err(Error::InvalidAmount);
        }
        let mut pool = load_pool(&e)?;
        let client_a = soroban_sdk::token::Client::new(&e, &pool.token_a);
        let client_b = soroban_sdk::token::Client::new(&e, &pool.token_b);
        client_a.transfer(&to, &e.current_contract_address(), &amount_a);
        client_b.transfer(&to, &e.current_contract_address(), &amount_b);

        let gross_shares = if pool.total_shares == 0 {
            let product = amount_a
                .checked_mul(amount_b)
                .ok_or(Error::InsufficientLiquidity)?;
            sqrt(product)
        } else {
            let share_a = amount_a
                .checked_mul(pool.total_shares)
                .ok_or(Error::InsufficientLiquidity)?
                / pool.reserve_a;
            let share_b = amount_b
                .checked_mul(pool.total_shares)
                .ok_or(Error::InsufficientLiquidity)?
                / pool.reserve_b;
            if share_a < share_b {
                share_a
            } else {
                share_b
            }
        };

        if gross_shares <= 0 {
            return Err(Error::InsufficientLiquidity);
        }

        let lp_fee_bps = Self::get_lp_fee_bps(e.clone());
        let fee_shares = (gross_shares * lp_fee_bps) / 10_000;
        let net_shares = gross_shares - fee_shares;

        let user_key = DataKey::Balance(to.clone());
        let current = e
            .storage()
            .persistent()
            .get::<_, i128>(&user_key)
            .unwrap_or(0);
        e.storage().persistent().set(&user_key, &(current + net_shares));
        e.storage().persistent().extend_ttl(&user_key, 100, 100);

        let dep_ledger_key = DataKey::DepositLedger(to.clone());
        e.storage()
            .persistent()
            .set(&dep_ledger_key, &e.ledger().sequence());
        e.storage().persistent().extend_ttl(&dep_ledger_key, 100, 100);

        pool.total_shares += net_shares;
        pool.reserve_a += amount_a;
        pool.reserve_b += amount_b;
        save_pool(&e, &pool);

        if fee_shares > 0 {
            e.events().publish(
                (
                    String::from_str(&e, "lp_fee"),
                    String::from_str(&e, "deposit"),
                ),
                LpDepositFeeEvent {
                    user: to.clone(),
                    fee_shares,
                },
            );
        }

        e.events().publish(
            (Symbol::new(&e, "deposit"), to.clone()),
            DepositEvent {
                user: to,
                amount_a,
                amount_b,
                shares_minted: net_shares,
            },
        );

        Ok(net_shares)
    }

    pub fn swap(e: Env, to: Address, buy_a: bool, out: i128, in_max: i128) -> Result<i128, Error> {
        require_not_paused(&e, PauseType::SWAP)?;
        to.require_auth();

        if out <= 0 || in_max < 0 {
            return Err(Error::InvalidAmount);
        }

        let pool = load_pool(&e)?;
        let sides = swap_sides(&pool, buy_a);
        let fee_bps = effective_fee_bps(&e, &pool);
        let amount_in = amount_in_for_out(out, sides.reserve_in, sides.reserve_out, fee_bps)?;
        if amount_in > in_max {
            return Err(Error::SlippageExceeded);
        }
        Self::settle_swap(&e, to, pool, buy_a, sides, amount_in, out, in_max);
        Ok(amount_in)
    }

    pub fn swap_exact_in(
        e: Env,
        to: Address,
        buy_a: bool,
        amount_in: i128,
        min_amount_out: i128,
    ) -> Result<i128, Error> {
        require_not_paused(&e, PauseType::SWAP)?;
        if amount_in <= 0 || min_amount_out < 0 {
            return Err(Error::InvalidAmount);
        }
        to.require_auth();
        let pool = load_pool(&e)?;
        let sides = swap_sides(&pool, buy_a);
        let fee_bps = effective_fee_bps(&e, &pool);
        let amount_out =
            amount_out_for_in(amount_in, sides.reserve_in, sides.reserve_out, fee_bps)?;
        if amount_out <= 0 || amount_out >= sides.reserve_out {
            return Err(Error::InsufficientLiquidity);
        }
        if amount_out < min_amount_out {
            return Err(Error::SlippageExceeded);
        }
        Self::settle_swap(&e, to, pool, buy_a, sides, amount_in, amount_out, min_amount_out);
        Ok(amount_out)
    }

    /// Read-only companion to `swap_exact_in`: reports the output the pool would
    /// deliver right now, the slippage that fill would realize against the spot
    /// quote, and whether it clears `min_amount_out`.
    ///
    /// A floor the fill would miss is reported as `within_tolerance = false`
    /// rather than as an error, so a caller can size the trade instead of
    /// discovering the shortfall by reverting. Nothing is written to storage and
    /// no authorisation is required. A reported `amount_out` of zero means the
    /// trade is too small to buy a single unit, which `swap_exact_in` answers
    /// with `Error::InsufficientLiquidity`.
    pub fn inspect_swap(
        e: Env,
        buy_a: bool,
        amount_in: i128,
        min_amount_out: i128,
    ) -> Result<SlippageReport, Error> {
        if amount_in <= 0 || min_amount_out < 0 {
            return Err(Error::InvalidAmount);
        }
        let pool = load_pool(&e)?;
        let sides = swap_sides(&pool, buy_a);
        let amount_out =
            amount_out_for_in(amount_in, sides.reserve_in, sides.reserve_out, pool.fee_bps)?;
        let (spot_amount_out, slippage_bps) =
            realized_slippage_bps(amount_in, amount_out, sides.reserve_in, sides.reserve_out);
        Ok(SlippageReport {
            buy_a,
            amount_in,
            amount_out,
            spot_amount_out,
            slippage_bps,
            min_amount_out,
            tolerance_bps: tolerated_slippage_bps(min_amount_out, spot_amount_out),
            within_tolerance: amount_out >= min_amount_out,
        })
    }

    pub fn get_amount_out(e: Env, buy_a: bool, amount_in: i128) -> Result<i128, Error> {
        if amount_in <= 0 {
            return Err(Error::InvalidAmount);
        }
        let pool = load_pool(&e)?;
        let sides = swap_sides(&pool, buy_a);
        let fee_bps = effective_fee_bps(&e, &pool);
        amount_out_for_in(amount_in, sides.reserve_in, sides.reserve_out, fee_bps)
    }

    pub fn get_amount_in(e: Env, buy_a: bool, amount_out: i128) -> Result<i128, Error> {
        if amount_out <= 0 {
            return Err(Error::InvalidAmount);
        }
        let pool = load_pool(&e)?;
        let sides = swap_sides(&pool, buy_a);
        let fee_bps = effective_fee_bps(&e, &pool);
        amount_in_for_out(
            amount_out,
            sides.reserve_in,
            sides.reserve_out,
            fee_bps,
        )
    }

    pub fn get_reserves(e: Env) -> Result<(i128, i128), Error> {
        let pool = load_pool(&e)?;
        Ok((pool.reserve_a, pool.reserve_b))
    }

    fn settle_swap(
        e: &Env,
        to: Address,
        mut pool: PoolState,
        buy_a: bool,
        sides: SwapSides,
        amount_in: i128,
        amount_out: i128,
        limit_amount: i128,
    ) {
        soroban_sdk::token::Client::new(e, &sides.token_in).transfer(
            &to,
            &e.current_contract_address(),
            &amount_in,
        );
        soroban_sdk::token::Client::new(e, &sides.token_out).transfer(
            &e.current_contract_address(),
            &to,
            &amount_out,
        );
        if buy_a {
            pool.reserve_a -= amount_out;
            pool.reserve_b += amount_in;
        } else {
            pool.reserve_a += amount_in;
            pool.reserve_b -= amount_out;
        }
        save_pool(e, &pool);
        // Measured against the reserves the fill executed against, which are the
        // pre-swap reserves `pool` still holds here.
        let (spot_amount_out, slippage_bps) = realized_slippage_bps(
            amount_in,
            amount_out,
            sides.reserve_in,
            sides.reserve_out,
        );
        e.events().publish(
            (Symbol::new(e, "swap"), to.clone()),
            SwapEvent {
                user: to.clone(),
                token_in: sides.token_in.clone(),
                token_out: sides.token_out.clone(),
                amount_in,
                amount_out,
            },
        );
        e.events().publish(
            (Symbol::new(e, "slippage"), to.clone()),
            SlippageMetricEvent {
                user: to,
                buy_a,
                amount_in,
                amount_out,
                spot_amount_out,
                slippage_bps,
                limit_amount,
            },
        );
    }
    pub fn withdraw(e: Env, to: Address, share_amount: i128) -> Result<(i128, i128), Error> {
        require_not_paused(&e, PauseType::WITHDRAW)?;
        to.require_auth();
        if share_amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let mut pool = load_pool(&e)?;
        let user_key = DataKey::Balance(to.clone());
        let current = e
            .storage()
            .persistent()
            .get::<_, i128>(&user_key)
            .unwrap_or(0);
        if share_amount > current {
            return Err(Error::InsufficientShares);
        }
        if pool.total_shares <= 0 {
            return Err(Error::InsufficientLiquidity);
        }
        let gross_amount_a = share_amount * pool.reserve_a / pool.total_shares;
        let gross_amount_b = share_amount * pool.reserve_b / pool.total_shares;

        let lp_fee_bps = Self::get_lp_fee_bps(e.clone());
        let fee_a = (gross_amount_a * lp_fee_bps) / 10_000;
        let fee_b = (gross_amount_b * lp_fee_bps) / 10_000;

        let deposit_ledger: u32 = e
            .storage()
            .persistent()
            .get(&DataKey::DepositLedger(to.clone()))
            .unwrap_or(0);
        let current_ledger = e.ledger().sequence();
        let (penalty_a, penalty_b) = if deposit_ledger > 0 && current_ledger < deposit_ledger + MIN_HOLDING_PERIOD {
            (
                (gross_amount_a * EARLY_WITHDRAWAL_PENALTY_BPS) / 10_000,
                (gross_amount_b * EARLY_WITHDRAWAL_PENALTY_BPS) / 10_000,
            )
        } else {
            (0, 0)
        };

        let net_amount_a = gross_amount_a - fee_a - penalty_a;
        let net_amount_b = gross_amount_b - fee_b - penalty_b;

        // ── Checks-Effects-Interactions ───────────────────────────────────────
        // All state mutations MUST be committed before any external token call.
        // A malicious token contract could re-enter `withdraw` during the
        // transfer; because the caller's share balance and the pool reserves are
        // saved first, a re-entrant call sees the reduced balance and cannot
        // withdraw the same shares twice.

        // Effects: deduct the caller's share balance first.
        e.storage()
            .persistent()
            .set(&user_key, &(current - share_amount));
        e.storage().persistent().extend_ttl(&user_key, 100, 100);

        // Effects: update pool totals and reserves.
        pool.total_shares -= share_amount;
        // Only the net amounts leave the pool; fees and penalties stay in reserves.
        pool.reserve_a -= net_amount_a;
        pool.reserve_b -= net_amount_b;
        let token_a = pool.token_a.clone();
        let token_b = pool.token_b.clone();
        save_pool(&e, &pool);

        // Interactions: external token transfers happen only after all state is saved.
        soroban_sdk::token::Client::new(&e, &token_a).transfer(
            &e.current_contract_address(),
            &to,
            &net_amount_a,
        );
        soroban_sdk::token::Client::new(&e, &token_b).transfer(
            &e.current_contract_address(),
            &to,
            &net_amount_b,
        );

        if fee_a > 0 || fee_b > 0 {
            e.events().publish(
                (
                    String::from_str(&e, "lp_fee"),
                    String::from_str(&e, "withdraw"),
                ),
                LpWithdrawFeeEvent {
                    user: to.clone(),
                    fee_a,
                    fee_b,
                },
            );
        }

        if penalty_a > 0 || penalty_b > 0 {
            e.events().publish(
                (
                    String::from_str(&e, "jit_penalty"),
                    to.clone(),
                ),
                JitPenaltyEvent {
                    user: to.clone(),
                    penalty_a,
                    penalty_b,
                },
            );
        }

        e.events().publish(
            (Symbol::new(&e, "withdraw"), to.clone()),
            WithdrawEvent {
                user: to,
                shares_burned: share_amount,
                amount_a: net_amount_a,
                amount_b: net_amount_b,
            },
        );

        Ok((net_amount_a, net_amount_b))
    }
    pub fn burn(e: Env, from: Address, amount: i128) -> Result<(), Error> {
        require_not_paused(&e, PauseType::BURN)?;
        from.require_auth();
        let mut pool = load_pool(&e)?;
        let user_key = DataKey::Balance(from.clone());
        let current = e
            .storage()
            .persistent()
            .get::<_, i128>(&user_key)
            .unwrap_or(0);
        if amount > current {
            return Err(Error::InsufficientShares);
        }
        e.storage().persistent().set(&user_key, &(current - amount));
        e.storage().persistent().extend_ttl(&user_key, 100, 100);
        pool.total_shares -= amount;
        save_pool(&e, &pool);
        e.events().publish(
            (Symbol::new(&e, "burn"), from.clone()),
            BurnEvent {
                user: from,
                shares_burned: amount,
            },
        );
        Ok(())
    }

    // Token interface (LP shares)

    pub fn name(e: Env) -> String {
        String::from_str(&e, "Liquidity Pool Share")
    }
    pub fn symbol(e: Env) -> String {
        String::from_str(&e, "LPS")
    }
    pub fn decimals(_e: Env) -> u32 {
        7
    }
    pub fn balance(e: Env, id: Address) -> i128 {
        e.storage()
            .persistent()
            .get(&DataKey::Balance(id))
            .unwrap_or(0)
    }
    pub fn total_supply(e: Env) -> i128 {
        load_pool(&e).map(|p| p.total_shares).unwrap_or(0)
    }
    pub fn transfer(e: Env, from: Address, to: Address, amount: i128) -> Result<(), Error> {
        require_not_paused(&e, PauseType::TRANSFER)?;
        from.require_auth();
        let from_key = DataKey::Balance(from.clone());
        let to_key = DataKey::Balance(to);
        let from_balance = e
            .storage()
            .persistent()
            .get::<_, i128>(&from_key)
            .unwrap_or(0);
        if from_balance < amount {
            return Err(Error::InsufficientBalance);
        }
        e.storage()
            .persistent()
            .set(&from_key, &(from_balance - amount));
        e.storage().persistent().extend_ttl(&from_key, 100, 100);
        let to_balance = e
            .storage()
            .persistent()
            .get::<_, i128>(&to_key)
            .unwrap_or(0);
        e.storage()
            .persistent()
            .set(&to_key, &(to_balance + amount));
        e.storage().persistent().extend_ttl(&to_key, 100, 100);
        Ok(())
    }
    pub fn approve(
        e: Env,
        from: Address,
        spender: Address,
        amount: i128,
        expiration_ledger: u32,
    ) -> Result<(), Error> {
        from.require_auth();
        let key = DataKey::Allowance(AllowanceDataKey {
            from: from.clone(),
            spender: spender.clone(),
        });
        e.storage().persistent().set(
            &key,
            &AllowanceValue {
                amount,
                expiration_ledger,
            },
        );
        e.storage().persistent().extend_ttl(&key, 100, 100);
        Ok(())
    }
    pub fn allowance(e: Env, from: Address, spender: Address) -> i128 {
        let key = DataKey::Allowance(AllowanceDataKey { from, spender });
        match e.storage().persistent().get::<_, AllowanceValue>(&key) {
            Some(a) if e.ledger().sequence() <= a.expiration_ledger => a.amount,
            _ => 0,
        }
    }
    pub fn transfer_from(
        e: Env,
        spender: Address,
        from: Address,
        to: Address,
        amount: i128,
    ) -> Result<(), Error> {
        require_not_paused(&e, PauseType::TRANSFER)?;
        spender.require_auth();
        let current_allowance = Self::allowance(e.clone(), from.clone(), spender.clone());
        if current_allowance < amount {
            return Err(Error::InsufficientAllowance);
        }
        let new_allowance = current_allowance - amount;
        let key = DataKey::Allowance(AllowanceDataKey {
            from: from.clone(),
            spender: spender.clone(),
        });
        if new_allowance > 0 {
            let current_val = e
                .storage()
                .persistent()
                .get::<_, AllowanceValue>(&key)
                .ok_or(Error::InsufficientAllowance)?;
            e.storage().persistent().set(
                &key,
                &AllowanceValue {
                    amount: new_allowance,
                    expiration_ledger: current_val.expiration_ledger,
                },
            );
            e.storage().persistent().extend_ttl(&key, 100, 100);
        } else {
            e.storage().persistent().remove(&key);
        }
        Self::transfer(e, from, to, amount)
    }
}
#[contractimpl]
impl EmergencyGuardTrait for LiquidityPool {
    fn check_not_paused(env: &Env, operation: u32) -> Result<(), GuardError> {
        DefaultEmergencyGuard::check_not_paused(env, operation)
    }
    fn get_pause_state(env: &Env) -> u32 {
        DefaultEmergencyGuard::get_pause_state(env)
    }
    fn set_pause_state(env: &Env, operation: u32, paused: bool) -> Result<(), GuardError> {
        DefaultEmergencyGuard::set_pause_state(env, operation, paused)
    }
    fn unpause(env: &Env, admin: Address, operation: u32) -> Result<(), GuardError> {
        DefaultEmergencyGuard::unpause(env, admin, operation)
    }
    fn unpause_all(env: &Env, admin: Address) -> Result<(), GuardError> {
        DefaultEmergencyGuard::unpause_all(env, admin)
    }
    fn emergency_pause_all(env: &Env, approvers: Vec<Address>) -> Result<(), GuardError> {
        DefaultEmergencyGuard::emergency_pause_all(env, approvers)
    }
    fn resume_all(env: &Env, approvers: Vec<Address>) -> Result<(), GuardError> {
        DefaultEmergencyGuard::resume_all(env, approvers)
    }
    fn init_guard(env: &Env, admins: Vec<Address>, threshold: u32) -> Result<(), GuardError> {
        DefaultEmergencyGuard::init_guard(env, admins, threshold)
    }
    fn add_admin(env: &Env, approvers: Vec<Address>, new_admin: Address) -> Result<(), GuardError> {
        DefaultEmergencyGuard::add_admin(env, approvers, new_admin)
    }
    fn remove_admin(env: &Env, approvers: Vec<Address>, admin: Address) -> Result<(), GuardError> {
        DefaultEmergencyGuard::remove_admin(env, approvers, admin.clone())
            .map_err(as_unauthorized)?;
        // Losing the primary admin must hand the role to a surviving guard admin,
        // otherwise `DataKey::Admin` keeps pointing at a removed address.
        reassign_primary_admin_if(env, &admin, DefaultEmergencyGuard::get_admins(env).get(0));
        Ok(())
    }
    fn rotate_admin(
        env: &Env,
        approvers: Vec<Address>,
        old_admin: Address,
        new_admin: Address,
    ) -> Result<(), GuardError> {
        DefaultEmergencyGuard::rotate_admin(env, approvers, old_admin.clone(), new_admin.clone())
            .map_err(as_unauthorized)?;
        reassign_primary_admin_if(env, &old_admin, Some(new_admin));
        Ok(())
    }
    fn get_admins(env: &Env) -> Vec<Address> {
        DefaultEmergencyGuard::get_admins(env)
    }
    fn get_threshold(env: &Env) -> u32 {
        DefaultEmergencyGuard::get_threshold(env)
    }
    fn is_admin(env: &Env, addr: Address) -> bool {
        DefaultEmergencyGuard::is_admin(env, addr)
    }
}
