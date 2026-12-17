use crate::{
    MultiYieldVault, MultiYieldVaultClient, VIRTUAL_ASSETS, VIRTUAL_SHARES,
};
use soroban_sdk::testutils::{Address as _, Events as _};
use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, IntoVal, Symbol, Val, Vec};

// ── Mock AMM pool ─────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
enum MockKey {
    ReserveA,
    ReserveB,
    Fee,
    TotalLp,
    LpBalance(Address),
}

#[contract]
struct MockPool;

#[contractimpl]
impl MockPool {
    pub fn init(e: Env, reserve_a: i128, reserve_b: i128, fee_bps: i128) {
        e.storage().instance().set(&MockKey::ReserveA, &reserve_a);
        e.storage().instance().set(&MockKey::ReserveB, &reserve_b);
        e.storage().instance().set(&MockKey::Fee, &fee_bps);
        e.storage().instance().set(&MockKey::TotalLp, &0i128);
    }

    pub fn deposit(e: Env, to: Address, amount_a: i128, amount_b: i128) -> i128 {
        let ra: i128 = e.storage().instance().get(&MockKey::ReserveA).unwrap_or(0);
        let rb: i128 = e.storage().instance().get(&MockKey::ReserveB).unwrap_or(0);
        let total_lp: i128 = e.storage().instance().get(&MockKey::TotalLp).unwrap_or(0);

        let deposit_amount = amount_a.max(amount_b);
        let lp = deposit_amount;

        e.storage()
            .instance()
            .set(&MockKey::ReserveA, &(ra + amount_a));
        e.storage()
            .instance()
            .set(&MockKey::ReserveB, &(rb + amount_b));
        e.storage()
            .instance()
            .set(&MockKey::TotalLp, &(total_lp + lp));

        let key = MockKey::LpBalance(to.clone());
        let cur: i128 = e.storage().persistent().get(&key).unwrap_or(0);
        e.storage().persistent().set(&key, &(cur + lp));
        lp
    }

    pub fn withdraw(e: Env, to: Address, share_amount: i128) -> (i128, i128) {
        let ra: i128 = e.storage().instance().get(&MockKey::ReserveA).unwrap_or(0);
        let rb: i128 = e.storage().instance().get(&MockKey::ReserveB).unwrap_or(0);
        let total_lp: i128 = e.storage().instance().get(&MockKey::TotalLp).unwrap_or(1);

        let out_a = share_amount * ra / total_lp;
        let out_b = share_amount * rb / total_lp;

        e.storage()
            .instance()
            .set(&MockKey::ReserveA, &(ra - out_a));
        e.storage()
            .instance()
            .set(&MockKey::ReserveB, &(rb - out_b));
        e.storage()
            .instance()
            .set(&MockKey::TotalLp, &(total_lp - share_amount));

        let key = MockKey::LpBalance(to.clone());
        let cur: i128 = e.storage().persistent().get(&key).unwrap_or(0);
        e.storage().persistent().set(&key, &(cur - share_amount));
        (out_a, out_b)
    }

    pub fn get_reserve_a(e: Env) -> i128 {
        e.storage().instance().get(&MockKey::ReserveA).unwrap_or(0)
    }

    pub fn get_reserve_b(e: Env) -> i128 {
        e.storage().instance().get(&MockKey::ReserveB).unwrap_or(0)
    }

    pub fn get_fee(e: Env) -> i128 {
        e.storage().instance().get(&MockKey::Fee).unwrap_or(30)
    }

