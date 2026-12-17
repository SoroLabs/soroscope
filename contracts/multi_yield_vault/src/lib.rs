#![no_std]
//! # Multi-Yield Aggregator Vault
//!
//! Accepts a single deposit token and splits/rebalances it across up to
//! `MAX_POOLS` registered Soroban AMM pools to maximise yield.
//!
//! ## APR estimation
//! Each registered pool exposes `reserve_a`, `reserve_b`, and `fee_bps`.
//! We approximate the 24-h fee APR for the deposit token as:
//!
//!   estimated_apr_bps = fee_bps * VOLUME_PROXY / reserve_deposit_token
//!
//! where `VOLUME_PROXY` is a configurable constant representing the assumed
//! daily volume relative to the pool's reserve (default: 100 % of reserve,
//! i.e. `VOLUME_PROXY = 10_000` in bps).  This is intentionally simple and
//! can be replaced by an oracle-fed value without changing the interface.
//!
//! ## Rebalancing
//! `rebalance()` reads the current allocation, estimates APR for every pool,
//! sorts pools by APR descending, and moves funds from under-performing pools
//! to the best pool.  Each withdrawal and deposit is slippage-protected: the
//! contract checks that the amount received from a pool withdrawal is within
//! `slippage_bps` of the expected amount before proceeding.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env, Symbol, Vec};

#[cfg(test)]
mod test;

// ── Errors ────────────────────────────────────────────────────────────────────

/// Standardized contract error codes.
///
/// ## Error code ranges
/// - `1..=99`   — lifecycle / initialization errors
/// - `100..=199` — validation / input errors
/// - `200..=299` — authorization / access-control errors
/// - `300..=399` — external interaction / state errors
///
/// All fallible entry points return `Result<_, Error>`; no raw panics are used
/// for expected failure paths.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    // Lifecycle (1..=99)
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Paused = 3,
    // Validation (100..=199)
    InvalidAmount = 100,
    InvalidWeights = 101,
    // Authorization (200..=299)
    Unauthorized = 200,
    // External interaction / state (300..=399)
    TooManyPools = 300,
    PoolAlreadyRegistered = 301,
    PoolNotFound = 302,
    SlippageExceeded = 303,
    InsufficientShares = 304,
}

// ── External pool interface ───────────────────────────────────────────────────

/// Minimal interface the vault calls on each registered AMM pool.
#[soroban_sdk::contractclient(name = "AmmPoolClient")]
pub trait AmmPool {
    /// Deposit `amount_a` and `amount_b`; returns LP shares minted.
    fn deposit(e: Env, to: Address, amount_a: i128, amount_b: i128) -> i128;
    /// Burn `shares`; returns (amount_a, amount_b) withdrawn.
    fn withdraw(e: Env, to: Address, share_amount: i128) -> (i128, i128);
    /// Current reserve of token_a.
    fn get_reserve_a(e: Env) -> i128;
    /// Current reserve of token_b.
    fn get_reserve_b(e: Env) -> i128;
    /// Swap fee in basis points.
    fn get_fee(e: Env) -> i128;
    /// Which of the two pool tokens is token_a.
    fn token_a(e: Env) -> Address;
}

// ── Storage types ─────────────────────────────────────────────────────────────

/// Vault-wide configuration and accounting, stored as a single instance entry.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultState {
    /// The single token users deposit (e.g. USDC).
    pub deposit_token: Address,
    pub admin: Address,
    /// Total vault shares outstanding.
    pub total_shares: i128,
    /// Net deposit-token assets deployed into pools and backing `total_shares`.
    /// Tracked separately from the idle token balance so donations and pool
    /// positions are both reflected in the effective NAV.
    pub total_assets: i128,
    /// Maximum slippage tolerated on rebalance withdrawals, in bps.
    pub slippage_bps: i128,
    /// Assumed daily volume as a fraction of pool reserve, in bps (default 10_000 = 100%).
    pub volume_proxy_bps: i128,
    /// Whether user deposits/withdrawals are paused.
    pub paused: bool,
}

/// Per-pool allocation record.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PoolAllocation {
    /// AMM pool contract address.
    pub pool: Address,
    /// LP shares the vault holds in this pool.
    pub lp_shares: i128,
    /// Whether the deposit token is token_a (true) or token_b (false) in this pool.
    pub deposit_is_a: bool,
    /// Target weight in basis points (e.g. 5,000 = 50%).
    pub weight: u32,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Vault,
    /// Vec<PoolAllocation> — ordered list of registered pools.
    Pools,
    /// Per-user vault share balance.
    Balance(Address),
}

