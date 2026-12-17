#![no_std]
use soroban_sdk::contracterror;

/// Unified error codes shared across all SoroScope contracts.
///
/// Each variant maps to a stable `u32` discriminant so that the SoroScope UI
/// can decode errors consistently regardless of which contract emitted them.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ContractError {
    // ── Initialisation ──────────────────────────────────────────────────────
    AlreadyInitialized = 1,
    NotInitialized = 2,

    // ── Authorisation ───────────────────────────────────────────────────────
    Unauthorized = 3,

    // ── Balances & liquidity ─────────────────────────────────────────────────
    InsufficientBalance = 4,
    InsufficientLiquidity = 5,
    InsufficientShares = 6,
    InsufficientAllowance = 7,

    // ── Swap / pricing ───────────────────────────────────────────────────────
    SlippageExceeded = 8,

    // ── Fee management ───────────────────────────────────────────────────────
    InvalidFee = 9,
    NoPendingFeeUpdate = 10,
    TimelockNotElapsed = 11,

    // ── Oracle ───────────────────────────────────────────────────────────────
    OracleNotConfigured = 12,
    InvalidOraclePrice = 13,

    // ── Circuit-breaker ──────────────────────────────────────────────────────
    Paused = 14,

    // ── Math ─────────────────────────────────────────────────────────────────
    Overflow = 15,
    DivisionByZero = 16,
    InvalidInput = 17,
    InvalidAmount = 18,

    // ── Staking ──────────────────────────────────────────────────────────────
    WithdrawExceedsSurplus = 19,

    // ── Rate-limiting / velocity ──────────────────────────────────────────────
    /// Payout velocity guard rejected the transaction (epoch cap, min spacing,
    /// or rolling-window cap exceeded).
    RateLimited = 20,
    /// Contract pool has insufficient funds to honour a payout.
    InsufficientFunds = 21,
    /// Loss exceeds total receipt supply (backstop contracts).
    LossExceedsSupply = 22,
    /// Grant has not been approved for this recipient.
    GrantNotApproved = 23,

    // ── Governance / voting ──────────────────────────────────────────────────
    /// Quorum threshold is invalid (zero, or greater than total weight).
    InvalidQuorum = 24,
    /// Voting weights are invalid (e.g. do not sum to the required total).
    InvalidWeights = 25,
    /// Proposal does not exist.
    ProposalNotFound = 26,
    /// Voting window for the proposal is closed.
    VotingClosed = 27,

    // ── Pool registry ────────────────────────────────────────────────────────
    /// Too many pools registered; registry capacity reached.
    TooManyPools = 28,
    /// Pool is already registered.
    PoolAlreadyRegistered = 29,
    /// Pool is not registered.
    PoolNotRegistered = 30,

    // ── Upgrades ─────────────────────────────────────────────────────────────
    /// No pending upgrade was found.
    NoPendingUpgrade = 31,
    /// Proposed implementation address is invalid.
    InvalidImplementation = 32,

    // ── Oracle (extended) ────────────────────────────────────────────────────
    /// Oracle price feed is stale.
    StalePrice = 33,
    /// Oracle price feed is invalid or malformed.
    InvalidOracleFeed = 34,

    // ── Storage ──────────────────────────────────────────────────────────────
    /// Required storage entry is missing.
    MissingEntry = 35,
    /// Stored data is corrupted or inconsistent.
    StorageCorrupted = 36,

    // ── Math (extended) ──────────────────────────────────────────────────────
    /// Arithmetic underflow occurred.
    Underflow = 37,
}