    pub fn token_a(e: Env) -> Address {
        Address::generate(&e) // unused in vault logic
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn setup(e: &Env) -> (MultiYieldVaultClient<'_>, Address, Address, Address) {
    let admin = Address::generate(e);
    let deposit_token = e
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let vault_id = e.register(MultiYieldVault, ());
    let client = MultiYieldVaultClient::new(e, &vault_id);
    client.initialize(&admin, &deposit_token, &100, &10_000);
    (client, admin, deposit_token, vault_id)
}

fn register_mock_pool(e: &Env, _admin: &Address, reserve: i128, fee_bps: i128) -> Address {
    let pool_id = e.register(MockPool, ());
    let pool_client = MockPoolClient::new(e, &pool_id);
    pool_client.init(&reserve, &reserve, &fee_bps);
    pool_id
}

fn mint(e: &Env, _admin: &Address, token: &Address, to: &Address, amount: i128) {
    soroban_sdk::token::StellarAssetClient::new(e, token).mint(to, &amount);
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[test]
fn test_initialize() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, _, _, _) = setup(&e);
    let vault = client.get_vault();
    assert_eq!(vault.total_shares, 0);
    assert_eq!(vault.total_assets, 0);
    assert_eq!(vault.slippage_bps, 100);
}

#[test]
fn test_double_initialize() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);
    let res = client.try_initialize(&admin, &deposit_token, &100, &10_000);
    assert_eq!(res, Err(Ok(crate::Error::AlreadyInitialized)));
}

#[test]
fn test_register_pool() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);
    let pool = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool, &true);
    assert_eq!(client.get_pools().len(), 1);
}

#[test]
fn test_register_duplicate_pool() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);
    let pool = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool, &true);
    let res = client.try_register_pool(&pool, &true); // duplicate
    assert_eq!(res, Err(Ok(crate::Error::PoolAlreadyRegistered)));
}

#[test]
fn test_apr_estimation() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);

    let pool_low = register_mock_pool(&e, &admin, 10_000, 10); // 10 bps fee
    let pool_high = register_mock_pool(&e, &admin, 10_000, 50); // 50 bps fee

    client.register_pool(&pool_low, &true);
    client.register_pool(&pool_high, &true);

    let aprs = client.get_aprs();
    assert_eq!(aprs.len(), 2);
    // Higher fee → higher APR estimate.
    assert!(aprs.get(1).unwrap() > aprs.get(0).unwrap());
}

#[test]
fn test_deposit_routes_by_weights() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool_low = register_mock_pool(&e, &admin, 10_000, 10);
    let pool_high = register_mock_pool(&e, &admin, 10_000, 50);
    client.register_pool(&pool_low, &true);
    client.register_pool(&pool_high, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1_000);

    let shares = client.deposit(&user, &1_000);
    // First deposit into an empty vault: 1_000 * VIRTUAL_SHARES / VIRTUAL_ASSETS.
    assert_eq!(shares, 1_000 * VIRTUAL_SHARES / VIRTUAL_ASSETS);
    assert_eq!(client.vault_balance(&user), shares);
    assert_eq!(client.get_vault().total_assets, 1_000);

    // LP shares should be distributed to both pools.
    let pools = client.get_pools();
    assert!(pools.get(0).unwrap().lp_shares > 0);
    assert!(pools.get(1).unwrap().lp_shares > 0);
}

#[test]
fn test_withdraw_returns_tokens() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool3 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.register_pool(&pool3, &true);
    client.set_weights(&soroban_sdk::vec![&e, 4_000, 3_000, 3_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1_000);
    let deposited_shares = client.deposit(&user, &1_000);

    // Redeem half of the user's shares; with the virtual offset the payout is
    // just under half of the 1_000 deposited assets (rounding favours the vault).
    let half = deposited_shares / 2;
    let received = client.withdraw(&user, &half);
    assert!(received > 0);
    assert!(received <= 500);
    assert_eq!(client.vault_balance(&user), deposited_shares - half);
}

#[test]
fn test_withdraw_too_many_shares() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1_000);
    client.deposit(&user, &1_000);
    let res = client.try_withdraw(&user, &(2 * 1_000 * VIRTUAL_SHARES)); // more than owned
    assert_eq!(res, Err(Ok(crate::Error::InsufficientShares)));
}

