# Development Guide

This guide covers setting up your environment and the development standards we follow at SoroScope.

## 🚀 Getting Started

### Prerequisites
- **Rust** (latest stable)
- **Node.js** (>= 18)
- **Stellar CLI** (`stellar-cli`, the successor to the deprecated `soroban` CLI)

### Monorepo Setup
1.  **Fork** the repository and clone it locally.
2.  **Rust Core**: Build the backend.
    ```bash
    cargo build -p soroscope-core
    ```
3.  **Web Dashboard**: Install frontend dependencies.
    ```bash
    cd web
    npm install
    ```
4.  **Contracts**: Compile the sample contracts.
    ```bash
    cargo build --target wasm32-unknown-unknown --release
    ```
    You can also build and deploy contracts with the Stellar CLI:
    ```bash
    stellar contract build
    stellar contract deploy \
      --wasm target/wasm32-unknown-unknown/release/<contract_name>.wasm \
      --source <identity> \
      --network testnet
    ```
    > **Backwards compatibility:** The legacy `soroban contract build` and `soroban contract deploy` commands still work in older `soroban-cli` installations, but they are deprecated. Prefer the `stellar contract ...` equivalents above.

## 🛠️ Development Standards

### Rust Code
- **Formatting**: Always run `cargo fmt` before committing.
- **Linting**: Run `cargo clippy` to check for common mistakes.
- **Tests**: Ensure all tests pass with `cargo test`.

### Frontend (Next.js)
- **Styling**: Use Tailwind CSS for consistency.
- **Linting**: Run `npm run lint` within the `/web` directory.
- **Testing**: Run `npm test` within the `/web` directory to run unit tests.
- **Components**: Keep components modular and placed in `/web/components`.
- **Error Handling**: Standardized Soroban error codes (1..17 and domain codes 100+) are automatically decoded from raw `HostError` strings into human-readable user messages via `web/lib/errorHandling.ts` and displayed in invocation toasts.
- **State Persistence**: See [Frontend Persistence](../web/FRONTEND_PERSISTENCE.md) for details on how analysis results are persisted across page refreshes.

### Contracts
- Use **Soroban SDK v22.0.0** or higher.
- Avoid deprecated methods like `register_contract` (use `register` instead).

#### Contract Tests & WASM Builds
All 38 crates under `contracts/` are members of the root Cargo workspace, so
`cargo test` at the repo root covers them together with `core`. To run and
build contracts individually:

```bash
# Test every contract, then build WASM for those with a cdylib target
bash scripts/test-contracts.sh --wasm

# One contract (directory name under contracts/)
bash scripts/test-contracts.sh --wasm liquidity_pool

# Equivalent raw cargo commands (package name from contracts/*/Cargo.toml)
cargo test --locked -p liquidity_pool
cargo build --locked -p liquidity_pool --target wasm32-unknown-unknown --release

# Inventory: contract directory, package name, WASM-capable
bash scripts/test-contracts.sh --list
```

CI runs `scripts/test-contracts.sh --wasm` in the `contracts` job of
`.github/workflows/ci.yml`.

No contract crate is excluded from the workspace, and every crate has in-crate
tests (`src/test.rs` or inline `#[cfg(test)]`). 32 crates declare
`crate-type = ["cdylib", "rlib"]` and are built to `wasm32-unknown-unknown` by
`--wasm`; 6 are library-only crates with no WASM artefact: `auction_factory`,
`batch_transfer`, `emergency_guard`, `error_codes`, `payout_velocity` and
`proxy`.

