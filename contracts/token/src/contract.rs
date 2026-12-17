use crate::admin::{has_administrator, read_administrator, write_administrator};
use crate::allowance::{read_allowance, spend_allowance, write_allowance};
use crate::balance::{
    read_balance, read_max_supply, read_total_supply, receive_balance, spend_balance,
    write_max_supply, write_total_supply,
};
use crate::error::Error;
use crate::freeze::{read_authorized, require_authorized, write_authorized};
use crate::metadata::{read_decimal, read_name, read_symbol, write_metadata};
use emergency_guard::{EmergencyGuard, GuardError, PauseType};
use soroban_sdk::{contract, contractimpl, panic_with_error, vec, Address, Env, String, Vec};

fn require_not_paused(e: &Env, operation: u32) -> Result<(), Error> {
    if EmergencyGuard::is_paused(e.clone(), operation) {
        return Err(Error::OperationPaused);
    }
    Ok(())
}

/// Emitted when the admin claws tokens back from an account.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClawbackEvent {
    pub from: Address,
    pub amount: i128,
}

fn emit_clawback(e: &Env, from: &Address, amount: i128) {
    e.events().publish(
        (String::from_str(e, "clawback"), from.clone()),
        ClawbackEvent {
            from: from.clone(),
            amount,
        },
    );
}

/// Emitted when the token is initialized.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitializeEvent {
    pub admin: Address,
    pub decimal: u32,
    pub name: String,
    pub symbol: String,
    pub max_supply: i128,
}

fn emit_initialize(e: &Env, admin: &Address, decimal: u32, name: &String, symbol: &String, max_supply: i128) {
    e.events().publish(
        (String::from_str(e, "initialize"), admin.clone()),
        InitializeEvent {
            admin: admin.clone(),
            decimal,
            name: name.clone(),
            symbol: symbol.clone(),
            max_supply,
        },
    );
}

/// Emitted when tokens are minted.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MintEvent {
    pub to: Address,
    pub amount: i128,
}

fn emit_mint(e: &Env, to: &Address, amount: i128) {
    e.events().publish(
        (String::from_str(e, "mint"), to.clone()),
        MintEvent {
            to: to.clone(),
            amount,
        },
    );
}

/// Emitted when tokens are burned.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BurnEvent {
    pub from: Address,
    pub amount: i128,
}

fn emit_burn(e: &Env, from: &Address, amount: i128) {
    e.events().publish(
        (String::from_str(e, "burn"), from.clone()),
        BurnEvent {
            from: from.clone(),
            amount,
        },
    );
}

/// Emitted when tokens are transferred.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransferEvent {
    pub from: Address,
    pub to: Address,
    pub amount: i128,
}

fn emit_transfer(e: &Env, from: &Address, to: &Address, amount: i128) {
    e.events().publish(
        (String::from_str(e, "transfer"), from.clone()),
        TransferEvent {
            from: from.clone(),
            to: to.clone(),
            amount,
        },
    );
}

/// Emitted when the admin role is transferred.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetAdminEvent {
    pub old_admin: Address,
    pub new_admin: Address,
}

fn emit_set_admin(e: &Env, old_admin: &Address, new_admin: &Address) {
    e.events().publish(
        (String::from_str(e, "set_admin"), old_admin.clone()),
        SetAdminEvent {
            old_admin: old_admin.clone(),
            new_admin: new_admin.clone(),
        },
    );
}

/// Emitted when an operation is paused or unpaused.
#[soroban_sdk::contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PauseEvent {
    pub operation: u32,
    pub paused: bool,
}

fn emit_pause(e: &Env, operation: u32, paused: bool) {
    e.events().publish(
        (String::from_str(e, "pause"), operation),
        PauseEvent { operation, paused },
    );
}

