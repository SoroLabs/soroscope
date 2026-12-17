extern crate std;

use super::*;
use soroban_sdk::{
    testutils::Address as _, testutils::Events as _, testutils::Ledger as _, Address, BytesN, Env,
    IntoVal, Symbol, TryFromVal, Val, Vec,
};

#[test]
fn test_propose_upgrade_rejects_non_contract_addresses() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_v1_id);

    let eoa = Address::generate(&env);
    let undeployed_contract = env
        .deployer()
        .with_address(admin, BytesN::from_array(&env, &[7; 32]))
        .deployed_address();

    assert!(proxy.try_propose_upgrade(&eoa).is_err());
    assert!(proxy.try_propose_upgrade(&undeployed_contract).is_err());
    assert_eq!(proxy.get_pending_upgrade(), None);
}

#[test]
fn test_proxy_upgrade_with_timelock() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let impl_v2_id = env.register(ProxyLogicV2, ());

    let proxy = ProxyClient::new(&env, &proxy_id);

    proxy.initialize(&admin, &impl_v1_id);
    assert_eq!(proxy.get_admin(), admin);
    assert_eq!(proxy.get_implementation(), impl_v1_id);

    // 1. Propose upgrade
    proxy.propose_upgrade(&impl_v2_id);

    let pending = proxy.get_pending_upgrade().unwrap();
    assert_eq!(pending.new_implementation, impl_v2_id);
    assert_eq!(pending.eta, env.ledger().timestamp() + 172_800);

    // 2. Fast-forward time by 48 hours (172,800 seconds)
    env.ledger()
        .set_timestamp(env.ledger().timestamp() + 172_800);

    // 3. Execute upgrade
    proxy.execute_upgrade();
    assert_eq!(proxy.get_implementation(), impl_v2_id);
    assert_eq!(proxy.get_pending_upgrade(), None);
}

#[test]
fn test_execute_upgrade_before_timelock_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let impl_v2_id = env.register(ProxyLogicV2, ());

    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_v1_id);

    proxy.propose_upgrade(&impl_v2_id);

    // Try executing immediately without advancing time -> should return typed error
    assert_eq!(
        proxy.try_execute_upgrade(),
        Err(Ok(ProxyError::TimelockNotElapsed))
    );
}

#[test]
fn test_cancel_upgrade() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let impl_v2_id = env.register(ProxyLogicV2, ());

    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_v1_id);

    proxy.propose_upgrade(&impl_v2_id);
    assert!(proxy.get_pending_upgrade().is_some());

    proxy.cancel_upgrade();
    assert_eq!(proxy.get_pending_upgrade(), None);
}

#[test]
fn test_delegate_call_forwards_original_caller() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_id = env.register(ProxyLogicV1, ());

    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_id);

    // `whoami` authenticates and returns the caller forwarded by the proxy.
    // Passing `user` as the caller must make the implementation observe `user`,
    // not the proxy's address. The proxy prepends the caller, so `args` is empty.
    let args: Vec<Val> = Vec::new(&env);
    let result = proxy.delegate_call(&user, &Symbol::new(&env, "whoami"), &args);
    let observed = Address::try_from_val(&env, &result).unwrap();

    assert_eq!(observed, user);
    assert_ne!(observed, proxy_id);
}

#[test]
fn test_delegate_call_requires_original_caller_auth() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_id = env.register(ProxyLogicV1, ());

    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_id);

    // The implementation requires authorization from the forwarded caller, so
    // an unauthenticated delegation must be rejected.
    env.mock_auths(&[]);

    let args: Vec<Val> = Vec::new(&env);
    assert!(proxy
        .try_delegate_call(&user, &Symbol::new(&env, "whoami"), &args)
        .is_err());
}

#[test]
fn test_initialize_emits_event() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_id = env.register(ProxyLogicV1, ());
    let proxy = ProxyClient::new(&env, &proxy_id);

    proxy.initialize(&admin, &impl_id);

    let events = env.events().all();
    let expected = (Symbol::new(&env, "initialized"), admin.clone(), impl_id.clone()).into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == expected));
}

#[test]
fn test_upgrade_lifecycle_emits_events() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let impl_v2_id = env.register(ProxyLogicV2, ());
    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_v1_id);

    proxy.propose_upgrade(&impl_v2_id);
    let events = env.events().all();
    let proposed = (
        Symbol::new(&env, "upgrade_proposed"),
        impl_v2_id.clone(),
        env.ledger().timestamp() + 172_800,
    )
        .into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == proposed));

    proxy.cancel_upgrade();
    let events = env.events().all();
    let cancelled = (Symbol::new(&env, "upgrade_cancelled"), impl_v2_id.clone()).into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == cancelled));

    proxy.propose_upgrade(&impl_v2_id);
    env.ledger()
        .set_timestamp(env.ledger().timestamp() + 172_800);
    proxy.execute_upgrade();
    let events = env.events().all();
    let executed = (Symbol::new(&env, "upgrade_executed"), impl_v2_id.clone()).into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == executed));
}

#[test]
fn test_unauthorized_admin_functions_fail() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let attacker = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_v1_id = env.register(ProxyLogicV1, ());
    let impl_v2_id = env.register(ProxyLogicV2, ());
    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_v1_id);

    env.mock_auths(&[]);

    assert!(proxy.try_propose_upgrade(&impl_v2_id).is_err());
    assert!(proxy.try_cancel_upgrade().is_err());
    assert!(proxy.try_execute_upgrade().is_err());
    assert!(proxy.try_set_admin(&attacker).is_err());
    assert!(proxy.try_renounce_admin().is_err());
}

#[test]
fn test_admin_transfer_and_renounce_flows() {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let new_admin = Address::generate(&env);
    let proxy_id = env.register(Proxy, ());
    let impl_id = env.register(ProxyLogicV1, ());
    let proxy = ProxyClient::new(&env, &proxy_id);
    proxy.initialize(&admin, &impl_id);

    proxy.set_admin(&new_admin);
    assert_eq!(proxy.get_admin(), new_admin);

    let events = env.events().all();
    let transferred = (
        Symbol::new(&env, "admin_transferred"),
        admin.clone(),
        new_admin.clone(),
    )
        .into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == transferred));

    proxy.renounce_admin();
    assert_eq!(proxy.get_admin(), None);

    let events = env.events().all();
    let renounced = (Symbol::new(&env, "admin_renounced"), new_admin.clone()).into_val(&env);
    assert!(events.iter().any(|(_, _, data)| data == renounced));
}