#[test]
fn test_rebalance_redistributes_by_weights() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1_000);
    client.deposit(&user, &1_000);

    client.rebalance();

    let pools_after = client.get_pools();
    let lp1 = pools_after.get(0).unwrap().lp_shares;
    let lp2 = pools_after.get(1).unwrap().lp_shares;
    assert!(lp1 > 0);
    assert!(lp2 > 0);
}

#[test]
fn test_rebalance_noop_with_aligned_weights() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 500);
    client.deposit(&user, &500);

    client.rebalance(); // should be a no-op since weights are aligned
    let pools_after = client.get_pools();
    assert!(pools_after.get(0).unwrap().lp_shares > 0);
    assert!(pools_after.get(1).unwrap().lp_shares > 0);
}

#[test]
fn test_set_weights_invalid_sum() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);
    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    let res = client.try_set_weights(&soroban_sdk::vec![&e, 6_000, 5_000]);
    assert_eq!(res, Err(Ok(crate::Error::InvalidWeights)));
}

#[test]
fn test_set_weights_invalid_sum_below_target() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);
    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    let res = client.try_set_weights(&soroban_sdk::vec![&e, 4_000, 5_000]);
    assert_eq!(res, Err(Ok(crate::Error::InvalidWeights)));
}

#[test]
fn test_set_weights_exceeds_cap() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);
    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    let res = client.try_set_weights(&soroban_sdk::vec![&e, 6_000, 4_000]);
    assert_eq!(res, Err(Ok(crate::Error::InvalidWeights)));
}

#[test]
fn test_set_weights_rejects_zero_fee_pool() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, _) = setup(&e);

    let zero_fee_pool = register_mock_pool(&e, &admin, 10_000, 0);
    let active_pool = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&zero_fee_pool, &true);
    client.register_pool(&active_pool, &true);

    let res = client.try_set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);
    assert_eq!(res, Err(Ok(crate::Error::InvalidWeights)));
}

#[test]
fn test_set_slippage() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, _, _, _) = setup(&e);
    client.set_slippage(&200);
    assert_eq!(client.get_vault().slippage_bps, 200);
}

// ── Virtual-offset / inflation-attack regression tests ───────────────────────

#[test]
fn test_conversion_never_divides_by_zero_and_rounds_down() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, vault_id) = setup(&e);

    // Empty vault: virtual offsets keep both denominators >= 1.
    assert_eq!(client.convert_to_shares(&1), VIRTUAL_SHARES);
    assert_eq!(client.convert_to_assets(&VIRTUAL_SHARES), VIRTUAL_ASSETS);
    assert_eq!(client.convert_to_shares(&0), 0);
    assert_eq!(client.convert_to_assets(&0), 0);

    // A large direct donation raises NAV; a 1-stroop deposit now rounds to 0
    // shares and is rejected rather than becoming a free gift to holders.
    mint(&e, &admin, &deposit_token, &vault_id, 1_000_000);
    assert_eq!(client.total_assets(), 1_000_000);
    assert_eq!(client.convert_to_shares(&1), 0);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1);
    let result = client.try_deposit(&user, &1);
    assert!(
        result.is_err(),
        "dust deposit minting zero shares must revert"
    );
}

#[test]
fn test_share_inflation_attack_is_resisted() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, vault_id) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let attacker = Address::generate(&e);
    let victim = Address::generate(&e);

    // 1. Attacker seeds an empty vault with a single stroop.
    mint(&e, &admin, &deposit_token, &attacker, 1);
    let attacker_shares = client.deposit(&attacker, &1);
    assert_eq!(attacker_shares, VIRTUAL_SHARES);

    // 2. Attacker donates tokens directly to the vault (no deposit call).
    let donation = 100_000_000i128;
    mint(&e, &admin, &deposit_token, &vault_id, donation);
    assert_eq!(client.total_assets(), donation + 1);

    // 3. Victim deposits; without virtual shares this would round to zero.
    let victim_deposit = 1_000_000i128;
    mint(&e, &admin, &deposit_token, &victim, victim_deposit);
    let victim_shares = client.deposit(&victim, &victim_deposit);

    let expected_victim_shares = victim_deposit
        .saturating_mul(attacker_shares.saturating_add(VIRTUAL_SHARES))
        / (donation + 1 + VIRTUAL_ASSETS);
    assert_eq!(victim_shares, expected_victim_shares);
    assert!(victim_shares > 0, "victim must receive non-zero shares");

    // 4. The attacker's shares cannot claim the donated assets — the virtual
    //    offset dilutes the donation so the attacker ends up at a loss.
    let attacker_assets = client.convert_to_assets(&attacker_shares);
    assert!(
        attacker_assets < donation,
        "attacker must not capture the direct donation"
    );
    assert!(
        attacker_assets < donation + 1,
        "attacker must not profit from the attack"
    );
}

