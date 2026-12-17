#![cfg(test)]

extern crate std;

use super::*;
use proptest::prelude::*;
use soroban_sdk::{testutils::{Address as _, Ledger}, token, Address, Env};

fn setup(e: &Env, lp_fee_bps: i128, swap_fee_bps: i128) -> (LiquidityPoolClient<'_>, Address, Address, Address, Address) {
    e.mock_all_auths();
    e.cost_estimate().budget().reset_unlimited();

    let admin = Address::generate(e);
    let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
    let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();
    let contract_id = e.register(LiquidityPool, ());
    let client = LiquidityPoolClient::new(e, &contract_id);
    client.initialize(&admin, &token_a, &token_b);
    client.set_lp_fee_bps(&lp_fee_bps);
    client.set_fee(&swap_fee_bps);
    (client, admin, token_a, token_b, contract_id)
}

fn mint_pair(e: &Env, token_a: &Address, token_b: &Address, user: &Address, amount: i128) {
    token::StellarAssetClient::new(e, token_a).mint(user, &amount);
    token::StellarAssetClient::new(e, token_b).mint(user, &amount);
}

fn pool_token_balances(e: &Env, token_a: &Address, token_b: &Address, pool: &Address) -> (i128, i128) {
    let a = token::Client::new(e, token_a).balance(pool);
    let b = token::Client::new(e, token_b).balance(pool);
    (a, b)
}

#[test]
fn deposit_withdraw_invariant_no_value_created() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, pool_id) = setup(&e, 0, 30);
    let user = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &user, 10_000);

    let shares = client.deposit(&user, &1_000, &2_000);
    let (reserve_a, reserve_b) = client.get_reserves();
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);

    // Accounting invariant: reserves track actual token balances.
    assert_eq!(reserve_a, bal_a);
    assert_eq!(reserve_b, bal_b);
    assert_eq!(client.total_supply(), shares);
    assert_eq!(client.balance(&user), shares);

    let (out_a, out_b) = client.withdraw(&user, &shares);
    // With no fees and full withdrawal, user gets full reserves (integer rounding aside).
    assert_eq!(out_a, 1_000);
    assert_eq!(out_b, 2_000);
    assert_eq!(client.total_supply(), 0);
    let (reserve_a, reserve_b) = client.get_reserves();
    assert_eq!((reserve_a, reserve_b), (0, 0));
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
    assert_eq!((bal_a, bal_b), (0, 0));
}

#[test]
fn proportional_deposit_mints_expected_shares() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let user1 = Address::generate(&e);
    let user2 = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &user1, 10_000);
    mint_pair(&e, &token_a, &token_b, &user2, 10_000);

    let shares1 = client.deposit(&user1, &1_000, &1_000);
    assert_eq!(shares1, 1_000);
    // Proportional deposit should mint same ratio.
    let shares2 = client.deposit(&user2, &500, &500);
    assert_eq!(shares2, 500);
    assert_eq!(client.total_supply(), 1_500);

    // Withdraw second depositor: gets proportional share of reserves.
    let (out_a, out_b) = client.withdraw(&user2, &shares2);
    assert_eq!(out_a, 500);
    assert_eq!(out_b, 500);
}

#[test]
fn swap_preserves_constant_product_invariant() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, pool_id) = setup(&e, 0, 30);
    let lp = Address::generate(&e);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 10_000);
    mint_pair(&e, &token_a, &token_b, &trader, 10_000);
    client.deposit(&lp, &5_000, &5_000);

    let (r0a, r0b) = client.get_reserves();
    let k_before = r0a * r0b;

    // Exact-in swap B -> A.
    let amount_out = client.swap_exact_in(&trader, &true, &100, &0);
    assert!(amount_out > 0);

    let (r1a, r1b) = client.get_reserves();
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
    assert_eq!((r1a, r1b), (bal_a, bal_b));
    let k_after = r1a * r1b;

    // Fee means k should increase (or at least not decrease) for the pool.
    assert!(k_after >= k_before, "k decreased: before={k_before} after={k_after}");

    // Swap in other direction also preserves invariant.
    let out2 = client.swap_exact_in(&trader, &false, &50, &0);
    assert!(out2 > 0);
    let (r2a, r2b) = client.get_reserves();
    assert!(r2a * r2b >= k_after);
}