pub trait TokenTrait {
    fn initialize(
        e: Env,
        admin: Address,
        decimal: u32,
        name: String,
        symbol: String,
        max_supply: i128,
    );
    fn mint(e: Env, to: Address, amount: i128);
    fn set_admin(e: Env, new_admin: Address);
    fn guard_pause(e: Env, admin: Address, operation: u32, paused: bool) -> Result<(), GuardError>;
    fn emergency_pause(e: Env, approvers: Vec<Address>) -> Result<(), GuardError>;
    fn guard_resume(e: Env, approvers: Vec<Address>) -> Result<(), GuardError>;
    fn guard_add_admin(
        e: Env,
        approvers: Vec<Address>,
        new_admin: Address,
    ) -> Result<(), GuardError>;
    fn guard_remove_admin(
        e: Env,
        approvers: Vec<Address>,
        admin: Address,
    ) -> Result<(), GuardError>;
    fn guard_admins(e: Env) -> Vec<Address>;
    fn guard_threshold(e: Env) -> u32;
    fn guard_is_paused(e: Env, operation: u32) -> bool;
    fn allowance(e: Env, from: Address, spender: Address) -> i128;
    fn approve(e: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32);
    fn balance(e: Env, id: Address) -> i128;
    fn transfer(e: Env, from: Address, to: Address, amount: i128);
    fn transfer_from(e: Env, spender: Address, from: Address, to: Address, amount: i128);
    fn burn(e: Env, from: Address, amount: i128);
    fn burn_from(e: Env, spender: Address, from: Address, amount: i128);
    fn total_supply(e: Env) -> i128;
    fn max_supply(e: Env) -> i128;
    fn clawback(e: Env, from: Address, amount: i128) -> Result<(), Error>;
    fn set_authorized(e: Env, id: Address, authorize: bool);
    fn authorized(e: Env, id: Address) -> bool;
    fn decimals(e: Env) -> u32;
    fn name(e: Env) -> String;
    fn symbol(e: Env) -> String;
}

#[contract]
pub struct Token;

#[contractimpl]
impl TokenTrait for Token {
    fn initialize(
        e: Env,
        admin: Address,
        decimal: u32,
        name: String,
        symbol: String,
        max_supply: i128,
    ) {
        if has_administrator(&e) {
            panic_with_error!(&e, Error::AlreadyInitialized);
        }
        write_administrator(&e, &admin);
        if EmergencyGuard::initialize(e.clone(), vec![&e, admin.clone()], 1).is_err() {
            panic_with_error!(&e, Error::GuardInitializationFailed);
        }
        // One write instead of three separate writes for name/symbol/decimals.
        write_metadata(&e, &name, &symbol, decimal);
        write_max_supply(&e, max_supply);
        emit_initialize(&e, &admin, decimal, &name, &symbol, max_supply);
    }

    fn mint(e: Env, to: Address, amount: i128) {
        if let Err(err) = require_not_paused(&e, PauseType::MINT) {
            panic_with_error!(&e, err);
        }
        let admin = read_administrator(&e);
        admin.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        let supply = read_total_supply(&e);
        let max_supply = read_max_supply(&e);
        if supply.checked_add(amount).is_none() || supply + amount > max_supply {
            panic_with_error!(&e, Error::SupplyCapExceeded);
        }

        receive_balance(&e, to.clone(), amount);
        write_total_supply(&e, supply + amount);
        emit_mint(&e, &to, amount);
    }

    fn set_admin(e: Env, new_admin: Address) {
        let admin = read_administrator(&e);
        admin.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        if EmergencyGuard::add_admin(e.clone(), vec![&e, admin.clone()], new_admin.clone()).is_err() {
            panic_with_error!(&e, Error::Unauthorized);
        }
        if EmergencyGuard::remove_admin(e.clone(), vec![&e, admin.clone()], admin.clone()).is_err() {
            panic_with_error!(&e, Error::Unauthorized);
        }
        write_administrator(&e, &new_admin);
        emit_set_admin(&e, &admin, &new_admin);
    }

    fn guard_pause(e: Env, admin: Address, operation: u32, paused: bool) -> Result<(), GuardError> {
        admin.require_auth();
        let result = EmergencyGuard::set_pause(e.clone(), admin, operation, paused);
        if result.is_ok() {
            emit_pause(&e, operation, paused);
        }
        result
    }