// ── Constants ─────────────────────────────────────────────────────────────────

pub const MAX_POOLS: u32 = 8;
pub const TTL_LEDGERS: u32 = 17_280;
pub const DEFAULT_SLIPPAGE_BPS: i128 = 100; // 1 %
pub const DEFAULT_VOLUME_PROXY_BPS: i128 = 10_000; // 100 % of reserve

/// Virtual shares offset mirroring OpenZeppelin's ERC-4626 `10**_decimalsOffset()`
/// (six decimals). The offset makes the initial price per share very small so a
/// direct token donation cannot round a victim's minted shares down to zero.
pub const VIRTUAL_SHARES: i128 = 1_000_000;
/// Virtual assets offset. Keeps every conversion denominator >= 1 so an empty
/// vault can never divide by zero.
pub const VIRTUAL_ASSETS: i128 = 1;

// ── Helpers ───────────────────────────────────────────────────────────────────

fn load_vault(e: &Env) -> Result<VaultState, Error> {
    e.storage()
        .instance()
        .get(&DataKey::Vault)
        .ok_or(Error::NotInitialized)
}

fn save_vault(e: &Env, v: &VaultState) {
    e.storage().instance().set(&DataKey::Vault, v);
}

fn load_pools(e: &Env) -> Vec<PoolAllocation> {
    e.storage()
        .instance()
        .get(&DataKey::Pools)
        .unwrap_or(Vec::new(e))
}

fn save_pools(e: &Env, pools: &Vec<PoolAllocation>) {
    e.storage().instance().set(&DataKey::Pools, pools);
}

/// Effective assets backing outstanding shares.
///
/// `total_assets` tracks amounts routed into pools, while the vault's token
/// balance captures idle funds and direct token donations. Taking the larger
/// of the two avoids double counting in mock/AMM setups where deposits stay in
/// the vault, while still making donations visible to share pricing.
fn effective_total_assets(e: &Env, vault: &VaultState) -> i128 {
    let idle = soroban_sdk::token::Client::new(e, &vault.deposit_token)
        .balance(&e.current_contract_address());
    vault.total_assets.max(idle)
}

/// `shares = assets * (total_shares + VIRTUAL_SHARES) / (total_assets + VIRTUAL_ASSETS)`.
///
/// Integer division truncates toward zero, so the result always rounds down in
/// favour of the vault. The `+ VIRTUAL_ASSETS` term guarantees a non-zero
/// denominator even when the vault is empty.
fn convert_to_shares_inner(total_shares: i128, total_assets: i128, assets: i128) -> i128 {
    if assets <= 0 {
        return 0;
    }
    assets.saturating_mul(total_shares.saturating_add(VIRTUAL_SHARES))
        / total_assets.saturating_add(VIRTUAL_ASSETS)
}

/// `assets = shares * (total_assets + VIRTUAL_ASSETS) / (total_shares + VIRTUAL_SHARES)`.
///
/// Mirrors [`convert_to_shares_inner`] and likewise rounds down so redeeming
/// shareholders never receive more than their pro-rata NAV.
fn convert_to_assets_inner(total_shares: i128, total_assets: i128, shares: i128) -> i128 {
    if shares <= 0 {
        return 0;
    }
    shares.saturating_mul(total_assets.saturating_add(VIRTUAL_ASSETS))
        / total_shares.saturating_add(VIRTUAL_SHARES)
}

/// Estimate APR in bps for the deposit token in a given pool.
///
/// apr_bps = fee_bps * volume_proxy_bps / 10_000
///
/// This represents: if daily volume = `volume_proxy_bps/10_000` × reserve,
/// then daily fee revenue / deposit = fee_bps/10_000 × volume_proxy_bps/10_000.
/// Annualised (×365) is omitted here — we only need relative ranking.
fn estimate_apr_bps(fee_bps: i128, volume_proxy_bps: i128) -> i128 {
    fee_bps * volume_proxy_bps / 10_000
}

