# Concentrated AMM Contract

A concentrated-liquidity automated market maker (Uniswap v3 style): liquidity
is provided in `[tick_lower, tick_upper]` ranges, tracked per position, and
swaps move a Q64.64 sqrt-price across initialized ticks while accruing fees to
in-range positions.

## Purpose
- Reference implementation of tick-based concentrated liquidity on Soroban.
- Used as a benchmark target for CPU / ledger-footprint profiling in
  SoroScope (`soroscope-concentrated-amm`).

## Methods
| Method | Auth | Description |
|---|---|---|
| `initialize(token_a, token_b, fee_bps, tick_spacing, initial_sqrt_price_x64, initial_tick)` | none (one-shot) | Sets pair, fee, tick spacing and starting price. |
| `set_admin(admin)` | `admin.require_auth()` | Sets the admin once. |
| `set_paused(paused)` | admin | Pauses or unpauses the pool. |
| `is_paused()` | none | Returns pause state. |
| `mint(to, tick_lower, tick_upper, amount_a_desired, amount_b_desired)` | `to.require_auth()` | Adds liquidity in a tick range; returns `(liquidity, amount_0, amount_1)`. |
| `burn(from, tick_lower, tick_upper, liquidity)` | `from.require_auth()` | Removes liquidity; returns `(amount_0, amount_1)`. |
| `collect_fees(from, tick_lower, tick_upper)` | `from.require_auth()` | Collects accrued fees for a position. |
| `swap(to, zero_for_one, amount_specified)` | `to.require_auth()` | Swaps token0→token1 or token1→token0 within current liquidity. |

## Auth
- `initialize` is one-shot (`AlreadyInitialized` on repeat).
- Admin-only: `set_paused`. The admin address is set once via `set_admin`.
- Position owners authorize their own `mint`, `burn`, `collect_fees` and
  `swap` calls.
- `mint`, `burn` and `swap` return `Error::Unauthorized` while the pool is
  paused.

## Storage
- Instance: `TokenA`, `TokenB`, `FeeBps`, `TickSpacing`, `CurrentTick`,
  `CurrentSqrtPrice`, `Liquidity`, `FeeGrowthGlobal0`, `FeeGrowthGlobal1`,
  `Admin`, `Paused`.
- Persistent: `Tick(i32)` (`TickInfo`), `TickBitmap(i32)`,
  `Position(Address, i32, i32)` (`PositionInfo`).

## Events
| Topic | Payload | When |
|---|---|---|
| `init` | `InitializedEvent` | Pool initialized. |
| `mint` | `MintEvent` | Liquidity added. |
| `burn` | `BurnEvent` | Liquidity removed. |
| `swap` | `SwapEvent` | Swap executed. |
| `pause` | `PauseEvent` | Pause flag changed. |

## Tests
```bash
cargo test --locked -p soroscope-concentrated-amm
```
Tests live in `src/test.rs` (pool lifecycle, positions, swaps) and
`src/math.rs` (tick/sqrt-price math).

## Example Invocation
```bash
stellar contract invoke --id <CONTRACT_ID> --source <ADMIN> --network testnet -- \
  set_paused --paused true
```

## Security Assumptions
- Tick bounds are `MIN_TICK = -524_280` .. `MAX_TICK = 524_280`; ranges must be
  aligned to `tick_spacing` and `tick_lower < tick_upper`.
- Fees are capped at `10_000` bps and amounts use checked `u128` math
  (`Error::MathError` on overflow).
- Slippage limits are enforced via `Error::SlippageExceeded`.
- The admin is trusted to pause/unpause; there is no upgrade path.