    fn emergency_pause(e: Env, approvers: Vec<Address>) -> Result<(), GuardError> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        let result = EmergencyGuard::emergency_pause(e.clone(), approvers);
        if result.is_ok() {
            emit_pause(&e, PauseType::ALL, true);
        }
        result
    }

    fn guard_resume(e: Env, approvers: Vec<Address>) -> Result<(), GuardError> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        let result = EmergencyGuard::resume(e.clone(), approvers);
        if result.is_ok() {
            emit_pause(&e, PauseType::ALL, false);
        }
        result
    }

    fn guard_add_admin(
        e: Env,
        approvers: Vec<Address>,
        new_admin: Address,
    ) -> Result<(), GuardError> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        EmergencyGuard::add_admin(e, approvers, new_admin)
    }

    fn guard_remove_admin(
        e: Env,
        approvers: Vec<Address>,
        admin: Address,
    ) -> Result<(), GuardError> {
        for approver in approvers.iter() {
            approver.require_auth();
        }
        EmergencyGuard::remove_admin(e, approvers, admin)
    }

    fn guard_admins(e: Env) -> Vec<Address> {
        EmergencyGuard::get_admins(e)
    }

    fn guard_threshold(e: Env) -> u32 {
        EmergencyGuard::get_threshold(e)
    }

    fn guard_is_paused(e: Env, operation: u32) -> bool {
        EmergencyGuard::is_paused(e, operation)
    }

    fn allowance(e: Env, from: Address, spender: Address) -> i128 {
        e.storage().instance().extend_ttl(100, 100);
        read_allowance(&e, from, spender).amount
    }

    fn approve(e: Env, from: Address, spender: Address, amount: i128, expiration_ledger: u32) {
        from.require_auth();
        e.storage().instance().extend_ttl(100, 100);
        write_allowance(&e, from, spender, amount, expiration_ledger);
    }

    fn balance(e: Env, id: Address) -> i128 {
        e.storage().instance().extend_ttl(100, 100);
        read_balance(&e, id)
    }

    fn transfer(e: Env, from: Address, to: Address, amount: i128) {
        if let Err(err) = require_not_paused(&e, PauseType::TRANSFER) {
            panic_with_error!(&e, err);
        }
        from.require_auth();
        e.storage().instance().extend_ttl(100, 100);
        require_authorized(&e, &from);
        require_authorized(&e, &to);

        spend_balance(&e, from.clone(), amount);
        receive_balance(&e, to.clone(), amount);
        emit_transfer(&e, &from, &to, amount);
    }

    fn transfer_from(e: Env, spender: Address, from: Address, to: Address, amount: i128) {
        if let Err(err) = require_not_paused(&e, PauseType::TRANSFER) {
            panic_with_error!(&e, err);
        }
        spender.require_auth();
        e.storage().instance().extend_ttl(100, 100);
        require_authorized(&e, &from);
        require_authorized(&e, &to);

        spend_allowance(&e, from.clone(), spender, amount);
        spend_balance(&e, from.clone(), amount);
        receive_balance(&e, to.clone(), amount);
        emit_transfer(&e, &from, &to, amount);
    }

    fn burn(e: Env, from: Address, amount: i128) {
        if let Err(err) = require_not_paused(&e, PauseType::BURN) {
            panic_with_error!(&e, err);
        }
        from.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        spend_balance(&e, from.clone(), amount);
        write_total_supply(&e, read_total_supply(&e) - amount);
        emit_burn(&e, &from, amount);
    }

    fn burn_from(e: Env, spender: Address, from: Address, amount: i128) {
        if let Err(err) = require_not_paused(&e, PauseType::BURN) {
            panic_with_error!(&e, err);
        }
        spender.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        spend_allowance(&e, from.clone(), spender, amount);
        spend_balance(&e, from.clone(), amount);
        write_total_supply(&e, read_total_supply(&e) - amount);
        emit_burn(&e, &from, amount);
    }

    fn total_supply(e: Env) -> i128 {
        e.storage().instance().extend_ttl(100, 100);
        read_total_supply(&e)
    }

    fn max_supply(e: Env) -> i128 {
        e.storage().instance().extend_ttl(100, 100);
        read_max_supply(&e)
    }

    fn clawback(e: Env, from: Address, amount: i128) -> Result<(), Error> {
        let admin = read_administrator(&e);
        admin.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        if read_balance(&e, from.clone()) < amount {
            return Err(Error::InsufficientBalance);
        }

        spend_balance(&e, from.clone(), amount);
        write_total_supply(&e, read_total_supply(&e) - amount);
        emit_clawback(&e, &from, amount);
        Ok(())
    }

    fn set_authorized(e: Env, id: Address, authorize: bool) {
        let admin = read_administrator(&e);
        admin.require_auth();
        e.storage().instance().extend_ttl(100, 100);

        write_authorized(&e, &id, authorize);
    }

    fn authorized(e: Env, id: Address) -> bool {
        e.storage().instance().extend_ttl(100, 100);
        read_authorized(&e, &id)
    }

    fn decimals(e: Env) -> u32 {
        read_decimal(&e)
    }

    fn name(e: Env) -> String {
        read_name(&e)
    }

    fn symbol(e: Env) -> String {
        read_symbol(&e)
    }
}