// ── Event publication tests (#1609) ──────────────────────────────────────────

fn has_event(e: &Env, contract: &Address, name: &str) -> bool {
    let expected: Symbol = Symbol::new(e, name);
    e.events().all().iter().any(|(addr, topics, _)| {
        if &addr != contract {
            return false;
        }
        if topics.is_empty() {
            return false;
        }
        let first: Val = topics.get(0).unwrap();
        let sym: Result<Symbol, _> = first.try_into_val(e);
        matches!(sym, Ok(s) if s == expected)
    })
}

#[test]
fn test_initialize_emits_event() {
    let e = Env::default();
    e.mock_all_auths();
    let (_, _, _, vault_id) = setup(&e);
    assert!(
        has_event(&e, &vault_id, "init"),
        "initialize must emit an init event"
    );
}

#[test]
fn test_register_pool_emits_event() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, vault_id) = setup(&e);
    let pool = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool, &true);
    assert!(
        has_event(&e, &vault_id, "pool_reg"),
        "register_pool must emit a pool_reg event"
    );
}

#[test]
fn test_deposit_and_withdraw_emit_events() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, vault_id) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);
    mint(&e, &admin, &deposit_token, &user, 1_000);
    let shares = client.deposit(&user, &1_000);
    assert!(
        has_event(&e, &vault_id, "deposit"),
        "deposit must emit a deposit event"
    );

    client.withdraw(&user, &(shares / 2));
    assert!(
        has_event(&e, &vault_id, "withdraw"),
        "withdraw must emit a withdraw event"
    );
}

#[test]
fn test_set_weights_and_slippage_emit_events() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, _, vault_id) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);
    assert!(
        has_event(&e, &vault_id, "weights"),
        "set_weights must emit a weights event"
    );

    client.set_slippage(&200);
    assert!(
        has_event(&e, &vault_id, "slippage"),
        "set_slippage must emit a slippage event"
    );
}

// ── Access-control negative tests (#1610) ────────────────────────────────────

#[test]
fn test_unauthorized_register_pool_fails() {
    let e = Env::default();
    let (client, admin, _, _) = setup(&e);
    let pool = register_mock_pool(&e, &admin, 10_000, 30);
    // No auth mocked for the admin: the call must be rejected.
    let res = client.try_register_pool(&pool, &true);
    assert!(res.is_err(), "unauthorized register_pool must fail");
}

#[test]
fn test_unauthorized_set_weights_fails() {
    let e = Env::default();
    let (client, admin, _, _) = setup(&e);
    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    e.mock_all_auths();
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    e.set_auths(&[]);
    let res = client.try_set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);
    assert!(res.is_err(), "unauthorized set_weights must fail");
}

#[test]
fn test_unauthorized_set_slippage_fails() {
    let e = Env::default();
    let (client, _, _, _) = setup(&e);
    let res = client.try_set_slippage(&200);
    assert!(res.is_err(), "unauthorized set_slippage must fail");
}

#[test]
fn test_unauthorized_rebalance_fails() {
    let e = Env::default();
    let (client, admin, _, _) = setup(&e);
    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    e.mock_all_auths();
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    e.set_auths(&[]);
    let res = client.try_rebalance();
    assert!(res.is_err(), "unauthorized rebalance must fail");
}

