use super::*;
use soroban_sdk::{contract, contractimpl, contracttype, testutils::Address as _, Address, Env};

// ── Mock receivers ───────────────────────────────────────────────────────────

pub mod good {
    use super::*;
    /// A well-behaved receiver that repays amount + fee.
    #[contract]
    pub struct GoodReceiver;

    #[contractimpl]
    impl GoodReceiver {
        pub fn execute_operation(
            e: Env,
            token: Address,
            amount: i128,
            fee: i128,
            _initiator: Address,
        ) {
            // Repay amount + fee back to the caller (the vault).
            let vault = e
                .storage()
                .instance()
                .get(&good::GoodReceiverDataKey::Vault)
                .unwrap();
            soroban_sdk::token::Client::new(&e, &token).transfer(
                &e.current_contract_address(),
                &vault,
                &(amount + fee),
            );
        }

        /// Helper: store the vault address so the receiver knows where to repay.
        pub fn set_vault(e: Env, vault: Address) {
            e.storage()
                .instance()
                .set(&good::GoodReceiverDataKey::Vault, &vault);
        }
    }

    #[contracttype]
    #[derive(Clone)]
    enum GoodReceiverDataKey {
        Vault,
    }
}

// ─────────────────────────────────────────────────────────────────────────────

/// A receiver that does NOT repay — the flash loan must revert.
#[contract]
pub struct BadReceiver;

#[contractimpl]
impl BadReceiver {
    pub fn execute_operation(
        _e: Env,
        _token: Address,
        _amount: i128,
        _fee: i128,
        _initiator: Address,
    ) {
        // Intentionally do nothing — don't repay.
    }
}

// ─────────────────────────────────────────────────────────────────────────────

pub mod partial {
    use super::*;
    /// A receiver that only repays part of the loan (amount but not fee).
    #[contract]
    pub struct PartialReceiver;

    #[contractimpl]
    impl PartialReceiver {
        pub fn execute_operation(
            e: Env,
            token: Address,
            amount: i128,
            _fee: i128,
            _initiator: Address,
        ) {
            // Repay only the principal, not the fee.
            let vault: Address = e
                .storage()
                .instance()
                .get(&partial::PartialReceiverDataKey::Vault)
                .unwrap();
            soroban_sdk::token::Client::new(&e, &token).transfer(
                &e.current_contract_address(),
                &vault,
                &amount,
            );
        }

        pub fn set_vault(e: Env, vault: Address) {
            e.storage()
                .instance()
                .set(&partial::PartialReceiverDataKey::Vault, &vault);
        }
    }

    #[contracttype]
    #[derive(Clone)]
    enum PartialReceiverDataKey {
        Vault,
    }
}

// ─────────────────────────────────────────────────────────────────────────────

pub mod overpay {
    use super::*;
    /// A receiver that overpays (returns more than required).
    #[contract]
    pub struct OverpayReceiver;

    #[contractimpl]
    impl OverpayReceiver {
        pub fn execute_operation(
            e: Env,
            token: Address,
            amount: i128,
            fee: i128,
            _initiator: Address,
        ) {
            let vault: Address = e
                .storage()
                .instance()
                .get(&overpay::OverpayReceiverDataKey::Vault)
                .unwrap();
            // Overpay by 100 extra.
            let overpay = amount + fee + 100;
            soroban_sdk::token::Client::new(&e, &token).transfer(
                &e.current_contract_address(),
                &vault,
                &overpay,
            );
        }

        pub fn set_vault(e: Env, vault: Address) {
            e.storage()
                .instance()
                .set(&overpay::OverpayReceiverDataKey::Vault, &vault);
        }
    }

    #[contracttype]
    #[derive(Clone)]
    enum OverpayReceiverDataKey {
        Vault,
    }
}

// ─────────────────────────────────────────────────────────────────────────────

pub mod reentrant {
    use super::*;
    /// A receiver that tries to re-enter flash_loan during the callback.
    #[contract]
    pub struct ReentrantReceiver;

    #[contractimpl]
    impl ReentrantReceiver {
        pub fn execute_operation(
            e: Env,
            token: Address,
            amount: i128,
            fee: i128,
            initiator: Address,
        ) {
            let vault: Address = e
                .storage()
                .instance()
                .get(&reentrant::ReentrantReceiverDataKey::Vault)
                .unwrap();

            // Try to re-enter the vault with another flash loan.
            let vault_client = FlashLoanVaultClient::new(&e, &vault);
            // This should fail with Reentrancy error.
            vault_client.flash_loan(&initiator, &e.current_contract_address(), &amount);

            // If we somehow get here, repay the original loan.
            soroban_sdk::token::Client::new(&e, &token).transfer(
                &e.current_contract_address(),
                &vault,
                &(amount + fee),
            );
        }

