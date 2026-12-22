# Multi-Yield Vault Contract

An aggregator vault that accepts a single deposit token and splits it across up
to `MAX_POOLS` (8) registered Soroban AMM pools. `rebalance()` estimates each
pool's fee APR and moves funds toward the best performers with slippage
protection.

## Purpose
- Single-asset yield aggregation over multiple AMM pools.
- Benchmark contract for multi-contract calls and storage access in SoroScope
  (`multi-yield-vault`).

## Methods
| Method | Auth | Description |
|---|---|---|
| `initialize(admin, deposit_token, slippage_bps, volume_proxy_bps)` | none (one-shot) | Configures token, admin, slippage and APR volume proxy. |
| `register_pool(pool, deposit_is_a)` | admin | Registers an AMM pool (max 8). |
| `set_weights(weights)` | admin | Sets target weights in basis points. |
| `set_slippage(slippage_bps)` | admin | Updates rebalance slippage tolerance. |
| `set_paused(paused)` | admin | Pauses or unpauses deposits and withdrawals. |
| `deposit(from, amount)` | `from.require_auth()` | Deposits the token into the best pool; returns shares minted. |
| `withdraw(to, shares)` | `to.require_auth()` | Burns shares and returns deposit tokens. |
| `rebalance()` | admin | Reallocates assets across pools by estimated APR. |
| `get_vault()`, `get_pools()`, `vault_balance(user)`, `total_assets()`, `convert_to_shares(assets)`, `convert_to_assets(shares)`, `get_aprs()` | none | View helpers. |

## Auth
- Admin: `register_pool`, `set_weights`, `set_slippage`, `set_paused`,
  `rebalance`.
- Users authorize their own `deposit` / `withdraw`.
- Deposits and withdrawals return `Error::Paused` while paused.

## Storage
- Instance: `Vault` (`VaultState`), `Pools` (`Vec<PoolAllocation>`).
- Persistent: `Balance(Address)` — per-user share balance.
- Share pricing uses virtual offsets `VIRTUAL_SHARES = 1_000_000` and
  `VIRTUAL_ASSETS = 1` to resist first-depositor inflation attacks.

## Events
`emit_event` publishes `initialize`, `register_pool`, `set_weights`,
`set_slippage`, `pause`, `deposit`, `withdraw` and `rebalance`.

## Tests
```bash
cargo test --locked -p multi-yield-vault
```
Tests live in `src/test.rs` (initialization, deposits/withdrawals, rebalances,
slippage and pause paths).

## Example Invocation
```bash
stellar contract invoke --id <CONTRACT_ID> --source <USER> --network testnet -- \
  deposit --from <USER_ADDRESS> --amount 1000000
```

## Security Assumptions
- The admin is trusted to register pools, set weights and trigger rebalances.
- APR is an on-chain estimate (`fee_bps * volume_proxy_bps / reserve`), not an
  oracle price; a malicious or misconfigured pool can still cause losses.
- `rebalance` and `withdraw` check received amounts against `slippage_bps`
  (`Error::SlippageExceeded`).
- Paused vaults reject user deposits and withdrawals.
