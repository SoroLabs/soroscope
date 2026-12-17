# SoroScope Architecture

This document describes how SoroScope is put together: the request flow from the web dashboard through the core Rust server to Soroban RPC and on-chain contracts, which modules own which responsibilities, how the system is deployed, and where to make common changes.

If you are new to the codebase, read the [Request Flow](#request-flow) and [Where to Change What](#where-to-change-what) sections first.

---

## Repository Layout

```
soroscope/
├── core/                 # Rust server: API, indexing, Soroban RPC client
├── web/                  # Frontend dashboard (TypeScript/React)
├── contracts/            # Soroban smart contracts (Rust -> WASM)
│   └── emergency_guard/  # Shared pause/admin guard crate
├── docs/                 # Architecture, guides, integration docs
└── README.md
```

The three top-level areas — `core`, `web`, and `contracts` — are the primary boundaries. Each has a clear owner and a narrow interface to the others:

- **`web`** talks to **`core`** over HTTP/JSON. It never talks to Soroban RPC or contracts directly.
- **`core`** talks to **Soroban RPC** and to **contracts** (via generated bindings / contract clients). It is the only component that holds RPC credentials.
- **`contracts`** are deployed to the Stellar network and are invoked through Soroban RPC. They know nothing about `core` or `web`.

---

## Request Flow

```
┌──────────────────────────────────────────────────────────────────────┐
│                          web/ (Dashboard)                            │
│  React UI · wallet connection · charts · admin controls              │
└───────────────────────────────┬──────────────────────────────────────┘
                                │  HTTP/JSON (REST)
                                │  e.g. GET /api/pools, POST /api/pause
                                ▼
┌──────────────────────────────────────────────────────────────────────┐
│                          core/ (Rust Server)                         │
│                                                                      │
│  ┌────────────┐   ┌──────────────┐   ┌───────────────────────────┐  │
│  │  HTTP API  │──▶│  Services    │──▶│  Soroban RPC Client       │  │
│  │  handlers  │   │  (domain)    │   │  (simulate / send / read) │  │
│  └────────────┘   └──────┬───────┘   └─────────────┬─────────────┘  │
│                          │                         │                │
│                   ┌──────▼───────┐                 │                │
│                   │  Indexer /   │                 │                │
│                   │  Cache / DB  │                 │                │
│                   └──────────────┘                 │                │
└────────────────────────────────────────────────────┼────────────────┘
                                                     │  JSON-RPC (HTTPS)
                                                     ▼
┌──────────────────────────────────────────────────────────────────────┐
│                        Soroban RPC (Stellar)                         │
│  getLedgerEntries · simulateTransaction · sendTransaction            │
│  getEvents · getTransaction                                          │
└───────────────────────────────┬──────────────────────────────────────┘
                                │  contract invocation
                                ▼
┌──────────────────────────────────────────────────────────────────────┐
│                     Soroban Contracts (on-chain)                     │
│  liquidity_pool · token · factory · cross_call · emergency_guard     │
└──────────────────────────────────────────────────────────────────────┘
```

### Walkthrough of a typical request

1. **User action in `web`** — e.g. the dashboard loads pool stats or an admin clicks "Pause swaps".
2. **HTTP request to `core`** — the frontend calls a REST endpoint on the core server. Wallet signatures for admin actions are produced client-side and forwarded with the request.
3. **Service layer in `core`** — the handler validates input, resolves the target contract, and delegates to a domain service.
4. **Read path** — for queries, the service serves from the indexer/cache when fresh, otherwise reads ledger state through the Soroban RPC client (`getLedgerEntries` / `simulateTransaction`).
5. **Write path** — for state-changing actions, the service builds a transaction, simulates it via RPC, attaches the user's signature, and submits it with `sendTransaction`.
6. **Soroban RPC → contract** — the RPC node routes the invocation to the target contract (e.g. `liquidity_pool`), which enforces its own guards (such as `EmergencyGuard`) before mutating state.
7. **Response back up the stack** — transaction result / ledger data flows back through `core` to `web`, which updates the UI.

> **Rule of thumb:** `web` is presentation + wallet signing. `core` is orchestration + RPC. `contracts` are the source of truth for on-chain state and invariants.

---

## Module Ownership & Responsibility Map

### `core/` — Rust server

| Module | Responsibility | Owns |
| ------ | -------------- | ---- |
| `api` / `handlers` | HTTP routing, request/response (de)serialization, auth checks | Public REST surface |
| `services` | Domain logic: pool queries, pause/resume orchestration, admin actions | Business rules |
| `rpc` (Soroban client) | Build/simulate/submit transactions, read ledger entries, subscribe to events | All Soroban RPC interaction |
| `indexer` | Consume contract events, maintain derived state | Event ingestion, backfill |
| `storage` / `db` | Persistence for indexed data and caches | Schema, migrations |
| `config` | Network selection (testnet/mainnet), RPC URLs, contract IDs | Runtime configuration |
| `bindings` | Generated contract client bindings | Contract ABI mirror |

### `web/` — Dashboard

| Module | Responsibility | Owns |
| ------ | -------------- | ---- |
| `pages` / `routes` | Screen composition and navigation | User-facing flows |
| `components` | Reusable UI (charts, tables, modals, status badges) | Presentation |
| `api` (client) | Typed HTTP client for `core` endpoints | Frontend/backend contract |
| `wallet` | Wallet connection and transaction signing | Key handling (never leaves client) |
| `state` | Client-side cache and store | UI state |

### `contracts/` — Soroban contracts

| Module | Responsibility | Owns |
| ------ | -------------- | ---- |
| `emergency_guard` | Shared pause bitmask, admin list, threshold, rotation | Cross-contract safety primitive |
| `liquidity_pool` | Pool state, swaps, deposits, withdrawals | Pool invariants |
| `token` | Token balances, mint/burn/transfer | Token accounting |
| `factory` | Contract deployment and registry | Contract creation |
| `cross_call` | Cross-contract invocation helpers | Inter-contract messaging |

### `docs/` — Documentation

| File | Purpose |
| ---- | ------- |
| `ARCHITECTURE.md` | This document — system overview, ownership, deployment |
| `EMERGENCY_GUARD_INTEGRATION.md` | How to wire `emergency_guard` into a contract |
| `EMERGENCY_GUARD_SETUP.md` | Quick setup for the guard crate |
| `IMPLEMENTATION_GUIDE.md` | Detailed guard design notes |

---

## Deployment Topology

```
                        ┌───────────────────────────┐
                        │        End Users          │
                        │   (browser + wallet)      │
                        └─────────────┬─────────────┘
                                      │ HTTPS
                                      ▼
                        ┌───────────────────────────┐
                        │   CDN / Static Hosting    │
                        │   web/ build (SPA)        │
                        └─────────────┬─────────────┘
                                      │ HTTPS (REST)
                                      ▼
                        ┌───────────────────────────┐
                        │   core/ server instance   │
                        │   (container / VM)        │
                        │   ┌───────────────────┐   │
                        │   │ API + services    │   │
                        │   │ indexer worker    │   │
                        │   └─────────┬─────────┘   │
                        └─────────────┼─────────────┘
                                      │
                     ┌────────────────┼────────────────┐
                     ▼                ▼                ▼
             ┌──────────────┐ ┌──────────────┐ ┌──────────────┐
             │  Database /  │ │ Soroban RPC  │ │  Secrets /   │
             │  cache       │ │ (testnet or  │ │  config      │
             │              │ │  mainnet)    │ │              │
             └──────────────┘ └──────┬───────┘ └──────────────┘
                                     │
                                     ▼
                          ┌──────────────────────┐
                          │  Stellar / Soroban   │
                          │  network + contracts │
                          └──────────────────────┘
```

**Environments**

- **Local dev** — `web` dev server, `core` run locally against Soroban testnet RPC, contracts deployed to testnet.
- **Testnet** — full stack deployed against Soroban testnet; used for integration testing and review.
- **Mainnet** — production stack; `core` configured with mainnet RPC URL and mainnet contract IDs. Contract upgrades are gated by admin controls (see EmergencyGuard below).

**Configuration boundaries**

- Contract IDs and RPC URLs live in `core/config` (per environment) and are surfaced to `web` via `core` API — the frontend never hardcodes network details.
- Secrets (RPC credentials, DB URLs) live only in the `core` deployment environment.

---

## Where to Change What

| I want to… | Change this | Notes |
| ---------- | ----------- | ----- |
| Add or change a REST endpoint | `core/src/api` + `core/src/services` | Keep handlers thin; logic in services |
| Change how transactions are built/sent | `core/src/rpc` | Single place for Soroban RPC calls |
| Add a new indexed event | `core/src/indexer` + `core/src/storage` | Update schema/migrations |
| Add a new dashboard screen | `web/src/pages` + `web/src/components` | Use typed client in `web/src/api` |
| Change the frontend/backend contract | `web/src/api` and `core/src/api` together | Update both sides in one PR |
| Change wallet/signing behavior | `web/src/wallet` | Signing stays client-side |
| Add a new contract | `contracts/<name>/` | Add to factory/registry if deployable |
| Change pause/admin behavior | `contracts/emergency_guard` | Affects all contracts using the guard |
| Change pool logic | `contracts/liquidity_pool` | Re-run guard integration tests |
| Change token logic | `contracts/token` | |
| Change deployment config | `core/src/config` + deployment manifests | Per-environment values |
| Update architecture docs | `docs/ARCHITECTURE.md` | Keep diagrams in sync with code |

---

## EmergencyGuard Contract Design

The following sections preserve the design of the shared `emergency_guard` crate used by SoroScope contracts.

### System Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    All Soroban Contracts                        │
│  (liquidity_pool, token, factory, cross_call, etc.)            │
└──────────────────────────┬──────────────────────────────────────┘
                           │ depends on
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                 EmergencyGuard Crate                            │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │ DefaultEmergencyGuard (Main Implementation)              │  │
│  │  • init_guard()                                          │  │
│  │  • check_not_paused()                                    │  │
│  │  • set_pause_state() - granular pause control            │  │
│  │  • emergency_pause_all() / resume_all()                  │  │
│  │  • rotate_admin() - secure admin transitions             │  │
│  │  • add_admin() / remove_admin()                          │  │
│  │  • get_admins() / get_threshold()                        │  │
│  └──────────────────────────────────────────────────────────┘  │
│                                                                 │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │ PauseType (Bitmask - 32 operations in u32)               │  │
│  │  • SWAP        = 1 << 0                                  │  │
│  │  • DEPOSIT     = 1 << 1                                  │  │
│  │  • WITHDRAW    = 1 << 2                                  │  │
│  │  • TRANSFER    = 1 << 3                                  │  │
│  │  • MINT        = 1 << 4                                  │  │
│  │  • BURN        = 1 << 5                                  │  │
│  │  (plus 26 more available)                                │  │
│  └──────────────────────────────────────────────────────────┘  │
│                                                                 │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │ Storage (Instance Storage via DataKey)                   │  │
│  │  • PauseState       -> u32 (bitmask)                    │  │
│  │  • Admins           -> Vec<Address>                      │  │
│  │  • SignatureThreshold -> u32                             │  │
│  └──────────────────────────────────────────────────────────┘  │
│                                                                 │
│  ┌──────────────────────────────────────────────────────────┐  │
│  │ Error Types                                              │  │
│  │  • Unauthorized                                          │  │
│  │  • Paused                                                │  │
│  │  • InsufficientSignatures                                │  │
│  │  • InvalidThreshold                                      │  │
│  │  • AdminNotFound                                         │  │
│  └──────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### Usage Pattern

```
Contract Initialization
       ▼
┌──────────────────────────┐
│ pub fn initialize(...) { │
│   ...                    │
│   init_guard(admins, 1)  │────► Initialize guard with admin list
│ }                        │
└──────────────────────────┘
       ▲
       │ (once)

Operation Execution
       ▼
┌────────────────────────────────────┐
│ pub fn swap(amount) {              │
│   check_not_paused(SWAP)?  ◄────── Check if operation paused
│   // Execute swap                  │
│   transfer_tokens(...)             │
│ }                                  │
└────────────────────────────────────┘
       ▲
       │ (every operation)

Admin Control
       ▼
┌──────────────────────────────────┐
│ pub fn pause_swaps() {            │
│   set_pause_state(SWAP, true)     │ Pause swaps, keep others active
│ }                                 │
└──────────────────────────────────┘
       ▲
       │ (admin only)

Emergency Control
       ▼
┌──────────────────────────────────┐
│ pub fn emergency_pause_all() {    │
│   emergency_pause_all()  ◄─ Pause all (bitmask = U32::MAX)
│ }                                 │
└──────────────────────────────────┘
```

### Data Structure

#### PauseState Bitmask Example

```
Initial State (Nothing Paused):
  0b00000000000000000000000000000000 = 0x00000000

Pause Swaps:
  0b00000000000000000000000000000001 = 0x00000001 (SWAP bit set)

Pause Swaps + Deposits:
  0b00000000000000000000000000000011 = 0x00000003 (SWAP + DEPOSIT bits)

Pause Swaps + Deposits + Withdrawals:
  0b00000000000000000000000000000111 = 0x00000007 (SWAP + DEPOSIT + WITHDRAW)

Emergency Pause All:
  0b11111111111111111111111111111111 = 0xFFFFFFFF (All bits set)
```

### Admin Rotation Flow

```
Current State:
  Admins: [admin1, admin2, admin3]

admin1 initiates rotation to admin4:
  admin1.require_auth() ✓

After rotation:
  Admins: [admin4, admin2, admin3]

Result:
  • admin1 is no longer an admin
  • admin4 is now an admin
  • No funds transferred
  • Change takes effect immediately
```

### Multi-Signature (Current vs Future)

#### Current Implementation

```
Admin List: [admin1, admin2, admin3]
Threshold: 1

Any single admin can:
  ✓ set_pause_state()
  ✓ emergency_pause_all()
  ✓ rotate_admin()
```

#### Future Enhancement

```
Admin List: [admin1, admin2, admin3]
Threshold: 2

For critical operations, require 2 of 3 signatures:
  require verify_signature(admin1, sig1) ✓
  require verify_signature(admin2, sig2) ✓

  Then: pause_all() executes
```

### Storage Efficiency

#### Before (Boolean per contract)

```
liquidity_pool:  bool paused (1 byte per LP contract) + logic + tests
token:           bool paused (1 byte per token contract) + logic + tests
factory:         bool paused (1 byte per factory) + logic + tests
...multiply across 100+ contracts...
```

#### After (Unified Bitmask)

```
ALL contracts: u32 pause_state (4 bytes total, 32 operations)
              Vec<Address> admins (shared)
              u32 threshold (shared)

Benefits:
  • 87.5% smaller pause state (1 byte vs 8+ bytes per operation)
  • Single implementation (no duplication)
  • 26 unused bits available for future operations
```

### Integration Checklist by Contract

| Contract       | Current Status        | Todo                     |
| -------------- | --------------------- | ------------------------ |
| liquidity_pool | EmergencyGuard bitmask (`PauseState` u32) | Done |
| token          | No pause              | Add pause support        |
| factory        | No pause              | Add pause support        |
| cross_call     | No pause              | Add pause support        |
| hello_soroban  | N/A                   | N/A                      |
| cpu_heavy      | N/A                   | N/A                      |
| storage_heavy  | N/A                   | N/A                      |

### Error Handling Examples

```rust
// Check if operation is paused
match DefaultEmergencyGuard::check_not_paused(&env, PauseType::SWAP) {
    Ok(()) => {
        // Continue with operation
    },
    Err(GuardError::Paused) => {
        // Operation blocked - already logged by guard
        return Err(ContractError::Paused);
    },
    Err(_) => {
        // Other errors (initialization issues, etc.)
        return Err(ContractError::InternalError);
    }
}
```

### Event Audit Trail

All administrative actions are logged:

```
[TIMESTAMP] Init Guard: admins=[addr1, addr2], threshold=2
[TIMESTAMP] Pause state updated: operation=1, paused=true
[TIMESTAMP] Emergency pause all activated by addr1
[TIMESTAMP] Resume all activated by addr2
[TIMESTAMP] Admin added: addr3
[TIMESTAMP] Admin removed: addr4
[TIMESTAMP] Admin rotated: addr1 -> addr5
```

### File Organization

```
contracts/
├── emergency_guard/
│   ├── Cargo.toml              ◄── Define package
│   ├── src/
│   │   ├── lib.rs              ◄── Core implementation
│   │   └── test.rs             ◄── Unit tests
│   ├── examples/
│   │   └── simple_token.rs      ◄── Example contract
│   └── README.md                ◄── API documentation
│
├── [other contracts]
│   └── Cargo.toml              ◄── Add emergency_guard dependency
│
├── IMPLEMENTATION_GUIDE.md      ◄── Detailed design notes
├── EMERGENCY_GUARD_INTEGRATION.md ◄── How to integrate
└── EMERGENCY_GUARD_SETUP.md    ◄── Quick setup
```

### Key Features Summary

| Feature               | Description                   | Benefit                               |
| --------------------- | ----------------------------- | ------------------------------------- |
| **Granular Pausing**  | 32 individual operation types | Pause swaps, keep withdrawals working |
| **Multi-Sig Ready**   | Threshold + admin list        | Scale to N-of-M governance            |
| **Admin Rotation**    | Direct replacement            | No fund movement needed               |
| **Efficient Storage** | Bitmask (4 bytes)             | vs 8+ bytes traditional boolean       |
| **Event Logging**     | All actions logged            | Complete audit trail                  |
| **Error Types**       | Specific GuardError codes     | Clear error handling                  |
| **Test Coverage**     | Comprehensive unit tests      | Verify all operations work            |
| **Documentation**     | 3 detailed guides             | Easy onboarding                       |

### Deployment Timeline

```
Week 1: Complete ✅
  • Design & implement EmergencyGuard
  • Write tests and documentation
  • Create examples

Week 2: Integration (In Progress)
  • Integrate into liquidity_pool
  • Integrate into token
  • Integrate into factory

Week 3: Testing & Review
  • Test on testnet
  • Gather feedback
  • Optimize if needed

Week 4: Production
  • Merge to main
  • Deploy to mainnet
  • Monitor and support
```

### Security Guarantees

1. **Admin Authorization** - Only authorized admins can pause/unpause
2. **Atomic Operations** - Pause state changes are atomic
3. **No Fund Movement** - Admin rotation doesn't move funds
4. **Threshold Protection** - Can't remove below minimum admins
5. **Event Logging** - All operations logged for audit
6. **Graceful Degradation** - Pause doesn't lose user funds

### Future Enhancements

- [ ] Timelock for emergency_pause_all (e.g., 1 hour delay)
- [ ] Voting system for admin decisions
- [ ] Pause duration limits (auto-unpause)
- [ ] Cross-contract guard coordination
- [ ] Dashboard for monitoring pause states
- [ ] Integration with Stellar's multi-sig accounts

---

## Related Documentation

- [EmergencyGuard Integration Guide](./EMERGENCY_GUARD_INTEGRATION.md)
- [EmergencyGuard Setup](./EMERGENCY_GUARD_SETUP.md)
- [Implementation Guide](./IMPLEMENTATION_GUIDE.md)
- [Contributing Guide](../CONTRIBUTING.md)