        pub fn set_vault(e: Env, vault: Address) {
            e.storage()
                .instance()
                .set(&reentrant::ReentrantReceiverDataKey::Vault, &vault);
        }
    }

    #[contracttype]
    #[derive(Clone)]
    enum ReentrantReceiverDataKey {
        Vault,
    }
}

// ─────────────────────────────────────────────────────────────────────────────

pub mod non_compliant {
    use super::*;
    /// A contract that does NOT implement the FlashLoanReceiver interface.
    #[contract]
    pub struct NonCompliantReceiver;

    #[contractimpl]
    impl NonCompliantReceiver {
        /// Intentionally does not implement execute_operation.
        pub fn dummy(_e: Env) {}
    }
}

// ── Test helpers ─────────────────────────────────────────────────────────────

struct TestSetup {
    e: Env,
    vault_id: Address,
    vault_client: FlashLoanVaultClient<'static>,
    token: Address,
    token_admin: soroban_sdk::token::StellarAssetClient<'static>,
    token_client: soroban_sdk::token::Client<'static>,
    admin: Address,
}

// SAFETY: TestSetup is only used in single-threaded tests.
unsafe impl Send for TestSetup {}
unsafe impl Sync for TestSetup {}

fn setup() -> TestSetup {
    let e = Env::default();
    e.mock_all_auths();
    e.cost_estimate().budget().reset_unlimited();

    let admin = Address::generate(&e);
    let token = e
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let token_admin = soroban_sdk::token::StellarAssetClient::new(&e, &token);
    let token_client = soroban_sdk::token::Client::new(&e, &token);

    let vault_id = e.register(FlashLoanVault, ());
    let vault_client = FlashLoanVaultClient::new(&e, &vault_id);

    vault_client.initialize(&admin, &token);

    TestSetup {
        e,
        vault_id,
        vault_client,
        token,
        token_admin,
        token_client,
        admin,
    }
}