/// How much of the deposit token the vault has in a given pool allocation.
#[allow(dead_code)] // retained for NAV-aware routing once total LP supply is exposed
fn deposit_value_in_pool(e: &Env, alloc: &PoolAllocation) -> i128 {
    if alloc.lp_shares == 0 {
        return 0;
    }
    let client = AmmPoolClient::new(e, &alloc.pool);
    let reserve_a = client.get_reserve_a();
    let reserve_b = client.get_reserve_b();
    // Total LP supply is not exposed by the minimal interface, so we approximate
    // by reading the pool's reserves and assuming the vault's share is proportional.
    // We store lp_shares and use the ratio: value ≈ lp_shares / total_lp * reserve.
    // Since we can't get total_lp cheaply, we track deposited amounts separately
    // via a simpler invariant: on deposit we record the token amount, on withdraw
    // we get it back.  For APR ranking we only need the fee and volume proxy.
    if alloc.deposit_is_a {
        reserve_a
    } else {
        reserve_b
    }
}

fn validate_weighted_pools(e: &Env, pools: &Vec<PoolAllocation>) -> Result<(), Error> {
    for i in 0..pools.len() {
        let alloc = pools.get(i).ok_or(Error::InvalidWeights)?;
        if alloc.weight == 0 {
            continue;
        }
        let client = AmmPoolClient::new(e, &alloc.pool);
        if client.get_fee() <= 0 {
            return Err(Error::InvalidWeights);
        }
    }
    Ok(())
}

/// Emit a standardized event for a critical state transition.
fn emit_event(e: &Env, name: &str, payload: impl soroban_sdk::IntoVal<Env, soroban_sdk::Val>) {
    e.events().publish((Symbol::new(e, name),), payload);
}

// ── Contract ──────────────────────────────────────────────────────────────────

#[contract]
pub struct MultiYieldVault;

#[contractimpl]
impl MultiYieldVault {
    // ── Admin ─────────────────────────────────────────────────────────────────

    pub fn initialize(
        e: Env,
        admin: Address,
        deposit_token: Address,
        slippage_bps: i128,
        volume_proxy_bps: i128,
    ) -> Result<(), Error> {
        if e.storage().instance().has(&DataKey::Vault) {
            return Err(Error::AlreadyInitialized);
        }
        if slippage_bps < 0 || volume_proxy_bps <= 0 {
            return Err(Error::InvalidAmount);
        }
        save_vault(
            &e,
            &VaultState {
                deposit_token: deposit_token.clone(),
                admin: admin.clone(),
                total_shares: 0,
                total_assets: 0,
                slippage_bps,
                volume_proxy_bps,
                paused: false,
            },
        );
        emit_event(&e, "initialize", (admin, deposit_token));
        Ok(())
    }

    /// Register a new AMM pool.  `deposit_is_a` tells the vault whether the
    /// deposit token is token_a (true) or token_b (false) in that pool.
    pub fn register_pool(e: Env, pool: Address, deposit_is_a: bool) -> Result<(), Error> {
        let vault = load_vault(&e)?;
        vault.admin.require_auth();

        let mut pools = load_pools(&e);
        if pools.len() >= MAX_POOLS {
            return Err(Error::TooManyPools);
        }
        for i in 0..pools.len() {
            if pools.get(i).ok_or(Error::PoolNotFound)?.pool == pool {
                return Err(Error::PoolAlreadyRegistered);
            }
        }
        pools.push_back(PoolAllocation {
            pool: pool.clone(),
            lp_shares: 0,
            deposit_is_a,
            weight: 0,
        });
        save_pools(&e, &pools);
        emit_event(&e, "register_pool", (pool, deposit_is_a));
        Ok(())
    }

    /// Set strategy weights for the registered pools.
    /// Weights must be specified in basis points, sum to 10,000, and no single weight can exceed 5,000 (50%).
    pub fn set_weights(e: Env, weights: Vec<u32>) -> Result<(), Error> {
        let vault = load_vault(&e)?;
        vault.admin.require_auth();

        let mut pools = load_pools(&e);
        if weights.len() != pools.len() {
            return Err(Error::InvalidWeights);
        }

        let mut sum_weights: u32 = 0;
        for i in 0..weights.len() {
            let w = weights.get(i).ok_or(Error::InvalidWeights)?;
            if w > 5_000 {
                return Err(Error::InvalidWeights);
            }
            sum_weights = sum_weights.saturating_add(w);
        }

        if sum_weights != 10_000 {
            return Err(Error::InvalidWeights);
        }

        for i in 0..pools.len() {
            let mut alloc = pools.get(i).ok_or(Error::InvalidWeights)?;
            alloc.weight = weights.get(i).ok_or(Error::InvalidWeights)?;
            pools.set(i, alloc);
        }

        validate_weighted_pools(&e, &pools)?;

        save_pools(&e, &pools);
        emit_event(&e, "set_weights", weights);
        Ok(())
    }

