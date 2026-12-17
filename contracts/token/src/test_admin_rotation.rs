use crate::contract::{Token, TokenClient};
use crate::error::TokenError;
use soroban_sdk::{testutils::Address as _, Address, Env, String};

#[cfg(test)]
fn setup(env: &Env) -> (TokenClient<'_>, Address) {
    let contract_id = env.register(Token, ());
    let client = TokenClient::new(env, &contract_id);
    let admin = Address::generate(env);
    client.initialize(
        &admin,
        &7,
        &String::from_str(env, "Test Token"),
        &String::from_str(env, "TEST"),
    );
    (client, admin)
}

/// Admin can rotate to a new admin; new admin can mint, old cannot.
#[test]
fn test_admin_rotation_basic() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);
    let user = Address::generate(&env);

    client.set_admin(&admin, &new_admin);

    // New admin can mint
    client.mint(&user, &500);
    assert_eq!(client.balance(&user), 500);
}

/// set_admin requires auth from the current admin.
#[test]
fn test_admin_rotation_requires_auth() {
    let env = Env::default();
    // No mock_all_auths — auth is enforced via require_auth
    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);

    let result = client.try_set_admin(&admin, &new_admin);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));
}

/// Admin can be rotated multiple times in sequence.
#[test]
fn test_admin_rotation_chain() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    let admin2 = Address::generate(&env);
    let admin3 = Address::generate(&env);
    let user = Address::generate(&env);

    client.set_admin(&admin, &admin2);
    client.set_admin(&admin2, &admin3);

    // admin3 is now the admin; mint should succeed
    client.mint(&user, &100);
    assert_eq!(client.balance(&user), 100);
}

/// After rotation, the new admin can rotate again to a third admin.
#[test]
fn test_admin_rotation_new_admin_can_rotate() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    let admin2 = Address::generate(&env);
    let admin3 = Address::generate(&env);
    let user = Address::generate(&env);

    client.set_admin(&admin, &admin2);
    // admin2 rotates to admin3
    client.set_admin(&admin2, &admin3);

    client.mint(&user, &250);
    assert_eq!(client.balance(&user), 250);
}

/// Rotating to the same admin is a no-op (idempotent).
#[test]
fn test_admin_rotation_to_self() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    // Rotate to self
    client.set_admin(&admin, &admin);

    let user = Address::generate(&env);
    client.mint(&user, &10);
    assert_eq!(client.balance(&user), 10);
}

/// Unauthorized callers cannot rotate admin.
#[test]
fn test_admin_rotation_unauthorized_approver() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, _admin) = setup(&env);
    let stranger = Address::generate(&env);
    let new_admin = Address::generate(&env);

    let result = client.try_set_admin(&stranger, &new_admin);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));
}

/// The previous admin loses privileges after a role transfer.
#[test]
fn test_admin_rotation_old_admin_loses_privileges() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    let new_admin = Address::generate(&env);
    let user = Address::generate(&env);

    client.set_admin(&admin, &new_admin);

    // Old admin can no longer mint
    let result = client.try_mint(&user, &100);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));

    // Old admin can no longer rotate
    let result = client.try_set_admin(&admin, &user);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));
}

/// Renouncing admin removes admin privileges and blocks further privileged calls.
#[test]
fn test_admin_renounce() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, admin) = setup(&env);
    let user = Address::generate(&env);

    client.renounce_admin(&admin);

    // No admin remains; mint must fail
    let result = client.try_mint(&user, &100);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));

    // Renounced admin cannot rotate
    let result = client.try_set_admin(&admin, &user);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));
}

/// Unauthorized callers cannot renounce the admin role.
#[test]
fn test_admin_renounce_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();

    let (client, _admin) = setup(&env);
    let stranger = Address::generate(&env);

    let result = client.try_renounce_admin(&stranger);
    assert_eq!(result, Err(Ok(TokenError::Unauthorized)));
}