#[test]
fn swap_fee_accounting_stays_in_pool() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, pool_id) = setup(&e, 0, 100); // 1% swap fee, no LP fee
    let lp = Address::generate(&e);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 20_000);
    mint_pair(&e, &token_a, &token_b, &trader, 20_000);
    client.deposit(&lp, &10_000, &10_000);

    let (ra, rb) = client.get_reserves();
    let k_before = ra * rb;
    let amount_in = 1_000i128;
    let quoted = client.get_amount_out(&false, &amount_in); // A in, B out
    let out = client.swap_exact_in(&trader, &false, &amount_in, &quoted);
    assert_eq!(out, quoted);

    let (ra2, rb2) = client.get_reserves();
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
    assert_eq!((ra2, rb2), (bal_a, bal_b));
    // Exact reserve deltas for A-in/B-out swap.
    assert_eq!(ra2, ra + amount_in);
    assert_eq!(rb2, rb - out);
    // Fee is retained: k grows.
    assert!(ra2 * rb2 > k_before);
    // Quoted output must be less than no-fee constant-product output.
    let no_fee_out = (amount_in * rb) / (ra + amount_in);
    assert!(out < no_fee_out);
}

#[test]
fn lp_fee_accounting_deposit_and_withdraw() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, pool_id) = setup(&e, 100, 30); // 1% LP fee
    let user = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &user, 20_000);

    // Move away from ledger 0 so JIT-penalty logic (which ignores deposit_ledger==0) is exercised.
    e.ledger().set_sequence_number(100);

    let shares = client.deposit(&user, &10_000, &10_000);
    // gross 10000, fee 100 shares => net 9900
    assert_eq!(shares, 9_900);

    let (reserve_a, reserve_b) = client.get_reserves();
    // Full deposit stays in reserves.
    assert_eq!((reserve_a, reserve_b), (10_000, 10_000));
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
    assert_eq!((bal_a, bal_b), (10_000, 10_000));
    // Only net shares were minted.
    assert_eq!(client.total_supply(), 9_900);

    let (out_a, out_b) = client.withdraw(&user, &shares);
    // gross would be 10000 each.
    // LP fee 1% of gross = 100 each.
    // JIT penalty 1% of gross = 100 each (withdrawn within MIN_HOLDING_PERIOD).
    // net = 9800 each.
    assert_eq!(out_a, 9_800);
    assert_eq!(out_b, 9_800);

    // Fees/penalty remain in pool reserves for remaining LPs (none remain here, but accounting holds).
    let (reserve_a, reserve_b) = client.get_reserves();
    let (bal_a, bal_b) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
    assert_eq!((reserve_a, reserve_b), (bal_a, bal_b));
    assert_eq!(reserve_a, 200);
    assert_eq!(reserve_b, 200);
}

#[test]
fn zero_amounts_are_rejected() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let user = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &user, 10_000);

    assert_eq!(client.try_deposit(&user, &0, &100), Err(Ok(Error::InvalidAmount)));
    assert_eq!(client.try_deposit(&user, &100, &0), Err(Ok(Error::InvalidAmount)));
    assert_eq!(client.try_deposit(&user, &-1, &100), Err(Ok(Error::InvalidAmount)));

    let shares = client.deposit(&user, &1_000, &1_000);
    assert!(shares > 0);

    assert_eq!(client.try_withdraw(&user, &0), Err(Ok(Error::InvalidAmount)));
    assert_eq!(client.try_withdraw(&user, &-5), Err(Ok(Error::InvalidAmount)));

    assert_eq!(client.try_swap(&user, &false, &0, &100), Err(Ok(Error::InvalidAmount)));
    assert_eq!(client.try_swap(&user, &false, &10, &-1), Err(Ok(Error::InvalidAmount)));

    assert_eq!(client.try_swap_exact_in(&user, &false, &0, &0), Err(Ok(Error::InvalidAmount)));
    assert_eq!(client.try_swap_exact_in(&user, &false, &10, &-1), Err(Ok(Error::InvalidAmount)));
}

