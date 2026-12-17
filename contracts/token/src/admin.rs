use crate::storage_types::DataKey;
use soroban_sdk::{Address, Env};

/// Error codes for the token contract's privileged/admin flows.
///
/// Error code ranges (see contract-level documentation):
/// - 1xx: authorization / access-control errors
/// - 2xx: state / storage errors
/// - 3xx: validation errors
pub const ERR_NOT_AUTHORIZED: u32 = 100;
pub const ERR_ADMIN_NOT_SET: u32 = 200;
pub const ERR_ADMIN_ALREADY_SET: u32 = 201;

pub fn has_administrator(e: &Env) -> bool {
    let key = DataKey::Admin;
    e.storage().instance().has(&key)
}

/// Returns the current administrator, or `None` if none has been set.
///
/// This is the panic-safe alternative to [`read_administrator`].
pub fn try_read_administrator(e: &Env) -> Option<Address> {
    let key = DataKey::Admin;
    e.storage().instance().get(&key)
}

/// Returns the current administrator.
///
/// Panics with a typed error code (`ERR_ADMIN_NOT_SET`) if no administrator
/// has been configured, rather than failing with an ambiguous `unwrap` panic.
pub fn read_administrator(e: &Env) -> Address {
    try_read_administrator(e).unwrap_or_else(|| panic!("{}", ERR_ADMIN_NOT_SET))
}

pub fn write_administrator(e: &Env, id: &Address) {
    let key = DataKey::Admin;
    e.storage().instance().set(&key, id);
}

/// Requires that `caller` is the current administrator, returning a typed
/// error code on failure instead of panicking ambiguously.
pub fn require_administrator(e: &Env, caller: &Address) -> Result<(), u32> {
    let admin = try_read_administrator(e).ok_or(ERR_ADMIN_NOT_SET)?;
    if &admin != caller {
        return Err(ERR_NOT_AUTHORIZED);
    }
    caller.require_auth();
    Ok(())
}

/// Transfers the administrator role from the current admin to `new_admin`.
///
/// Enforces that `current_admin` is the stored administrator and has
/// authorized the call. Returns a typed error code on failure.
pub fn transfer_administrator(
    e: &Env,
    current_admin: &Address,
    new_admin: &Address,
) -> Result<(), u32> {
    require_administrator(e, current_admin)?;
    write_administrator(e, new_admin);
    Ok(())
}

/// Renounces the administrator role.
///
/// Enforces that `current_admin` is the stored administrator and has
/// authorized the call. After renouncing, no administrator is set and
/// privileged flows will fail with `ERR_ADMIN_NOT_SET`.
pub fn renounce_administrator(e: &Env, current_admin: &Address) -> Result<(), u32> {
    require_administrator(e, current_admin)?;
    let key = DataKey::Admin;
    e.storage().instance().remove(&key);
    Ok(())
}