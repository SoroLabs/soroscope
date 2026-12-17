# Simulation Hot-Path Benchmark Baseline

## Representative Contract Cases
- `batch_transfer`: Multi-recipient token transfer simulation.
- `concentrated_amm`: Swap and liquidity-range simulation.
- `cdp`: Collateralized debt position health-factor and liquidation simulation.

## Profiling & Hot Paths
Run Criterion benchmarks in `core/src/benchmarks.rs` and profile `core/src/engine/` with `cargo flamegraph`:
```sh
cargo bench --package soroscope-core
```

## Regression Threshold
- Mean simulation latency regression > 10% against baseline requires investigation before merge.
- Peak allocation count regression > 15% in `core/src/engine/` hot paths is flagged in CI resource-regression checks.