#[test]
fn low_liquidity_and_empty_pool_swap_rejected() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &trader, 10_000);

    // Empty pool / no reserves.
    assert_eq!(
        client.try_swap_exact_in(&trader, &false, &100, &0),
        Err(Ok(Error::InsufficientLiquidity))
    );
    assert_eq!(
        client.try_swap(&trader, &false, &100, &1_000),
        Err(Ok(Error::InsufficientLiquidity))
    );
}

#[test]
fn max_slippage_bounds_are_enforced() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let lp = Address::generate(&e);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 10_000);
    mint_pair(&e, &token_a, &token_b, &trader, 10_000);
    client.deposit(&lp, &1_000, &1_000);

    // Exact-in: min_amount_out too high.
    let quote = client.get_amount_out(&false, &100);
    assert_eq!(
        client.try_swap_exact_in(&trader, &false, &100, &(quote + 1)),
        Err(Ok(Error::SlippageExceeded))
    );

    // Exact-out: in_max too low.
    let required_in = client.get_amount_in(&false, &100);
    assert_eq!(
        client.try_swap(&trader, &false, &100, &(required_in - 1)),
        Err(Ok(Error::SlippageExceeded))
    );

    // Exact bounds should pass.
    let out = client.swap_exact_in(&trader, &false, &100, &quote);
    assert_eq!(out, quote);
    let paid = client.swap(&trader, &false, &50, &client.get_amount_in(&false, &50));
    assert!(paid > 0);
}

#[test]
fn swap_cannot_drain_full_reserve() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let lp = Address::generate(&e);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 10_000);
    mint_pair(&e, &token_a, &token_b, &trader, 100_000);
    client.deposit(&lp, &1_000, &1_000);

    // Asking for full reserve is invalid/impossible for constant product.
    assert_eq!(
        client.try_swap(&trader, &false, &1_000, &i128::MAX),
        Err(Ok(Error::InsufficientLiquidity))
    );
}