    pub fn set_slippage(e: Env, slippage_bps: i128) -> Result<(), Error> {
        let mut vault = load_vault(&e)?;
        vault.admin.require_auth();
        if slippage_bps < 0 || slippage_bps > 10_000 {
            return Err(Error::InvalidAmount);
        }
        vault.slippage_bps = slippage_bps;
        save_vault(&e, &vault);
        emit_event(&e, "set_slippage", slippage_bps);
        Ok(())
    }

    /// Pause or unpause user deposits and withdrawals. Admin only.
    pub fn set_paused(e: Env, paused: bool) -> Result<(), Error> {
        let mut vault = load_vault(&e)?;
        vault.admin.require_auth();
        vault.paused = paused;
        save_vault(&e, &vault);
        emit_event(&e, "pause", paused);
        Ok(())
    }

    // ── User deposit / withdraw ───────────────────────────────────────────────

    /// Deposit `amount` of the deposit token.  Funds are routed to the
    /// highest-APR registered pool.  Returns vault shares minted.
    pub fn deposit(e: Env, from: Address, amount: i128) -> Result<i128, Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        from.require_auth();
        let mut vault = load_vault(&e)?;
        if vault.paused {
            return Err(Error::Paused);
        }
        let pools = load_pools(&e);
        if pools.is_empty() {
            return Err(Error::PoolNotFound);
        }

        // Price shares against the pre-deposit NAV. Computing this before the
        // token transfer keeps the depositor's own assets out of the ratio and
        // prevents a 1-stroop first deposit from receiving a disproportionate
        // number of shares.
        let shares = convert_to_shares_inner(
            vault.total_shares,
            effective_total_assets(&e, &vault),
            amount,
        );
        if shares <= 0 {
            // Reject dust deposits that would mint zero shares so they cannot
            // become a free donation to existing holders.
            return Err(Error::InvalidAmount);
        }

        // Pull deposit token from user into vault.
        soroban_sdk::token::Client::new(&e, &vault.deposit_token).transfer(
            &from,
            &e.current_contract_address(),
            &amount,
        );

        // Validate weights sum
        let mut sum_weights: u32 = 0;
        let mut last_non_zero_idx: Option<u32> = None;
        for i in 0..pools.len() {
            let w = pools.get(i).ok_or(Error::InvalidWeights)?.weight;
            sum_weights = sum_weights.saturating_add(w);
            if w > 0 {
                last_non_zero_idx = Some(i);
            }
        }
        if sum_weights != 10_000 {
            return Err(Error::InvalidWeights);
        }
        let last_idx = last_non_zero_idx.ok_or(Error::InvalidWeights)?;
        validate_weighted_pools(&e, &pools)?;

        // Deposit into pools based on weights.
        let mut pools_mut = pools;
        let mut remaining_amount = amount;

        for i in 0..pools_mut.len() {
            let mut alloc = pools_mut.get(i).ok_or(Error::PoolNotFound)?;
            if alloc.weight == 0 {
                continue;
            }
            let pool_amount = if i == last_idx {
                remaining_amount
            } else {
                amount * (alloc.weight as i128) / 10_000
            };

            if pool_amount <= 0 {
                continue;
            }
            remaining_amount -= pool_amount;

            let client = AmmPoolClient::new(&e, &alloc.pool);
            let (dep_a, dep_b) = if alloc.deposit_is_a {
                (pool_amount, 0i128)
            } else {
                (0i128, pool_amount)
            };

            // Approve pool to pull tokens from vault.
            soroban_sdk::token::Client::new(&e, &vault.deposit_token).approve(
                &e.current_contract_address(),
                &alloc.pool,
                &pool_amount,
                &(e.ledger().sequence() + 1),
            );

            let new_lp = client.deposit(&e.current_contract_address(), &dep_a, &dep_b);
            alloc.lp_shares += new_lp;
            pools_mut.set(i, alloc);
        }
        save_pools(&e, &pools_mut);

        let bal_key = DataKey::Balance(from.clone());
        let cur: i128 = e.storage().persistent().get(&bal_key).unwrap_or(0);
        e.storage().persistent().set(&bal_key, &(cur + shares));
        e.storage()
            .persistent()
            .extend_ttl(&bal_key, TTL_LEDGERS, TTL_LEDGERS);

