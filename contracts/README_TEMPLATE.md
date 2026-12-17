# <Contract Name> Contract

One-paragraph purpose statement: what the contract does and where it sits in
SoroScope.

## Purpose
- What problem the contract solves.
- Where its `.wasm` is consumed (core simulation, web dashboard, resource
  benchmarks, integration tests).

## Methods
| Method | Auth | Description |
|---|---|---|
| `initialize(...)` | none (one-shot) | Configure the contract. |
| `...` | `require_auth()` on <role> | ... |

## Auth
- Which calls are public, which require the depositor / admin / guardian, and
  which are permissionless once a precondition holds.

## Storage
- `DataKey` variants and whether they live in instance, persistent or
  temporary storage.
- TTL / extension strategy.

## Events
| Topic | Payload | When |
|---|---|---|
| `...` | `...Event` | ... |

## Tests
```bash
cargo test --locked -p <package-name>
```
- Where the tests live (`src/test.rs` or inline `#[cfg(test)]`) and what they
  cover.

## Example Invocation
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <IDENTITY> \
  --network testnet \
  -- <method> --<arg> <value>
```

## Security Assumptions
- Trusted roles and what they can do.
- Invariants the contract enforces (replay protection, timelocks, pause, ...).
- Known limitations / out-of-scope behaviour.

## For New Contracts
1. Copy this file to `contracts/<your_contract>/README.md`.
2. Fill every section; delete sections that do not apply rather than leaving
   placeholders.
3. Link the README from the root `README.md` or `docs/DOCUMENTATION_INDEX.md`
   when the contract is a reference implementation.