/// Documented numeric ranges for `ContractError` discriminants.
///
/// The ranges below are stable and reserved so that off-chain consumers can
/// classify errors by contract domain without decoding every variant:
///
/// | Range     | Domain                                   |
/// |-----------|------------------------------------------|
/// | 1..=3     | Initialisation & authorisation           |
/// | 4..=7     | Balances, liquidity & allowances         |
/// | 8..=8     | Swap / pricing                           |
/// | 9..=11    | Fee management                           |
/// | 12..=13   | Oracle (core)                            |
/// | 14..=14   | Circuit-breaker                          |
/// | 15..=18   | Math & input validation                  |
/// | 19..=19   | Staking                                  |
/// | 20..=23   | Rate-limiting, payouts & backstop        |
/// | 24..=27   | Governance / voting                      |
/// | 28..=30   | Pool registry                            |
/// | 31..=32   | Upgrades                                 |
/// | 33..=34   | Oracle (extended)                        |
/// | 35..=36   | Storage                                  |
/// | 37..=37   | Math (extended)                          |
///
/// New variants must be appended to the end of the enum and to the matching
/// range above; existing discriminants must never be renumbered.
pub const ERROR_CODE_RANGES: &[(u32, u32, &str)] = &[
    (1, 3, "init_auth"),
    (4, 7, "balances_liquidity"),
    (8, 8, "swap_pricing"),
    (9, 11, "fee_management"),
    (12, 13, "oracle_core"),
    (14, 14, "circuit_breaker"),
    (15, 18, "math_input"),
    (19, 19, "staking"),
    (20, 23, "rate_limit_payout_backstop"),
    (24, 27, "governance"),
    (28, 30, "pool_registry"),
    (31, 32, "upgrades"),
    (33, 34, "oracle_extended"),
    (35, 36, "storage"),
    (37, 37, "math_extended"),
];

impl ContractError {
    /// Convert the error variant into its explicit numerical u32 discriminant.
    pub fn as_u32(&self) -> u32 {
        *self as u32
    }

    /// Try to construct a `ContractError` from a numerical u32 discriminant.
    pub fn from_u32(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::AlreadyInitialized),
            2 => Some(Self::NotInitialized),
            3 => Some(Self::Unauthorized),
            4 => Some(Self::InsufficientBalance),
            5 => Some(Self::InsufficientLiquidity),
            6 => Some(Self::InsufficientShares),
            7 => Some(Self::InsufficientAllowance),
            8 => Some(Self::SlippageExceeded),
            9 => Some(Self::InvalidFee),
            10 => Some(Self::NoPendingFeeUpdate),
            11 => Some(Self::TimelockNotElapsed),
            12 => Some(Self::OracleNotConfigured),
            13 => Some(Self::InvalidOraclePrice),
            14 => Some(Self::Paused),
            15 => Some(Self::Overflow),
            16 => Some(Self::DivisionByZero),
            17 => Some(Self::InvalidInput),
            18 => Some(Self::InvalidAmount),
            19 => Some(Self::WithdrawExceedsSurplus),
            20 => Some(Self::RateLimited),
            21 => Some(Self::InsufficientFunds),
            22 => Some(Self::LossExceedsSupply),
            23 => Some(Self::GrantNotApproved),
            24 => Some(Self::InvalidQuorum),
            25 => Some(Self::InvalidWeights),
            26 => Some(Self::ProposalNotFound),
            27 => Some(Self::VotingClosed),
            28 => Some(Self::TooManyPools),
            29 => Some(Self::PoolAlreadyRegistered),
            30 => Some(Self::PoolNotRegistered),
            31 => Some(Self::NoPendingUpgrade),
            32 => Some(Self::InvalidImplementation),
            33 => Some(Self::StalePrice),
            34 => Some(Self::InvalidOracleFeed),
            35 => Some(Self::MissingEntry),
            36 => Some(Self::StorageCorrupted),
            37 => Some(Self::Underflow),
            _ => None,
        }
    }
}