#[test]
fn rounding_favors_pool_over_trader() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let lp = Address::generate(&e);
    let trader = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 10_000);
    mint_pair(&e, &token_a, &token_b, &trader, 10_000);
    client.deposit(&lp, &1_001, &1_003); // uneven reserves to force rounding

    let amount_in = 3i128;
    let out = client.get_amount_out(&false, &amount_in);
    if out > 0 {
        let required_in = client.get_amount_in(&false, &out);
        // Round-trip should never let trader pay less than they quoted in.
        assert!(required_in >= amount_in);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn prop_deposit_withdraw_roundtrip_conserves_reserves(
        amount_a in 1_000i128..1_000_000i128,
        amount_b in 1_000i128..1_000_000i128,
        withdraw_bps in 1i128..10_000i128,
    ) {
        let e = Env::default();
        let (client, _admin, token_a, token_b, pool_id) = setup(&e, 0, 30);
        let user = Address::generate(&e);
        mint_pair(&e, &token_a, &token_b, &user, amount_a + amount_b + 10);

        let shares = client.deposit(&user, &amount_a, &amount_b);
        prop_assert!(shares > 0);

        let withdraw_shares = (shares * withdraw_bps) / 10_000;
        prop_assume!(withdraw_shares > 0);
        let (out_a, out_b) = client.withdraw(&user, &withdraw_shares);

        let (ra, rb) = client.get_reserves();
        let (ba, bb) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
        prop_assert_eq!((ra, rb), (ba, bb));
        prop_assert!(out_a >= 0 && out_b >= 0);
        prop_assert!(ra >= 0 && rb >= 0);
        // No value created: withdrawn + remaining == original.
        prop_assert_eq!(out_a + ra, amount_a);
        prop_assert_eq!(out_b + rb, amount_b);
        // Proportionality (floor rounding may leave dust in pool).
        prop_assert!(out_a <= (amount_a * withdraw_shares) / shares + 1);
        prop_assert!(out_b <= (amount_b * withdraw_shares) / shares + 1);
    }

    #[test]
    fn prop_swap_exact_in_maintains_k_and_slippage(
        reserve_a in 10_000i128..10_000_000i128,
        reserve_b in 10_000i128..10_000_000i128,
        amount_in in 1i128..100_000i128,
        buy_a in any::<bool>(),
    ) {
        let e = Env::default();
        let (client, _admin, token_a, token_b, pool_id) = setup(&e, 0, 30);
        let lp = Address::generate(&e);
        let trader = Address::generate(&e);
        token::StellarAssetClient::new(&e, &token_a).mint(&lp, &reserve_a);
        token::StellarAssetClient::new(&e, &token_b).mint(&lp, &reserve_b);
        token::StellarAssetClient::new(&e, &token_a).mint(&trader, &amount_in.saturating_mul(2).max(1));
        token::StellarAssetClient::new(&e, &token_b).mint(&trader, &amount_in.saturating_mul(2).max(1));
        client.deposit(&lp, &reserve_a, &reserve_b);

        let (r0a, r0b) = client.get_reserves();
        let k_before = r0a * r0b;
        let quote = client.get_amount_out(&buy_a, &amount_in);
        prop_assume!(quote > 0);

        let out = client.swap_exact_in(&trader, &buy_a, &amount_in, &quote);
        prop_assert_eq!(out, quote);

        let (r1a, r1b) = client.get_reserves();
        let (ba, bb) = pool_token_balances(&e, &token_a, &token_b, &pool_id);
        prop_assert_eq!((r1a, r1b), (ba, bb));
        prop_assert!(r1a * r1b >= k_before);

        // Quote below actual should fail (max-slippage guard).
        let small_in = amount_in.max(2) / 2;
        let quote2 = client.get_amount_out(&buy_a, &small_in);
        if quote2 > 0 {
            let err = client.try_swap_exact_in(&trader, &buy_a, &small_in, &(quote2 + 1));
            prop_assert_eq!(err, Err(Ok(Error::SlippageExceeded)));
        }
    }
}

#[test]
fn deposit_uses_min_ratio_no_free_shares() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let lp = Address::generate(&e);
    let user = Address::generate(&e);
    mint_pair(&e, &token_a, &token_b, &lp, 10_000);
    mint_pair(&e, &token_a, &token_b, &user, 10_000);
    client.deposit(&lp, &1_000, &1_000);

    // Unbalanced deposit: extra token_b should not mint extra shares (min-ratio minting).
    let shares = client.deposit(&user, &100, &500);
    assert_eq!(shares, 100);

    // Move past MIN_HOLDING_PERIOD so this test isolates min-ratio accounting (not JIT penalty).
    e.ledger().set_sequence_number(e.ledger().sequence() + MIN_HOLDING_PERIOD);
    let (out_a, out_b) = client.withdraw(&user, &shares);

    // Shares represent 100/1100 of pool reserves (1100 A, 1500 B after deposit).
    // The excess 400 B was deposited but not matched by A, so it is donated to the pool;
    // min-ratio prevents minting extra shares for it.
    assert_eq!(out_a, 100);
    assert_eq!(out_b, 136);
    let (reserve_a, reserve_b) = client.get_reserves();
    assert_eq!(reserve_a, 1000);
    assert_eq!(reserve_b, 1364);
}

#[test]
fn zero_liquidity_withdraw_rejected() {
    let e = Env::default();
    let (client, _admin, token_a, token_b, _pool_id) = setup(&e, 0, 30);
    let user = Address::generate(&e);
    // No deposits => no shares.
    assert_eq!(client.try_withdraw(&user, &1), Err(Ok(Error::InsufficientShares)));
}