fn fund_vault(setup: &TestSetup, amount: i128) {
    setup.token_admin.mint(&setup.admin, &amount);
    setup.vault_client.deposit(&setup.admin, &amount);
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[test]
fn test_initialize() {
    let s = setup();
    assert_eq!(s.vault_client.get_admin(), s.admin);
    assert_eq!(s.vault_client.get_token(), s.token);
    assert_eq!(s.vault_client.get_fee(), DEFAULT_FEE_BPS);
    assert_eq!(s.vault_client.get_flash_fee_bps(), DEFAULT_FLASH_FEE_BPS);
    assert_eq!(s.vault_client.get_total_deposited(), 0);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn test_double_initialization() {
    let s = setup();
    let another_admin = Address::generate(&s.e);
    s.vault_client.initialize(&another_admin, &s.token);
}

#[test]
fn test_deposit_withdraw() {
    let s = setup();

    // Deposit 10_000 tokens.
    s.token_admin.mint(&s.admin, &10_000);
    s.vault_client.deposit(&s.admin, &10_000);

    assert_eq!(s.vault_client.get_available(), 10_000);
    assert_eq!(s.vault_client.get_total_deposited(), 10_000);

    // Withdraw 3_000.
    s.vault_client.withdraw(&s.admin, &3_000);
    assert_eq!(s.vault_client.get_available(), 7_000);
    assert_eq!(s.vault_client.get_total_deposited(), 7_000);
    assert_eq!(s.token_client.balance(&s.admin), 3_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn test_deposit_unauthorized() {
    let s = setup();
    let stranger = Address::generate(&s.e);
    s.token_admin.mint(&stranger, &1_000);
    s.vault_client.deposit(&stranger, &1_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #3)")]
fn test_withdraw_unauthorized() {
    let s = setup();
    fund_vault(&s, 5_000);
    let stranger = Address::generate(&s.e);
    s.vault_client.withdraw(&stranger, &1_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #10)")]
fn test_withdraw_exceeds_deposited() {
    let s = setup();
    fund_vault(&s, 1_000);
    s.vault_client.withdraw(&s.admin, &2_000);
}

#[test]
fn test_set_fee() {
    let s = setup();
    assert_eq!(s.vault_client.get_fee(), DEFAULT_FEE_BPS);
    assert_eq!(s.vault_client.get_flash_fee_bps(), 5);

    s.vault_client.set_flash_fee_bps(&50);
    assert_eq!(s.vault_client.get_flash_fee_bps(), 50);
    assert_eq!(s.vault_client.get_fee(), 50);

    s.vault_client.set_fee(&0);
    assert_eq!(s.vault_client.get_fee(), 0);
    assert_eq!(s.vault_client.get_flash_fee_bps(), 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #8)")]
fn test_set_fee_invalid() {
    let s = setup();
    s.vault_client.set_fee(&101); // Over MAX_FEE_BPS
}

// ── Granular borrow pause (Issue #320) ───────────────────────────────────────

#[test]
fn test_borrow_pause_blocks_flash_loan_and_borrow_and_resume_allows() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    let initiator = Address::generate(&s.e);
    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver.set_vault(&s.vault_id);

    assert_eq!(s.vault_client.get_borrow_paused(), false);
    s.vault_client.pause_borrow();
    assert_eq!(s.vault_client.get_borrow_paused(), true);

    // While paused, flash-loan style borrows must fail with BorrowPaused.
    let flash_loan_res = s
        .vault_client
        .try_flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(flash_loan_res, Err(Ok(Error::BorrowPaused)));
    // While paused, borrowing must fail with BorrowPaused.
    let res = s
        .vault_client
        .try_flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(res, Err(Ok(Error::BorrowPaused)));

    let borrow_res = s.vault_client.try_borrow(&receiver_id, &5_000);
    assert_eq!(borrow_res, Err(Ok(Error::BorrowPaused)));

    // Resume and both borrowing entrypoints work again.
    s.vault_client.resume_borrow();
    assert_eq!(s.vault_client.get_borrow_paused(), false);

    let flash_loan_fee = s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(flash_loan_fee, 0);

    let borrow_fee = s.vault_client.borrow(&receiver_id, &5_000);
    assert_eq!(borrow_fee, 0);
}

#[test]
fn test_borrow_pause_does_not_affect_deposit_withdraw() {
    let s = setup();

    s.vault_client.pause_borrow();

    // Deposit/withdraw should still function normally.
    s.token_admin.mint(&s.admin, &3_000);
    s.vault_client.deposit(&s.admin, &3_000);
    assert_eq!(s.vault_client.get_available(), 3_000);

    s.vault_client.withdraw(&s.admin, &1_000);
    assert_eq!(s.vault_client.get_available(), 2_000);
    assert_eq!(s.token_client.balance(&s.admin), 1_000);
}

// ── Flash loan: success ──────────────────────────────────────────────────────

#[test]
fn test_flash_loan_success_zero_fee() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    // Deploy good receiver.
    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // The receiver needs tokens to repay. In a real scenario it would earn
    // them from arbitrage. Here we pre-fund it with enough.
    // With 0 fee, it just needs to return the borrowed amount.
    let initiator = Address::generate(&s.e);

    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(fee, 0);

    // Vault balance should be unchanged (5_000 returned).
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_flash_loan_with_fee() {
    let s = setup();
    fund_vault(&s, 10_000);

    // Set 1% fee (100 bps).
    s.vault_client.set_fee(&100);

    // Deploy good receiver and pre-fund it with extra tokens for the fee.
    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver with enough for the fee: 5000 * 100 / 10000 = 50.
    s.token_admin.mint(&receiver_id, &50);

    let initiator = Address::generate(&s.e);
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(fee, 50);

    // Vault should now have 10_000 + 50 = 10_050.
    assert_eq!(s.vault_client.get_available(), 10_050);
    // Accumulated fees should reflect the fee.
    assert_eq!(s.vault_client.get_accumulated_fees(), 50);
    assert_eq!(s.vault_client.get_total_deposited(), 10_000);

    // Admin collects fees.
    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 50);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    assert_eq!(s.token_client.balance(&s.admin), 50);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_flash_loan_borrow_entire_vault() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    let initiator = Address::generate(&s.e);

    // Borrow 100% of the vault.
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &10_000);
    assert_eq!(fee, 0);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

// ── Flash loan: failures ─────────────────────────────────────────────────────

// #[test]
// #[should_panic(expected = "flash loan not repaid")]
// fn test_flash_loan_no_repay() {
//     let s = setup();
//     fund_vault(&s, 10_000);
//
//     let receiver_id = s.e.register(bad::BadReceiver, ());
//     let initiator = Address::generate(&s.e);
//
//     // Bad receiver doesn't repay — entire transaction should revert.
//     s.vault_client
//         .flash_loan(&initiator, &receiver_id, &5_000);
// }
//
// #[test]
// #[should_panic(expected = "flash loan not repaid")]
// fn test_flash_loan_partial_repay() {
//     let s = setup();
//     fund_vault(&s, 10_000);
//
//     // Set fee so partial repay (principal only) is insufficient.
//     s.vault_client.set_fee(&100);
//
//     let receiver_id = s.e.register(partial::PartialReceiver, ());
//     let receiver_client = partial::PartialReceiverClient::new(&s.e, &receiver_id);
//     receiver_client.set_vault(&s.vault_id);
//
//     let initiator = Address::generate(&s.e);
//
//     // Partial receiver repays principal but not fee → revert.
//     s.vault_client
//         .flash_loan(&initiator, &receiver_id, &5_000);
// }

#[test]
fn test_flash_loan_no_repay_returns_error() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(BadReceiver, ());
    let initiator = Address::generate(&s.e);

    let result = s
        .vault_client
        .try_flash_loan(&initiator, &receiver_id, &5_000);

    assert_eq!(result, Err(Ok(Error::LoanNotRepaid)));
    assert_eq!(s.vault_client.get_available(), 10_000);
    assert_eq!(s.token_client.balance(&receiver_id), 0);
}

#[test]
fn test_flash_loan_partial_repay_returns_error() {
    let s = setup();
    fund_vault(&s, 10_000);

    // Set fee so partial repay (principal only) is insufficient.
    s.vault_client.set_fee(&100);

    let receiver_id = s.e.register(partial::PartialReceiver, ());
    let receiver_client = partial::PartialReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    let initiator = Address::generate(&s.e);

    let result = s
        .vault_client
        .try_flash_loan(&initiator, &receiver_id, &5_000);

    assert_eq!(result, Err(Ok(Error::LoanNotRepaid)));
    assert_eq!(s.vault_client.get_available(), 10_000);
    assert_eq!(s.vault_client.get_total_deposited(), 10_000);
}

#[test]
fn test_flash_loan_overpay() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    let receiver_id = s.e.register(overpay::OverpayReceiver, ());
    let receiver_client = overpay::OverpayReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver with 100 extra tokens for the overpayment.
    s.token_admin.mint(&receiver_id, &100);

    let initiator = Address::generate(&s.e);

    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
    assert_eq!(fee, 0);

    // Vault should now have 10_000 + 100 (overpayment stays in vault).
    assert_eq!(s.vault_client.get_available(), 10_100);
}

// ── Flash loan: reentrancy ───────────────────────────────────────────────────

#[test]
#[should_panic(expected = "Contract re-entry is not allowed")]
fn test_reentrancy_guard() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(reentrant::ReentrantReceiver, ());
    let receiver_client = reentrant::ReentrantReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    let initiator = Address::generate(&s.e);

    // Reentrant receiver tries to call flash_loan again during callback.
    // Should fail with Reentrancy error.
    s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
}

#[test]
fn test_mutations_reject_while_flash_loan_active() {
    let s = setup();
    fund_vault(&s, 10_000);

    s.e.as_contract(&s.vault_id, || {
        set_flash_loan_active(&s.e, true);
    });

    assert_eq!(
        s.vault_client.try_deposit(&s.admin, &1),
        Err(Ok(Error::Reentrancy))
    );
    assert_eq!(
        s.vault_client.try_withdraw(&s.admin, &1),
        Err(Ok(Error::Reentrancy))
    );
    assert_eq!(s.vault_client.try_set_fee(&25), Err(Ok(Error::Reentrancy)));
    assert_eq!(
        s.vault_client.try_set_paused(&s.admin, &true),
        Err(Ok(Error::Reentrancy))
    );
    assert_eq!(
        s.vault_client
            .try_emergency_pause(&soroban_sdk::vec![&s.e, s.admin.clone()]),
        Err(Ok(Error::Reentrancy))
    );

    s.e.as_contract(&s.vault_id, || {
        set_flash_loan_active(&s.e, false);
    });

    assert_eq!(s.vault_client.get_fee(), DEFAULT_FEE_BPS);
    assert_eq!(s.vault_client.get_flash_fee_bps(), DEFAULT_FLASH_FEE_BPS);
    assert_eq!(s.vault_client.get_available(), 10_000);
    assert_eq!(s.vault_client.get_total_deposited(), 10_000);
    assert_eq!(s.token_client.balance(&s.admin), 0);
}

// ── Flash loan: edge cases ───────────────────────────────────────────────────

#[test]
#[should_panic(expected = "Error(Contract, #6)")]
fn test_flash_loan_exceeds_vault_balance() {
    let s = setup();
    fund_vault(&s, 1_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let initiator = Address::generate(&s.e);

    // Borrow more than available.
    s.vault_client.flash_loan(&initiator, &receiver_id, &5_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #7)")]
fn test_flash_loan_zero_amount() {
    let s = setup();
    fund_vault(&s, 1_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let initiator = Address::generate(&s.e);

    s.vault_client.flash_loan(&initiator, &receiver_id, &0);
}

#[test]
#[should_panic(expected = "Error(Contract, #7)")]
fn test_flash_loan_negative_amount() {
    let s = setup();
    fund_vault(&s, 1_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let initiator = Address::generate(&s.e);

    s.vault_client.flash_loan(&initiator, &receiver_id, &-100);
}

// ── Multiple flash loans in sequence ─────────────────────────────────────────

#[test]
fn test_sequential_flash_loans() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    let initiator = Address::generate(&s.e);

    // Execute multiple flash loans in sequence (not nested).
    for _ in 0..3 {
        let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &3_000);
        assert_eq!(fee, 0);
    }

    // Vault balance should be unchanged.
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_sequential_flash_loans_with_fee() {
    let s = setup();
    fund_vault(&s, 10_000);

    // 50 bps fee = 0.5%.
    s.vault_client.set_fee(&50);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver with enough for 3 fees: 3 * (3000 * 50 / 10000) = 3 * 15 = 45.
    s.token_admin.mint(&receiver_id, &45);

    let initiator = Address::generate(&s.e);

    let mut total_fees: i128 = 0;
    for _ in 0..3 {
        let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &3_000);
        assert_eq!(fee, 15);
        total_fees += fee;
    }

    assert_eq!(total_fees, 45);
    assert_eq!(s.vault_client.get_available(), 10_045);
    assert_eq!(s.vault_client.get_accumulated_fees(), 45);

    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 45);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    assert_eq!(s.token_client.balance(&s.admin), 45);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

// ── Borrow (alias) tests ───────────────────────────────────────────────────

#[test]
fn test_borrow_success_zero_fee() {
    let s = setup();
    fund_vault(&s, 10_000);
    s.vault_client.set_fee(&0);

    // Deploy good receiver and have it repay to the vault.
    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Borrow 5_000 with 0 fee.
    let fee = s.vault_client.borrow(&receiver_id, &5_000);
    assert_eq!(fee, 0);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_borrow_with_fee() {
    let s = setup();
    fund_vault(&s, 10_000);

    // Set 1% fee (100 bps).
    s.vault_client.set_fee(&100);

    // Deploy good receiver and pre-fund it with extra tokens for the fee.
    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver with enough for the fee: 5000 * 100 / 10000 = 50.
    s.token_admin.mint(&receiver_id, &50);

    let fee = s.vault_client.borrow(&receiver_id, &5_000);
    assert_eq!(fee, 50);

    // Vault should now have 10_000 + 50 = 10_050.
    assert_eq!(s.vault_client.get_available(), 10_050);
    assert_eq!(s.vault_client.get_accumulated_fees(), 50);
    assert_eq!(s.vault_client.get_total_deposited(), 10_000);

    // Admin collects fees.
    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 50);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    assert_eq!(s.token_client.balance(&s.admin), 50);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

// ── View functions ───────────────────────────────────────────────────────────

#[test]
fn test_get_available_empty_vault() {
    let s = setup();
    assert_eq!(s.vault_client.get_available(), 0);
}

#[test]
fn test_get_available_after_deposit() {
    let s = setup();
    fund_vault(&s, 5_000);
    assert_eq!(s.vault_client.get_available(), 5_000);
}

// ── Flash loan: interface verification ──────────────────────────────────────

#[test]
fn test_flash_loan_non_compliant_receiver_returns_error() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(non_compliant::NonCompliantReceiver, ());
    let initiator = Address::generate(&s.e);

    let result = s
        .vault_client
        .try_flash_loan(&initiator, &receiver_id, &5_000);

    assert!(result.is_err());
    // Vault funds should remain intact.
    assert_eq!(s.vault_client.get_available(), 10_000);
    assert_eq!(s.token_client.balance(&receiver_id), 0);
}

#[test]
fn test_borrow_non_compliant_receiver_returns_error() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(non_compliant::NonCompliantReceiver, ());
    let result = s.vault_client.try_borrow(&receiver_id, &5_000);
    assert!(result.is_err());
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_flash_loan_small_amount_fee_evasion_prevention() {
    let s = setup();
    fund_vault(&s, 10_000);

    // Set 50 bps fee (0.5%).
    s.vault_client.set_fee(&50);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver with fee.
    s.token_admin.mint(&receiver_id, &5);

    let initiator = Address::generate(&s.e);

    // Borrow small amount (100 units). Without ceiling division, 100 * 50 / 10000 = 0.
    // With ceiling division, (100 * 50 + 9999) / 10000 = 1.
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &100);
    assert_eq!(fee, 1);
}

#[test]
fn test_borrow_repayment_failure_returns_error() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(BadReceiver, ());
    let result = s.vault_client.try_borrow(&receiver_id, &5_000);

    assert_eq!(result, Err(Ok(Error::LoanNotRepaid)));
}

// ── Fee accumulation & collection (Issue #1341) ──────────────────────────────

#[test]
fn test_default_fee_bps_is_5_and_collect_fees() {
    let s = setup();
    fund_vault(&s, 10_000);

    // Verify default fee is 5 bps = 0.05%.
    assert_eq!(s.vault_client.get_flash_fee_bps(), 5);
    assert_eq!(s.vault_client.get_fee(), 5);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // 10_000 * 5 bps = 5 tokens.
    // Pre-fund receiver with 5 tokens for the fee.
    s.token_admin.mint(&receiver_id, &5);

    let initiator = Address::generate(&s.e);
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &10_000);
    assert_eq!(fee, 5);

    // Borrower fee was deducted: receiver has 0 tokens left.
    assert_eq!(s.token_client.balance(&receiver_id), 0);

    // Fee is held in vault and accumulated.
    assert_eq!(s.vault_client.get_available(), 10_005);
    assert_eq!(s.vault_client.get_accumulated_fees(), 5);

    // Fully claimable by admin via collect_fees().
    let admin_bal_before = s.token_client.balance(&s.admin);
    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 5);

    // Accumulated fees in vault reset to 0.
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    // Vault balance returns to principal.
    assert_eq!(s.vault_client.get_available(), 10_000);
    // Admin received the collected fees.
    assert_eq!(
        s.token_client.balance(&s.admin),
        admin_bal_before + 5
    );
}

#[test]
fn test_collect_fees_empty() {
    let s = setup();
    fund_vault(&s, 10_000);

    // No fees accumulated yet.
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    let admin_bal_before = s.token_client.balance(&s.admin);

    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 0);
    assert_eq!(s.token_client.balance(&s.admin), admin_bal_before);
    assert_eq!(s.vault_client.get_available(), 10_000);
}

#[test]
fn test_collect_fees_to_custom_destination() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    s.token_admin.mint(&receiver_id, &5);

    let initiator = Address::generate(&s.e);
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &10_000);
    assert_eq!(fee, 5);

    let treasury = Address::generate(&s.e);
    let collected = s.vault_client.collect_fees_to(&treasury);
    assert_eq!(collected, 5);
    assert_eq!(s.token_client.balance(&treasury), 5);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
fn test_borrow_accumulates_fees_and_admin_claims() {
    let s = setup();
    fund_vault(&s, 10_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Pre-fund receiver for 5 bps on 10,000 borrow = 5.
    s.token_admin.mint(&receiver_id, &5);

    let fee = s.vault_client.borrow(&receiver_id, &10_000);
    assert_eq!(fee, 5);

    assert_eq!(s.vault_client.get_accumulated_fees(), 5);
    assert_eq!(s.vault_client.get_available(), 10_005);

    let admin_bal_before = s.token_client.balance(&s.admin);
    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 5);
    assert_eq!(s.token_client.balance(&s.admin), admin_bal_before + 5);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
fn test_set_flash_fee_bps_updates_calculation() {
    let s = setup();
    fund_vault(&s, 20_000);

    // Change fee to 20 bps (0.2%).
    s.vault_client.set_flash_fee_bps(&20);
    assert_eq!(s.vault_client.get_flash_fee_bps(), 20);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // 10_000 * 20 / 10000 = 20.
    s.token_admin.mint(&receiver_id, &20);

    let initiator = Address::generate(&s.e);
    let fee = s.vault_client.flash_loan(&initiator, &receiver_id, &10_000);
    assert_eq!(fee, 20);
    assert_eq!(s.vault_client.get_accumulated_fees(), 20);

    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, 20);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
fn test_eip3156_flash_fee_ceiling_rounding() {
    let s = setup();
    fund_vault(&s, 20_000);

    // Default fee is 5 bps (0.05%).
    // For 1 stroop: (1 * 5 + 9999) / 10000 = 10004 / 10000 = 1.
    let fee_1 = s.vault_client.flash_fee(&s.token, &1);
    assert_eq!(fee_1, 1);

    // For 10_000: (10_000 * 5 + 9999) / 10000 = 59999 / 10000 = 5.
    let fee_10k = s.vault_client.flash_fee(&s.token, &10_000);
    assert_eq!(fee_10k, 5);

    // For 2_000: (2000 * 5 + 9999) / 10000 = 19999 / 10000 = 1.
    let fee_2k = s.vault_client.flash_fee(&s.token, &2_000);
    assert_eq!(fee_2k, 1);
}

#[test]
fn test_eip3156_flash_fee_unsupported_token() {
    let s = setup();
    let unsupported_token = Address::generate(&s.e);
    let res = s.vault_client.try_flash_fee(&unsupported_token, &10_000);
    assert_eq!(res, Err(Ok(Error::UnsupportedToken)));
}

#[test]
fn test_eip3156_max_flash_loan_available_and_paused() {
    let s = setup();
    fund_vault(&s, 50_000);

    // When active and token matches:
    assert_eq!(s.vault_client.max_flash_loan(&s.token), 50_000);

    // When token does not match:
    let unsupported_token = Address::generate(&s.e);
    assert_eq!(s.vault_client.max_flash_loan(&unsupported_token), 0);

    // When borrow paused:
    s.vault_client.pause_borrow();
    assert_eq!(s.vault_client.max_flash_loan(&s.token), 0);

    // Resumed:
    s.vault_client.resume_borrow();
    assert_eq!(s.vault_client.max_flash_loan(&s.token), 50_000);
}

#[test]
fn test_fee_exempt_address_pays_zero_fee() {
    let s = setup();
    fund_vault(&s, 20_000);

    let liquidator = Address::generate(&s.e);
    assert_eq!(s.vault_client.is_fee_exempt(&liquidator), false);

    // Admin sets liquidator as fee exempt
    s.vault_client.set_fee_exempt(&liquidator, &true);
    assert_eq!(s.vault_client.is_fee_exempt(&liquidator), true);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);

    // Fee-exempt initiator pays 0 fee
    let fee = s.vault_client.flash_loan(&liquidator, &receiver_id, &10_000);
    assert_eq!(fee, 0);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

// ── Repayment, limits, empty vault, and balance invariants (Issue #1620) ─────

#[test]
fn test_empty_vault_rejects_flash_loan_and_borrow() {
    let s = setup();
    assert_eq!(s.vault_client.get_available(), 0);
    assert_eq!(s.vault_client.max_flash_loan(&s.token), 0);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);
    let initiator = Address::generate(&s.e);

    assert_eq!(
        s.vault_client.try_flash_loan(&initiator, &receiver_id, &1),
        Err(Ok(Error::InsufficientVaultBalance))
    );
    assert_eq!(
        s.vault_client.try_borrow(&receiver_id, &1),
        Err(Ok(Error::InsufficientVaultBalance))
    );
    assert_eq!(s.vault_client.get_available(), 0);
    assert_eq!(s.vault_client.get_total_deposited(), 0);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
fn test_max_loan_limit_and_exceeds_limit_reverts() {
    let s = setup();
    fund_vault(&s, 25_000);
    s.vault_client.set_flash_fee_bps(&100); // 1%

    let max_loan = s.vault_client.max_flash_loan(&s.token);
    assert_eq!(max_loan, 25_000);

    let receiver_id = s.e.register(good::GoodReceiver, ());
    let receiver_client = good::GoodReceiverClient::new(&s.e, &receiver_id);
    receiver_client.set_vault(&s.vault_id);
    let initiator = Address::generate(&s.e);

    // Borrowing 1 stroop above max_loan must fail without altering vault state.
    assert_eq!(
        s.vault_client
            .try_flash_loan(&initiator, &receiver_id, &(max_loan + 1)),
        Err(Ok(Error::InsufficientVaultBalance))
    );
    assert_eq!(s.vault_client.get_available(), 25_000);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);

    // Borrowing exact max_loan succeeds with exact fee.
    let expected_fee = s.vault_client.flash_fee(&s.token, &max_loan);
    assert_eq!(expected_fee, 250);
    s.token_admin.mint(&receiver_id, &expected_fee);

    let fee = s
        .vault_client
        .flash_loan(&initiator, &receiver_id, &max_loan);
    assert_eq!(fee, expected_fee);
    assert_eq!(s.vault_client.get_available(), 25_250);
    assert_eq!(s.vault_client.get_accumulated_fees(), 250);
}

#[test]
fn test_failed_repayment_reverts_state_and_preserves_vault_invariant() {
    let s = setup();
    fund_vault(&s, 15_000);
    s.vault_client.set_flash_fee_bps(&50);

    let bad_receiver = s.e.register(BadReceiver, ());
    let partial_receiver = s.e.register(partial::PartialReceiver, ());
    partial::PartialReceiverClient::new(&s.e, &partial_receiver).set_vault(&s.vault_id);
    let initiator = Address::generate(&s.e);

    // Unrepaid flash_loan cannot drain vault or corrupt fee accounting.
    assert_eq!(
        s.vault_client
            .try_flash_loan(&initiator, &bad_receiver, &10_000),
        Err(Ok(Error::LoanNotRepaid))
    );
    assert_eq!(s.vault_client.get_available(), 15_000);
    assert_eq!(s.vault_client.get_total_deposited(), 15_000);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    assert_eq!(s.token_client.balance(&bad_receiver), 0);

    // Partial repayment (principal without fee) also fails and preserves state.
    assert_eq!(
        s.vault_client
            .try_flash_loan(&initiator, &partial_receiver, &10_000),
        Err(Ok(Error::LoanNotRepaid))
    );
    assert_eq!(s.vault_client.get_available(), 15_000);
    assert_eq!(s.vault_client.get_total_deposited(), 15_000);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
}

#[test]
fn test_vault_balance_and_fee_accounting_invariants_across_operations() {
    let s = setup();
    fund_vault(&s, 40_000);
    s.vault_client.set_flash_fee_bps(&25); // 0.25%

    let good_receiver = s.e.register(good::GoodReceiver, ());
    good::GoodReceiverClient::new(&s.e, &good_receiver).set_vault(&s.vault_id);
    let bad_receiver = s.e.register(BadReceiver, ());
    let initiator = Address::generate(&s.e);

    let assert_invariants = |s: &TestSetup| {
        let balance = s.token_client.balance(&s.vault_id);
        let deposited = s.vault_client.get_total_deposited();
        let fees = s.vault_client.get_accumulated_fees();
        assert_eq!(s.vault_client.get_available(), balance);
        assert!(balance >= deposited + fees);
    };

    assert_invariants(&s);

    // 1. Successful flash loan with fee.
    let fee1 = s.vault_client.flash_fee(&s.token, &12_000);
    s.token_admin.mint(&good_receiver, &fee1);
    assert_eq!(
        s.vault_client.flash_loan(&initiator, &good_receiver, &12_000),
        fee1
    );
    assert_invariants(&s);

    // 2. Failed loan attempt must leave invariants intact.
    assert_eq!(
        s.vault_client
            .try_flash_loan(&initiator, &bad_receiver, &20_000),
        Err(Ok(Error::LoanNotRepaid))
    );
    assert_invariants(&s);

    // 3. Successful borrow() with fee.
    let fee2 = s.vault_client.flash_fee(&s.token, &8_000);
    s.token_admin.mint(&good_receiver, &fee2);
    assert_eq!(s.vault_client.borrow(&good_receiver, &8_000), fee2);
    assert_eq!(s.vault_client.get_accumulated_fees(), fee1 + fee2);
    assert_invariants(&s);

    // 4. Admin withdraws part of deposited principal; fees remain untouched.
    s.vault_client.withdraw(&s.admin, &10_000);
    assert_eq!(s.vault_client.get_total_deposited(), 30_000);
    assert_eq!(s.vault_client.get_accumulated_fees(), fee1 + fee2);
    assert_invariants(&s);

    // 5. Admin collects fees; vault balance matches remaining principal.
    let collected = s.vault_client.collect_fees();
    assert_eq!(collected, fee1 + fee2);
    assert_eq!(s.vault_client.get_accumulated_fees(), 0);
    assert_eq!(s.vault_client.get_available(), 30_000);
    assert_invariants(&s);
}