/// JSON schema specification export for cross-language error decoding.
pub const ERROR_SCHEMA_JSON: &str = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "ContractError",
  "type": "object",
  "description": "Explicit numerical discriminant mappings for SoroScope smart contract error codes.",
  "error_codes": [
    { "name": "AlreadyInitialized", "code": 1, "description": "Contract has already been initialized." },
    { "name": "NotInitialized", "code": 2, "description": "Contract has not been initialized yet." },
    { "name": "Unauthorized", "code": 3, "description": "Caller is not authorized to perform this operation." },
    { "name": "InsufficientBalance", "code": 4, "description": "Account balance is insufficient for requested transaction." },
    { "name": "InsufficientLiquidity", "code": 5, "description": "Liquidity pool reserve is insufficient." },
    { "name": "InsufficientShares", "code": 6, "description": "LP share balance is insufficient." },
    { "name": "InsufficientAllowance", "code": 7, "description": "Approved token allowance is insufficient." },
    { "name": "SlippageExceeded", "code": 8, "description": "Slippage tolerance was exceeded during swap." },
    { "name": "InvalidFee", "code": 9, "description": "Fee parameter exceeds allowed threshold." },
    { "name": "NoPendingFeeUpdate", "code": 10, "description": "No pending fee update was found." },
    { "name": "TimelockNotElapsed", "code": 11, "description": "Timelock period has not yet elapsed." },
    { "name": "OracleNotConfigured", "code": 12, "description": "Price oracle is not configured." },
    { "name": "InvalidOraclePrice", "code": 13, "description": "Price returned by oracle is invalid or stale." },
    { "name": "Paused", "code": 14, "description": "Contract execution is currently paused by emergency guard." },
    { "name": "Overflow", "code": 15, "description": "Arithmetic overflow occurred." },
    { "name": "DivisionByZero", "code": 16, "description": "Attempted division by zero." },
    { "name": "InvalidInput", "code": 17, "description": "Input argument provided is invalid." },
    { "name": "InvalidAmount", "code": 18, "description": "Amount is invalid, negative, or below the minimum required." },
    { "name": "WithdrawExceedsSurplus", "code": 19, "description": "Admin withdraw amount exceeds surplus reward tokens." },
    { "name": "RateLimited", "code": 20, "description": "Payout velocity guard rejected the transaction." },
    { "name": "InsufficientFunds", "code": 21, "description": "Contract pool has insufficient funds to honour a payout." },
    { "name": "LossExceedsSupply", "code": 22, "description": "Requested loss exceeds total receipt supply." },
    { "name": "GrantNotApproved", "code": 23, "description": "Grant has not been approved for this recipient." },
    { "name": "InvalidQuorum", "code": 24, "description": "Quorum threshold is invalid." },
    { "name": "InvalidWeights", "code": 25, "description": "Voting weights are invalid." },
    { "name": "ProposalNotFound", "code": 26, "description": "Proposal does not exist." },
    { "name": "VotingClosed", "code": 27, "description": "Voting window for the proposal is closed." },
    { "name": "TooManyPools", "code": 28, "description": "Pool registry capacity reached." },
    { "name": "PoolAlreadyRegistered", "code": 29, "description": "Pool is already registered." },
    { "name": "PoolNotRegistered", "code": 30, "description": "Pool is not registered." },
    { "name": "NoPendingUpgrade", "code": 31, "description": "No pending upgrade was found." },
    { "name": "InvalidImplementation", "code": 32, "description": "Proposed implementation address is invalid." },
    { "name": "StalePrice", "code": 33, "description": "Oracle price feed is stale." },
    { "name": "InvalidOracleFeed", "code": 34, "description": "Oracle price feed is invalid or malformed." },
    { "name": "MissingEntry", "code": 35, "description": "Required storage entry is missing." },
    { "name": "StorageCorrupted", "code": 36, "description": "Stored data is corrupted or inconsistent." },
    { "name": "Underflow", "code": 37, "description": "Arithmetic underflow occurred." }
  ]
}"#;

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_explicit_numerical_discriminants() {
        assert_eq!(ContractError::AlreadyInitialized.as_u32(), 1);
        assert_eq!(ContractError::NotInitialized.as_u32(), 2);
        assert_eq!(ContractError::Unauthorized.as_u32(), 3);
        assert_eq!(ContractError::InsufficientBalance.as_u32(), 4);
        assert_eq!(ContractError::InsufficientLiquidity.as_u32(), 5);
        assert_eq!(ContractError::InsufficientShares.as_u32(), 6);
        assert_eq!(ContractError::InsufficientAllowance.as_u32(), 7);
        assert_eq!(ContractError::SlippageExceeded.as_u32(), 8);
        assert_eq!(ContractError::InvalidFee.as_u32(), 9);
        assert_eq!(ContractError::NoPendingFeeUpdate.as_u32(), 10);
        assert_eq!(ContractError::TimelockNotElapsed.as_u32(), 11);
        assert_eq!(ContractError::OracleNotConfigured.as_u32(), 12);
        assert_eq!(ContractError::InvalidOraclePrice.as_u32(), 13);
        assert_eq!(ContractError::Paused.as_u32(), 14);
        assert_eq!(ContractError::Overflow.as_u32(), 15);
        assert_eq!(ContractError::DivisionByZero.as_u32(), 16);
        assert_eq!(ContractError::InvalidInput.as_u32(), 17);
        assert_eq!(ContractError::InvalidAmount.as_u32(), 18);
        assert_eq!(ContractError::WithdrawExceedsSurplus.as_u32(), 19);
        assert_eq!(ContractError::RateLimited.as_u32(), 20);
        assert_eq!(ContractError::InsufficientFunds.as_u32(), 21);
        assert_eq!(ContractError::LossExceedsSupply.as_u32(), 22);
        assert_eq!(ContractError::GrantNotApproved.as_u32(), 23);
        assert_eq!(ContractError::InvalidQuorum.as_u32(), 24);
        assert_eq!(ContractError::InvalidWeights.as_u32(), 25);
        assert_eq!(ContractError::ProposalNotFound.as_u32(), 26);
        assert_eq!(ContractError::VotingClosed.as_u32(), 27);
        assert_eq!(ContractError::TooManyPools.as_u32(), 28);
        assert_eq!(ContractError::PoolAlreadyRegistered.as_u32(), 29);
        assert_eq!(ContractError::PoolNotRegistered.as_u32(), 30);
        assert_eq!(ContractError::NoPendingUpgrade.as_u32(), 31);
        assert_eq!(ContractError::InvalidImplementation.as_u32(), 32);
        assert_eq!(ContractError::StalePrice.as_u32(), 33);
        assert_eq!(ContractError::InvalidOracleFeed.as_u32(), 34);
        assert_eq!(ContractError::MissingEntry.as_u32(), 35);
        assert_eq!(ContractError::StorageCorrupted.as_u32(), 36);
        assert_eq!(ContractError::Underflow.as_u32(), 37);
    }

    #[test]
    fn test_from_u32_conversion() {
        for code in 1..=37 {
            let err = ContractError::from_u32(code).expect("Valid discriminant should convert");
            assert_eq!(err.as_u32(), code);
        }
        assert_eq!(ContractError::from_u32(0), None);
        assert_eq!(ContractError::from_u32(38), None);
    }

    #[test]
    fn test_error_code_ranges_cover_all_variants() {
        for code in 1..=37 {
            let covered = ERROR_CODE_RANGES
                .iter()
                .any(|(lo, hi, _)| code >= *lo && code <= *hi);
            assert!(covered, "code {code} is not covered by ERROR_CODE_RANGES");
        }
    }

    #[test]
    fn test_schema_json_contains_all_variants() {
        assert!(ERROR_SCHEMA_JSON.contains("AlreadyInitialized"));
        assert!(ERROR_SCHEMA_JSON.contains("InvalidInput"));
        assert!(ERROR_SCHEMA_JSON.contains("InvalidAmount"));
        assert!(ERROR_SCHEMA_JSON.contains("WithdrawExceedsSurplus"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 1"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 18"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 19"));
        assert!(ERROR_SCHEMA_JSON.contains("RateLimited"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 20"));
        assert!(ERROR_SCHEMA_JSON.contains("GrantNotApproved"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 23"));
        assert!(ERROR_SCHEMA_JSON.contains("InvalidQuorum"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 24"));
        assert!(ERROR_SCHEMA_JSON.contains("InvalidWeights"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 25"));
        assert!(ERROR_SCHEMA_JSON.contains("TooManyPools"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 28"));
        assert!(ERROR_SCHEMA_JSON.contains("PoolAlreadyRegistered"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 29"));
        assert!(ERROR_SCHEMA_JSON.contains("NoPendingUpgrade"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 31"));
        assert!(ERROR_SCHEMA_JSON.contains("InvalidImplementation"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 32"));
        assert!(ERROR_SCHEMA_JSON.contains("Underflow"));
        assert!(ERROR_SCHEMA_JSON.contains("\"code\": 37"));
    }
}
#![no_std]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ErrorCategory {
    Auth = 1,
    Math = 2,
    Storage = 3,
    Liquidity = 4,
    Oracle = 5,
    Governance = 6,
}

/// Shared error codes with documented numeric ranges per domain.
///
/// | Range     | Category   |
/// |-----------|------------|
/// | 100..=199 | Auth       |
/// | 200..=299 | Math       |
/// | 300..=399 | Storage    |
/// | 400..=499 | Liquidity  |
/// | 500..=599 | Oracle     |
/// | 600..=699 | Governance |
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum SharedError {
    // Auth (100..=199)
    Unauthorized = 100,
    InvalidCaller = 101,

    // Math (200..=299)
    Overflow = 200,
    Underflow = 201,
    DivisionByZero = 202,

    // Storage (300..=399)
    MissingEntry = 300,
    StorageCorrupted = 301,

    // Liquidity (400..=499)
    InsufficientLiquidity = 400,
    SlippageExceeded = 401,

    // Oracle (500..=599)
    StalePrice = 500,
    InvalidOracleFeed = 501,

    // Governance (600..=699)
    ProposalNotFound = 600,
    VotingClosed = 601,
}

impl SharedError {
    pub const ALL: [Self; 13] = [
        Self::Unauthorized,
        Self::InvalidCaller,
        Self::Overflow,
        Self::Underflow,
        Self::DivisionByZero,
        Self::MissingEntry,
        Self::StorageCorrupted,
        Self::InsufficientLiquidity,
        Self::SlippageExceeded,
        Self::StalePrice,
        Self::InvalidOracleFeed,
        Self::ProposalNotFound,
        Self::VotingClosed,
    ];

    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn category(self) -> ErrorCategory {
        match self {
            Self::Unauthorized | Self::InvalidCaller => ErrorCategory::Auth,
            Self::Overflow | Self::Underflow | Self::DivisionByZero => ErrorCategory::Math,
            Self::MissingEntry | Self::StorageCorrupted => ErrorCategory::Storage,
            Self::InsufficientLiquidity | Self::SlippageExceeded => ErrorCategory::Liquidity,
            Self::StalePrice | Self::InvalidOracleFeed => ErrorCategory::Oracle,
            Self::ProposalNotFound | Self::VotingClosed => ErrorCategory::Governance,
        }
    }

    pub const fn is_retryable(self) -> bool {
        match self {
            // Transient / state or market conditions that may succeed later
            Self::InsufficientLiquidity | Self::SlippageExceeded | Self::StalePrice => true,
            // Deterministic or permission/state failures unless inputs/state change
            Self::Unauthorized
            | Self::InvalidCaller
            | Self::Overflow
            | Self::Underflow
            | Self::DivisionByZero
            | Self::MissingEntry
            | Self::StorageCorrupted
            | Self::InvalidOracleFeed
            | Self::ProposalNotFound
            | Self::VotingClosed => false,
        }
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            100 => Some(Self::Unauthorized),
            101 => Some(Self::InvalidCaller),
            200 => Some(Self::Overflow),
            201 => Some(Self::Underflow),
            202 => Some(Self::DivisionByZero),
            300 => Some(Self::MissingEntry),
            301 => Some(Self::StorageCorrupted),
            400 => Some(Self::InsufficientLiquidity),
            401 => Some(Self::SlippageExceeded),
            500 => Some(Self::StalePrice),
            501 => Some(Self::InvalidOracleFeed),
            600 => Some(Self::ProposalNotFound),
            601 => Some(Self::VotingClosed),
            _ => None,
        }
    }
}

impl TryFrom<u32> for SharedError {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_code(value).ok_or(())
    }
}

#[cfg(test)]
mod shared_error_tests {
    use super::*;

    #[test]
    fn test_all_variants_round_trip() {
        for err in SharedError::ALL {
            assert_eq!(SharedError::from_code(err.code()), Some(err));
        }
    }

    #[test]
    fn test_codes_fall_within_documented_ranges() {
        for err in SharedError::ALL {
            let code = err.code();
            let expected = match err.category() {
                ErrorCategory::Auth => (100, 199),
                ErrorCategory::Math => (200, 299),
                ErrorCategory::Storage => (300, 399),
                ErrorCategory::Liquidity => (400, 499),
                ErrorCategory::Oracle => (500, 599),
                ErrorCategory::Governance => (600, 699),
            };
            assert!(
                code >= expected.0 && code <= expected.1,
                "code {code} outside range for its category"
            );
        }
    }

    #[test]
    fn test_unknown_codes_rejected() {
        assert_eq!(SharedError::from_code(0), None);
        assert_eq!(SharedError::from_code(999), None);
    }
}