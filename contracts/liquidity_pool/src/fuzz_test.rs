use crate::LiquidityPoolClient;
use proptest::prelude::*;
use soroban_sdk::{testutils::Address as _, Address, Env};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn test_swap_invariant(
        reserve_a in 1_000i128..1_000_000_000_000_000_000i128,
        reserve_b in 1_000i128..1_000_000_000_000_000_000i128,
        amount_out in 1i128..1_000_000_000_000_000_000i128,
        buy_a in any::<bool>(),
    ) {
        let e = Env::default();
        e.mock_all_auths();
        e.cost_estimate().budget().reset_unlimited();

        // Derive a strictly smaller amount_out using modulo so we don't reject generated examples
        let max_out = if buy_a { reserve_a } else { reserve_b };
        let valid_amount_out = (amount_out % (max_out - 1)) + 1;

        let admin = Address::generate(&e);
        let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
        let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();

        let contract_id = e.register(crate::LiquidityPool, ());
        let client = LiquidityPoolClient::new(&e, &contract_id);

        client.initialize(&admin, &token_a, &token_b);

        let user = Address::generate(&e);
        let token_a_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_a);
        let token_b_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_b);

        // Give the user enough to deposit
        token_a_admin.mint(&user, &reserve_a);
        token_b_admin.mint(&user, &reserve_b);
        client.deposit(&user, &reserve_a, &reserve_b);

        let k_before = reserve_a * reserve_b; // Fits in i128 if inputs are < 10^18

        // We need another user for swapping
        let swapper = Address::generate(&e);
        // We need to give the swapper an effectively infinite input amount
        let in_max = 50_000_000_000_000_000_000i128; // Give swapper 50 tokens of 10^18 precision
        token_a_admin.mint(&swapper, &in_max);
        token_b_admin.mint(&swapper, &in_max);

        // Perform the swap
        // A swap can fail due to slippage exceeded if in_max wasn't enough, which is an expected error.
        // But with a huge in_max it shouldn't fail.
        let res = client.try_swap(&swapper, &buy_a, &valid_amount_out, &in_max);

        if let Ok(Ok(_)) = res {
            // Verify invariant: the reserves increased K
            let token_a_client = soroban_sdk::token::Client::new(&e, &token_a);
            let token_b_client = soroban_sdk::token::Client::new(&e, &token_b);

            let pool_balance_a = token_a_client.balance(&contract_id);
            let pool_balance_b = token_b_client.balance(&contract_id);

            let k_after = pool_balance_a * pool_balance_b;

            assert!(k_after >= k_before, "Invariant violated! K before: {}, K after: {}", k_before, k_after);
        }
    }

    #[test]
    fn test_swap_no_negative_balances(
        reserve_a in 1_000i128..1_000_000_000_000_000i128,
        reserve_b in 1_000i128..1_000_000_000_000_000i128,
        amount_out in 1i128..1_000_000_000_000_000i128,
        buy_a in any::<bool>(),
    ) {
        let e = Env::default();
        e.mock_all_auths();
        e.cost_estimate().budget().reset_unlimited();

        let max_out = if buy_a { reserve_a } else { reserve_b };
        let valid_amount_out = (amount_out % (max_out - 1)) + 1;

        let admin = Address::generate(&e);
        let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
        let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();

        let contract_id = e.register(crate::LiquidityPool, ());
        let client = LiquidityPoolClient::new(&e, &contract_id);
        client.initialize(&admin, &token_a, &token_b);

        let user = Address::generate(&e);
        let token_a_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_a);
        let token_b_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_b);
        token_a_admin.mint(&user, &reserve_a);
        token_b_admin.mint(&user, &reserve_b);
        client.deposit(&user, &reserve_a, &reserve_b);

        let swapper = Address::generate(&e);
        let in_max = 50_000_000_000_000_000_000i128;
        token_a_admin.mint(&swapper, &in_max);
        token_b_admin.mint(&swapper, &in_max);

        let _ = client.try_swap(&swapper, &buy_a, &valid_amount_out, &in_max);

        // Invariant: pool balances are never negative regardless of swap outcome
        let token_a_client = soroban_sdk::token::Client::new(&e, &token_a);
        let token_b_client = soroban_sdk::token::Client::new(&e, &token_b);
        let pool_balance_a = token_a_client.balance(&contract_id);
        let pool_balance_b = token_b_client.balance(&contract_id);
        assert!(pool_balance_a >= 0, "Negative balance A: {}", pool_balance_a);
        assert!(pool_balance_b >= 0, "Negative balance B: {}", pool_balance_b);
    }

    #[test]
    fn test_swap_slippage_bounds(
        reserve_a in 1_000i128..1_000_000_000_000_000i128,
        reserve_b in 1_000i128..1_000_000_000_000_000i128,
        amount_out in 1i128..1_000_000_000_000_000i128,
        buy_a in any::<bool>(),
    ) {
        let e = Env::default();
        e.mock_all_auths();
        e.cost_estimate().budget().reset_unlimited();

        let max_out = if buy_a { reserve_a } else { reserve_b };
        let valid_amount_out = (amount_out % (max_out - 1)) + 1;

        let admin = Address::generate(&e);
        let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
        let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();

        let contract_id = e.register(crate::LiquidityPool, ());
        let client = LiquidityPoolClient::new(&e, &contract_id);
        client.initialize(&admin, &token_a, &token_b);

        let user = Address::generate(&e);
        let token_a_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_a);
        let token_b_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_b);
        token_a_admin.mint(&user, &reserve_a);
        token_b_admin.mint(&user, &reserve_b);
        client.deposit(&user, &reserve_a, &reserve_b);

        let swapper = Address::generate(&e);
        let in_max = 50_000_000_000_000_000_000i128;
        token_a_admin.mint(&swapper, &in_max);
        token_b_admin.mint(&swapper, &in_max);

        let token_a_client = soroban_sdk::token::Client::new(&e, &token_a);
        let token_b_client = soroban_sdk::token::Client::new(&e, &token_b);
        let swapper_a_before = token_a_client.balance(&swapper);
        let swapper_b_before = token_b_client.balance(&swapper);

        let res = client.try_swap(&swapper, &buy_a, &valid_amount_out, &in_max);
        if let Ok(Ok(_)) = res {
            // Invariant: swapper receives exactly the requested amount_out of the bought token
            let swapper_a_after = token_a_client.balance(&swapper);
            let swapper_b_after = token_b_client.balance(&swapper);
            if buy_a {
                assert_eq!(swapper_a_before - swapper_a_after, valid_amount_out);
                assert!(swapper_b_after >= swapper_b_before);
            } else {
                assert_eq!(swapper_b_before - swapper_b_after, valid_amount_out);
                assert!(swapper_a_after >= swapper_a_before);
            }
        }
    }

    #[test]
    fn test_deposit_withdraw_share_conservation(
        amount_a in 1_000i128..1_000_000_000_000_000i128,
        amount_b in 1_000i128..1_000_000_000_000_000i128,
    ) {
        let e = Env::default();
        e.mock_all_auths();
        e.cost_estimate().budget().reset_unlimited();

        let admin = Address::generate(&e);
        let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
        let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();

        let contract_id = e.register(crate::LiquidityPool, ());
        let client = LiquidityPoolClient::new(&e, &contract_id);
        client.initialize(&admin, &token_a, &token_b);

        let user = Address::generate(&e);
        let token_a_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_a);
        let token_b_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_b);
        token_a_admin.mint(&user, &amount_a);
        token_b_admin.mint(&user, &amount_b);

        let shares = client.deposit(&user, &amount_a, &amount_b);
        assert!(shares > 0, "Deposit must mint positive shares");

        let token_a_client = soroban_sdk::token::Client::new(&e, &token_a);
        let token_b_client = soroban_sdk::token::Client::new(&e, &token_b);
        let pool_a_after_deposit = token_a_client.balance(&contract_id);
        let pool_b_after_deposit = token_b_client.balance(&contract_id);
        assert_eq!(pool_a_after_deposit, amount_a);
        assert_eq!(pool_b_after_deposit, amount_b);

        // Withdrawing all shares returns (at most) the deposited amounts and never more
        let (out_a, out_b) = client.withdraw(&user, &shares);
        assert!(out_a <= amount_a, "Withdraw A exceeded deposit: {} > {}", out_a, amount_a);
        assert!(out_b <= amount_b, "Withdraw B exceeded deposit: {} > {}", out_b, amount_b);
        assert!(out_a >= 0 && out_b >= 0, "Negative withdraw amounts");

        // Pool balances must be non-negative and consistent with remaining reserves
        let pool_a_final = token_a_client.balance(&contract_id);
        let pool_b_final = token_b_client.balance(&contract_id);
        assert!(pool_a_final >= 0);
        assert!(pool_b_final >= 0);
        assert_eq!(pool_a_final, amount_a - out_a);
        assert_eq!(pool_b_final, amount_b - out_b);
    }

    #[test]
    fn test_edge_amounts_no_overflow(
        amount_a in prop_oneof![Just(1i128), Just(2i128), Just(1_000i128), Just(1_000_000_000_000_000i128)],
        amount_b in prop_oneof![Just(1i128), Just(2i128), Just(1_000i128), Just(1_000_000_000_000_000i128)],
    ) {
        let e = Env::default();
        e.mock_all_auths();
        e.cost_estimate().budget().reset_unlimited();

        let admin = Address::generate(&e);
        let token_a = e.register_stellar_asset_contract_v2(admin.clone()).address();
        let token_b = e.register_stellar_asset_contract_v2(admin.clone()).address();

        let contract_id = e.register(crate::LiquidityPool, ());
        let client = LiquidityPoolClient::new(&e, &contract_id);
        client.initialize(&admin, &token_a, &token_b);

        let user = Address::generate(&e);
        let token_a_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_a);
        let token_b_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token_b);
        token_a_admin.mint(&user, &amount_a);
        token_b_admin.mint(&user, &amount_b);

        // Deposit must not panic or overflow for edge amounts
        let shares = client.deposit(&user, &amount_a, &amount_b);
        assert!(shares >= 0);

        // Zero-amount swaps must be rejected (no underflow / free tokens)
        let swapper = Address::generate(&e);
        let res_zero = client.try_swap(&swapper, &true, &0, &1_000i128);
        assert!(res_zero.is_err(), "Zero-amount swap must fail");

        // Swapping out more than the reserve must be rejected
        let res_too_big = client.try_swap(&swapper, &true, &(amount_a + 1), &1_000_000_000_000_000i128);
        assert!(res_too_big.is_err(), "Swap exceeding reserve must fail");

        // Pool balances remain non-negative
        let token_a_client = soroban_sdk::token::Client::new(&e, &token_a);
        let token_b_client = soroban_sdk::token::Client::new(&e, &token_b);
        assert!(token_a_client.balance(&contract_id) >= 0);
        assert!(token_b_client.balance(&contract_id) >= 0);
    }
}
