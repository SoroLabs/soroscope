use soroban_sdk::contracterror;

/// Errors raised by the token contract.
///
/// # Error code ranges
///
/// Token contract error codes are allocated in the `1..=99` range so that
/// they never collide with the shared contract error codes (`100..=199`)
/// or with other contract-specific ranges.
///
/// | Code | Variant              | Meaning                                                        |
/// |------|----------------------|----------------------------------------------------------------|
/// | 1    | `SupplyCapExceeded`  | Minting would push the total supply above `max_supply`.        |
/// | 2    | `AccountFrozen`      | The sender or recipient account has been deauthorized.         |
/// | 3    | `InsufficientBalance`| The account does not hold enough tokens for the operation.     |
/// | 4    | `Unauthorized`       | The caller is not authorized to perform the operation.         |
/// | 5    | `Paused`             | The contract is paused and cannot process the operation.       |
/// | 6    | `InvalidAmount`      | The supplied amount is invalid (e.g. zero or negative).        |
/// | 7    | `NotInitialized`     | The contract has not been initialized.                         |
///
/// # Mapping to shared `ContractError`
///
/// The shared contract error codes (`100..=199`) use the same naming
/// convention (`PascalCase` variants, explicit `#[repr(u32)]`
/// discriminants). Where a shared variant exists, the token contract
/// mirrors its name and semantics:
///
/// - `Unauthorized` (4) mirrors shared `ContractError::Unauthorized` (104).
/// - `Paused` (5) mirrors shared `ContractError::Paused` (105).
/// - `InvalidAmount` (6) mirrors shared `ContractError::InvalidAmount` (106).
/// - `NotInitialized` (7) mirrors shared `ContractError::NotInitialized` (107).
///
/// Token-specific variants (`SupplyCapExceeded`, `AccountFrozen`,
/// `InsufficientBalance`) have no shared counterpart and remain in the
/// token range.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u32)]
pub enum Error {
    /// Minting would push the total supply above the configured `max_supply`.
    SupplyCapExceeded = 1,
    /// The sender or the recipient account has been deauthorized (frozen).
    AccountFrozen = 2,
    /// The account does not hold enough tokens for the clawback.
    InsufficientBalance = 3,
    /// The caller is not authorized to perform the operation.
    Unauthorized = 4,
    /// The contract is paused and cannot process the operation.
    Paused = 5,
    /// The supplied amount is invalid (e.g. zero or negative).
    InvalidAmount = 6,
    /// The contract has not been initialized.
    NotInitialized = 7,
}