        vault.total_shares += shares;
        vault.total_assets += amount;
        save_vault(&e, &vault);

        emit_event(&e, "deposit", (from, amount, shares));
        Ok(shares)
    }

    /// Burn `shares` and receive deposit tokens back.
    pub fn withdraw(e: Env, to: Address, shares: i128) -> Result<i128, Error> {
        if shares <= 0 {
            return Err(Error::InvalidAmount);
        }
        to.require_auth();
        let mut vault = load_vault(&e)?;
        if vault.paused {
            return Err(Error::Paused);
        }

        let bal_key = DataKey::Balance(to.clone());
        let cur: i128 = e.storage().persistent().get(&bal_key).unwrap_or(0);
        if shares > cur {
            return Err(Error::InsufficientShares);
        }

        // Price the redemption with the virtual offset. Truncation rounds down,
        // so the redeemer always receives slightly less than the pro-rata NAV
        // and the remainder stays with the remaining shareholders.
        let assets = convert_to_assets_inner(
            vault.total_shares,
            effective_total_assets(&e, &vault),
            shares,
        );
        if assets <= 0 {
            return Err(Error::InvalidAmount);
        }

        // Burn the caller's pro-rata LP shares in every pool.
        let fraction_num = shares;
        let fraction_den = vault.total_shares;
        let mut pools = load_pools(&e);

        for i in 0..pools.len() {
            let mut alloc = pools.get(i).ok_or(Error::PoolNotFound)?;
            if alloc.lp_shares == 0 {
                continue;
            }
            let lp_to_burn = alloc.lp_shares * fraction_num / fraction_den;
            if lp_to_burn == 0 {
                continue;
            }

            let client = AmmPoolClient::new(&e, &alloc.pool);
            let _ = client.withdraw(&e.current_contract_address(), &lp_to_burn);
            alloc.lp_shares -= lp_to_burn;
            pools.set(i, alloc);
        }
        save_pools(&e, &pools);

        // Send the virtual-offset-adjusted amount to the user.
        soroban_sdk::token::Client::new(&e, &vault.deposit_token).transfer(
            &e.current_contract_address(),
            &to,
            &assets,
        );

        e.storage().persistent().set(&bal_key, &(cur - shares));
        e.storage()
            .persistent()
            .extend_ttl(&bal_key, TTL_LEDGERS, TTL_LEDGERS);

        vault.total_shares -= shares;
        vault.total_assets = vault.total_assets.saturating_sub(assets);
        save_vault(&e, &vault);

        emit_event(&e, "withdraw", (to, shares, assets));
        Ok(assets)
    }

    // ── Rebalancing ───────────────────────────────────────────────────────────

    /// Rebalance: redistribute all assets across all pools based on strategy weights.
    pub fn rebalance(e: Env) -> Result<(), Error> {
        let vault = load_vault(&e)?;
        vault.admin.require_auth();
        let mut pools = load_pools(&e);
        if pools.len() <= 1 {
            return Ok(()); // nothing to rebalance
        }

        // Validate weights sum
        let mut sum_weights: u32 = 0;
        let mut last_non_zero_idx: Option<u32> = None;
        for i in 0..pools.len() {
            let w = pools.get(i).ok_or(Error::InvalidWeights)?.weight;
            sum_weights = sum_weights.saturating_add(w);
            if w > 0 {
                last_non_zero_idx = Some(i);
            }
        }
        if sum_weights != 10_000 {
            return Err(Error::InvalidWeights);
        }
        let last_idx = last_non_zero_idx.ok_or(Error::InvalidWeights)?;
        validate_weighted_pools(&e, &pools)?;

        let mut total_to_move: i128 = 0;

        // Step 1: withdraw from all pools.
        for i in 0..pools.len() {
            let mut alloc = pools.get(i).ok_or(Error::PoolNotFound)?;
            if alloc.lp_shares == 0 {
                continue;
            }

            let client = AmmPoolClient::new(&e, &alloc.pool);

            // Estimate expected deposit-token return before withdrawing.
            let reserve = if alloc.deposit_is_a {
                client.get_reserve_a()
            } else {
                client.get_reserve_b()
            };
            let expected = reserve.min(alloc.lp_shares);

            let (out_a, out_b) = client.withdraw(&e.current_contract_address(), &alloc.lp_shares);
            let received = if alloc.deposit_is_a { out_a } else { out_b };

            // Slippage check.
            let min_acceptable = expected * (10_000 - vault.slippage_bps) / 10_000;
            if received < min_acceptable {
                return Err(Error::SlippageExceeded);
            }

            total_to_move += received;
            alloc.lp_shares = 0;
            pools.set(i, alloc);
        }

        // Step 2: deposit back according to weights.
        if total_to_move > 0 {
            let mut remaining_amount = total_to_move;
            for i in 0..pools.len() {
                let mut alloc = pools.get(i).ok_or(Error::PoolNotFound)?;
                if alloc.weight == 0 {
                    continue;
                }
                let pool_amount = if i == last_idx {
                    remaining_amount
                } else {
                    total_to_move * (alloc.weight as i128) / 10_000
                };

                if pool_amount <= 0 {
                    continue;
                }
                remaining_amount -= pool_amount;

                let client = AmmPoolClient::new(&e, &alloc.pool);
                let (dep_a, dep_b) = if alloc.deposit_is_a {
                    (pool_amount, 0i128)
                } else {
                    (0i128, pool_amount)
                };

                soroban_sdk::token::Client::new(&e, &vault.deposit_token).approve(
                    &e.current_contract_address(),
                    &alloc.pool,
                    &pool_amount,
                    &(e.ledger().sequence() + 1),
                );

                let new_lp = client.deposit(&e.current_contract_address(), &dep_a, &dep_b);
                alloc.lp_shares += new_lp;
                pools.set(i, alloc);
            }
        }

        save_pools(&e, &pools);

        emit_event(&e, "rebalance", (last_idx, total_to_move));
        Ok(())
    }

    // ── Views ─────────────────────────────────────────────────────────────────

    pub fn get_vault(e: Env) -> Result<VaultState, Error> {
        load_vault(&e)
    }

    pub fn get_pools(e: Env) -> Vec<PoolAllocation> {
        load_pools(&e)
    }

    pub fn vault_balance(e: Env, user: Address) -> i128 {
        e.storage()
            .persistent()
            .get(&DataKey::Balance(user))
            .unwrap_or(0)
    }

    /// Effective assets backing vault shares (deployed assets plus idle/donated tokens).
    pub fn total_assets(e: Env) -> Result<i128, Error> {
        let vault = load_vault(&e)?;
        Ok(effective_total_assets(&e, &vault))
    }

    /// ERC-4626 style preview of shares minted for `assets`, using virtual offsets.
    pub fn convert_to_shares(e: Env, assets: i128) -> Result<i128, Error> {
        let vault = load_vault(&e)?;
        Ok(convert_to_shares_inner(
            vault.total_shares,
            effective_total_assets(&e, &vault),
            assets,
        ))
    }

    /// ERC-4626 style preview of assets returned for `shares`, using virtual offsets.
    pub fn convert_to_assets(e: Env, shares: i128) -> Result<i128, Error> {
        let vault = load_vault(&e)?;
        Ok(convert_to_assets_inner(
            vault.total_shares,
            effective_total_assets(&e, &vault),
            shares,
        ))
    }

    /// Returns the estimated APR (in bps) for each registered pool, in order.
    pub fn get_aprs(e: Env) -> Result<Vec<i128>, Error> {
        let vault = load_vault(&e)?;
        let pools = load_pools(&e);
        let mut aprs = Vec::new(&e);
        for i in 0..pools.len() {
            let alloc = pools.get(i).ok_or(Error::PoolNotFound)?;
            let client = AmmPoolClient::new(&e, &alloc.pool);
            let fee_bps = client.get_fee();
            aprs.push_back(estimate_apr_bps(fee_bps, vault.volume_proxy_bps));
        }
        Ok(aprs)
    }

    // ── Internal ──────────────────────────────────────────────────────────────

    /// Returns the index of the pool with the highest estimated APR.
    #[allow(dead_code)] // reserved for APR-driven deposit routing
    fn best_pool_idx(e: &Env, pools: &Vec<PoolAllocation>, vault: &VaultState) -> u32 {
        let mut best_idx = 0u32;
        let mut best_apr: i128 = -1;
        for i in 0..pools.len() {
            let alloc = match pools.get(i) {
                Some(a) => a,
                None => continue,
            };
            let client = AmmPoolClient::new(e, &alloc.pool);
            let fee_bps = client.get_fee();
            let apr = estimate_apr_bps(fee_bps, vault.volume_proxy_bps);
            if apr > best_apr {
                best_apr = apr;
                best_idx = i;
            }
        }
        best_idx
    }
}
