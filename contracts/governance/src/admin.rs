use crate::storage_types::{DataKey, GovernanceConfig};
use soroban_sdk::{Address, Env};

/// Error codes for the governance admin module.
///
/// Range allocation (see contracts/ERROR_CODES.md):
/// - 1000-1099: governance admin / configuration errors
pub mod AdminError {
    /// No administrator has been configured (contract not initialized).
    pub const NOT_INITIALIZED: u32 = 1001;
    /// Caller is not authorized to perform the privileged action.
    pub const UNAUTHORIZED: u32 = 1002;
    /// The provided address is not a valid administrator (e.g. renounce by non-admin).
    pub const INVALID_ADMIN: u32 = 1003;
    /// Configuration is missing or corrupted.
    pub const CONFIG_MISSING: u32 = 1004;
}

pub fn has_administrator(e: &Env) -> bool {
    let key = DataKey::Config;
    e.storage().instance().has(&key)
}

/// Returns the configured administrator, or a typed error if the contract
/// has not been initialized. Never panics on missing configuration.
pub fn try_read_administrator(e: &Env) -> Result<Address, u32> {
    let key = DataKey::Config;
    match e.storage().instance().get::<_, GovernanceConfig>(&key) {
        Some(config) => Ok(config.admin),
        None => Err(AdminError::NOT_INITIALIZED),
    }
}

/// Panic-free wrapper retained for backwards compatibility with existing
/// callers. Panics with a documented error code only when the contract is
/// uninitialized; prefer `try_read_administrator` in new code.
pub fn read_administrator(e: &Env) -> Address {
    match try_read_administrator(e) {
        Ok(admin) => admin,
        Err(code) => panic!("{}", code),
    }
}

/// Writes the administrator without any auth check. Internal use only;
/// privileged callers must go through `transfer_administrator` or
/// `renounce_administrator`.
pub fn write_administrator(e: &Env, id: &Address) {
    let mut config = read_config(e);
    config.admin = id.clone();
    write_config(e, &config);
}

/// Returns the stored configuration, or a typed error if missing.
/// Does not fabricate a random administrator.
pub fn try_read_config(e: &Env) -> Result<GovernanceConfig, u32> {
    let key = DataKey::Config;
    e.storage()
        .instance()
        .get::<_, GovernanceConfig>(&key)
        .ok_or(AdminError::CONFIG_MISSING)
}

/// Panic-free wrapper retained for backwards compatibility. Panics with a
/// documented error code only when configuration is missing.
pub fn read_config(e: &Env) -> GovernanceConfig {
    match try_read_config(e) {
        Ok(config) => config,
        Err(code) => panic!("{}", code),
    }
}

pub fn write_config(e: &Env, config: &GovernanceConfig) {
    let key = DataKey::Config;
    e.storage().instance().set(&key, config);
}

/// Initializes the contract configuration with the given administrator.
/// Fails with `UNAUTHORIZED` if already initialized.
pub fn initialize_admin(e: &Env, admin: &Address, config: &GovernanceConfig) -> Result<(), u32> {
    if has_administrator(e) {
        return Err(AdminError::UNAUTHORIZED);
    }
    let mut cfg = config.clone();
    cfg.admin = admin.clone();
    write_config(e, &cfg);
    Ok(())
}

/// Transfers the administrator role to `new_admin`.
///
/// Requires authorization from the current administrator. Returns
/// `NOT_INITIALIZED` if no admin exists, or `UNAUTHORIZED` if `caller`
/// is not the current administrator.
pub fn transfer_administrator(
    e: &Env,
    caller: &Address,
    new_admin: &Address,
) -> Result<(), u32> {
    caller.require_auth();
    let current = try_read_administrator(e)?;
    if caller != &current {
        return Err(AdminError::UNAUTHORIZED);
    }
    write_administrator(e, new_admin);
    Ok(())
}

/// Renounces the administrator role, clearing the configured admin.
///
/// Requires authorization from the current administrator. Returns
/// `NOT_INITIALIZED` if no admin exists, or `UNAUTHORIZED` if `caller`
/// is not the current administrator.
pub fn renounce_administrator(e: &Env, caller: &Address) -> Result<(), u32> {
    caller.require_auth();
    let current = try_read_administrator(e)?;
    if caller != &current {
        return Err(AdminError::UNAUTHORIZED);
    }
    let key = DataKey::Config;
    e.storage().instance().remove(&key);
    Ok(())
}

/// Sets the security council address. Requires the current administrator's
/// authorization.
pub fn set_security_council(
    e: &Env,
    caller: &Address,
    security_council: &Address,
) -> Result<(), u32> {
    caller.require_auth();
    let current = try_read_administrator(e)?;
    if caller != &current {
        return Err(AdminError::UNAUTHORIZED);
    }
    let key = DataKey::SecurityCouncil;
    e.storage().instance().set(&key, security_council);
    Ok(())
}

pub fn get_security_council(e: &Env) -> Option<Address> {
    let key = DataKey::SecurityCouncil;
    e.storage().instance().get(&key)
}