// ── Property-style invariant tests (#1611) ───────────────────────────────────

/// Deterministic pseudo-random generator so the property tests are reproducible.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }

    fn range(&mut self, lo: i128, hi: i128) -> i128 {
        let span = (hi - lo + 1) as u64;
        lo + (self.next() % span) as i128
    }
}

#[test]
fn test_property_share_asset_conservation_and_no_negative_balances() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let mut rng = Lcg(0xDEAD_BEEF_CAFE_BABE);
    let mut total_deposited: i128 = 0;
    let mut total_withdrawn: i128 = 0;

    for _ in 0..25 {
        let user = Address::generate(&e);
        let amount = rng.range(1_000, 100_000);
        mint(&e, &admin, &deposit_token, &user, amount);

        let shares = client.deposit(&user, &amount);
        total_deposited += amount;

        // Invariant: shares minted are strictly positive for non-dust deposits.
        assert!(shares > 0, "deposit must mint positive shares");
        // Invariant: no negative balances.
        assert!(client.vault_balance(&user) >= 0);
        assert!(client.get_vault().total_assets >= 0);
        assert!(client.get_vault().total_shares >= 0);

        // Invariant: total assets equal tokens actually held by the vault.
        let held = soroban_sdk::token::Client::new(&e, &deposit_token).balance(&client.address);
        assert_eq!(client.total_assets(), held);

        // Invariant: withdrawing all shares never returns more than deposited.
        let received = client.withdraw(&user, &shares);
        total_withdrawn += received;
        assert!(received >= 0);
        assert_eq!(client.vault_balance(&user), 0);
    }

    // Conservation: the vault can never pay out more than was put in.
    assert!(
        total_withdrawn <= total_deposited,
        "vault paid out more than it received"
    );
    assert!(client.get_vault().total_assets >= 0);
    assert!(client.get_vault().total_shares >= 0);
}

#[test]
fn test_property_slippage_bounds() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let mut rng = Lcg(0x1234_5678_9ABC_DEF0);
    for _ in 0..10 {
        let amount = rng.range(1_000, 50_000);
        let user = Address::generate(&e);
        mint(&e, &admin, &deposit_token, &user, amount);
        let shares = client.deposit(&user, &amount);
        let received = client.withdraw(&user, &shares);
        // Slippage bound: a round-trip never returns more than deposited.
        assert!(
            received <= amount,
            "round-trip returned more than deposited: {} > {}",
            received,
            amount
        );
    }
}

#[test]
fn test_property_overflow_edge_amounts() {
    let e = Env::default();
    e.mock_all_auths();
    let (client, admin, deposit_token, _) = setup(&e);

    let pool1 = register_mock_pool(&e, &admin, 10_000, 30);
    let pool2 = register_mock_pool(&e, &admin, 10_000, 30);
    client.register_pool(&pool1, &true);
    client.register_pool(&pool2, &true);
    client.set_weights(&soroban_sdk::vec![&e, 5_000, 5_000]);

    let user = Address::generate(&e);

    // Zero and negative amounts must be rejected with typed errors.
    let zero_res = client.try_deposit(&user, &0);
    assert!(zero_res.is_err(), "zero deposit must fail");
    let neg_res = client.try_deposit(&user, &-1);
    assert!(neg_res.is_err(), "negative deposit must fail");

    // Extremely large amounts must not panic with overflow.
    let huge = i128::MAX / 2;
    mint(&e, &admin, &deposit_token, &user, huge);
    let res = client.try_deposit(&user, &huge);
    // Either succeeds with sane state or fails with a typed error — never panics.
    if res.is_ok() {
        assert!(client.get_vault().total_assets >= 0);
        assert!(client.get_vault().total_shares >= 0);
        let shares = client.vault_balance(&user);
        assert!(shares >= 0);
    }
}
