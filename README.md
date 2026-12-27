# 🔬 SoroScope: Soroban Resource Profiler

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Stellar Wave](https://img.shields.io/badge/Stellar-Wave_Program-blue)](https://www.drips.network/wave/stellar)

**SoroScope** is a developer tool designed to provide deep visibility into Soroban smart contract resource consumption (CPU, RAM, and Ledger Footprint).

## 🚀 The Vision
Building on Soroban requires careful resource management. SoroScope provides a "Nutrition Label" for your smart contracts, helping you optimize for lower fees and higher performance before you deploy to Mainnet.

## 🧱 Monorepo Structure
- `/core`: Rust-based CLI and API server for simulating and profiling contracts.
- `/web`: Next.js + Tailwind CSS dashboard for visualizing resource heatmaps.
- `/contracts`: Soroban contracts used for benchmarking and integration tests.
- `/docs`: Architecture, API and integration documentation.
- `/scripts`: Deployment helpers.
- `/tests`: Standalone engine integration tests.
- `/.github/workflows`: CI/CD pipelines.

## ⚙️ Getting Started

### Prerequisites
- **Rust** (stable, via [rustup](https://rustup.rs))
- **Node.js** (>= 18) and **npm** / **pnpm** / **yarn**
- Soroban CLI & tooling (recommended) for real-network interaction

### Clone the Repository
```bash
git clone https://github.com/SoroLabs/soroscope
cd soroscope
```

---

## 🧰 Core CLI (`/core`)

The **core** crate is a Rust binary that will power SoroScope's resource profiling.

### Features
- **Resource Profiling**: Analyze CPU, RAM, and ledger footprint consumption
- **Gas Golfing Analysis**: Automated detection of gas-heavy patterns with optimization suggestions
- **Contract Simulation**: Test contract functions with various inputs
- **Fee Market Analysis**: Real-time fee predictions and market conditions

### Build & Run
```bash
# Build the binary
cargo build -p soroscope-core

# Run the server (RUST_LOG=info is required to see API logs)
RUST_LOG=info cargo run -p soroscope-core
```

The server listens on `http://localhost:8080` by default.

### Merkle Tree Utility

The core crate includes an off-chain Merkle Tree utility (`core/src/merkle_tree.rs`) for building binary Merkle trees and generating inclusion proofs compatible with the `cross_chain_verifier` contract.

**Build a tree and get the root:**

```bash
# Run your script that calls MerkleTree::build() and prints the root hex
ROOT=$(cargo run --example build_tree -- --block 1000)

# Post the root on-chain
soroban contract invoke \
  --id <CONTRACT_ID> \
  --source relayer \
  --network testnet \
  -- update_root \
  --block_height 1000 \
  --new_root "$ROOT"
```

**Verify a proof on-chain:**

```bash
soroban contract invoke \
  --id <CONTRACT_ID> \
  --network testnet \
  -- verify_message \
  --block_height 1000 \
  --leaf "<leaf_hex>" \
  --proof '["<sibling_hex>"]' \
  --proof_flags '[true]'
```

**Run Merkle Tree tests:**

```bash
cargo test -p soroscope-core merkle_tree
```

See [`core/MERKLE_TREE_README.md`](./core/MERKLE_TREE_README.md) for full API reference, proof generation examples, and the complete relayer pipeline.

---

## 🌐 Web Dashboard (`/web`)

The **web** app is a Next.js + Tailwind CSS dashboard for exploring resource usage visually.

### Features
- **Client-Side Simulation Rate Limiting**: Throttles contract simulation requests to a maximum of 2 calls per second via `RequestQueueManager` to prevent hitting Soroban RPC rate limits (429/503).
- **Infinite Scroll Telemetry Logs**: Smooth `IntersectionObserver`-based infinite scrolling for browsing historical telemetry logs and transaction records.
- **Subgraph Schema Visualizer**: Interactive React Flow node diagram of cross-contract calls and the ledger keys each invocation reads or writes (**Schema** tab).
- **Global Search (`Cmd+K` / `Ctrl+K`)**: Quick-search overlay for jumping to any panel, page or contract function from anywhere in the app.
- **Custom Endpoints**: `/settings` stores a self-hosted Soroban RPC and indexer URL in LocalStorage, with a connection test for each.
- **Off-Thread WASM Decoding**: Uploaded bytecode is decoded and validated in a dedicated Web Worker, so large contracts never freeze the UI.
- **Diagnostics Footer**: Every page shows the running version, build commit, selected network and API base URL, with a "Copy diagnostics" action for bug reports.

See [docs/FRONTEND_FEATURES.md](docs/FRONTEND_FEATURES.md) for details.

### Environment Variables
Copy [`web/.env.example`](web/.env.example) to `web/.env.local` and adjust as needed. All variables are optional:

| Variable | Purpose | Default |
|---|---|---|
| `NEXT_PUBLIC_API_URL` | Base URL of the SoroScope analyzer backend | `http://localhost:8080` |
| `NEXT_PUBLIC_APP_VERSION` | Version shown in the diagnostics footer | `version` from `web/package.json` |
| `NEXT_PUBLIC_BUILD_COMMIT` | Commit shown in the diagnostics footer | `GITHUB_SHA` in CI, else `git rev-parse --short HEAD` |
| `NEXT_PUBLIC_BUILD_TIME` | Build timestamp in the copied diagnostics | Build time |

### Install Dependencies
```bash
cd web
npm install        # or: pnpm install / yarn install
```

### Run in Development
```bash
npm run dev
```

Then open:
- http://localhost:3000

### Build for Production
```bash
npm run build
npm start
```

### 🧮 Interactive Token Yield & Staking Calculator Widget
The web dashboard includes an interactive **Token Yield & Staking Calculator Widget** enabling users to estimate projected APY, compounding returns, and rewards prior to locking tokens into Soroban smart contracts:
- **Interactive Parameters**: Sliders and numerical inputs for Deposit Amount, Lock Duration (1-36M), Base APY, Compound Frequency (Daily, Weekly, Monthly, Quarterly, Annually, Simple Interest), and Duration Tier Multiplier toggles.
- **Real-Time Return Projections**: Computes Projected Total Balance, Total Rewards, Effective APY, ROI %, and Estimated Daily & Monthly Earnings.
- **Milestone Schedule**: Interactive Monthly Milestone Schedule detailing cumulative yield and balance progression.
- **Input Guardrails**: Numerical fields enforce their documented bounds and sanitize typed text, so negative, blank, non-numeric or overflowing input (e.g. `-`, `abc`, `1e400`) clamps to a finite in-range value instead of producing `NaN` projections.
- **Unit Testing**: Tests under `web/lib/stakingCalculator.test.cjs` and `web/components/StakingCalculator.test.cjs`.

---

## 📦 Contracts (`/contracts`)

This folder contains sample Soroban contracts. To build them for analysis:

```bash
# Build all contracts to WASM
cargo build --target wasm32-unknown-unknown --release

# Or let the helper test each contract and build WASM for the cdylib crates
bash scripts/test-contracts.sh --wasm

# Test a single contract (package name from contracts/*/Cargo.toml)
cargo test --locked -p liquidity_pool
```

The resulting `.wasm` files will be located in `target/wasm32-unknown-unknown/release/`. You can upload these to the Web Dashboard for profiling. See [docs/development.md](docs/development.md) for the contract inventory and per-contract commands.

New contract READMEs follow [contracts/README_TEMPLATE.md](contracts/README_TEMPLATE.md). Reference docs live next to the contracts: [concentrated_amm](contracts/concentrated_amm/README.md), [multi_yield_vault](contracts/multi_yield_vault/README.md), [timelocked_escrow](contracts/timelocked_escrow/README.md), [cross_chain_payload](contracts/cross_chain_payload/README.md), [governance](contracts/governance/README.md), [liquidity_pool](contracts/liquidity_pool/README.md), [cross_chain_verifier](contracts/cross_chain_verifier/README.md).

### CI / local wasm32 contract build check

CI includes a `contracts-wasm32` job that compiles representative Soroban contracts for the release target (`wasm32-unknown-unknown`) to catch regressions early.

Run the same check locally:

```bash
rustup target add wasm32-unknown-unknown
make contracts-wasm32
# or directly:
for c in hello_soroban liquidity_pool emergency_guard cross-chain-payload twap_oracle; do \
  cargo build -p $c --target wasm32-unknown-unknown --release --locked || exit 1; \
done
```

---



## 📅 Roadmap (2026)
- **Phase 1 [COMPLETED]:** Core CLI engine for resource extraction.
- **Phase 2 [IN PROGRESS]:** Integration of Frontend dashboard with Backend simulation engine.
- **Phase 3 [IN PROGRESS]:** Automated optimization recommendations (Gas Golfing Analysis ✓).

---

## 🧪 Development & Scripts

From the **repo root**:

- Check workspace builds:
  ```bash
  cargo build
  ```

- Format Rust code:
  ```bash
  cargo fmt
  ```

- Lint / type-check web app:
  ```bash
  cd web
  npm run lint
  ```

These checks run automatically on every push and pull request via the CI pipeline in `.github/workflows/ci.yml` (`cargo check`, `cargo fmt`, `cargo clippy`, `cargo test`, and frontend lint).

---

## 📚 Documentation
- [Production Readiness Checklist & Runbook](./docs/production-readiness.md) — deploys, monitoring, rollback, and incident response.
- [API Usage Examples](./docs/api-examples.md) — curl and TypeScript snippets for simulate, fees, and registry endpoints.
- [Architecture & Module Ownership](./docs/ARCHITECTURE.md) — request flow, module map, deployment topology, and "where to change what".
- [Troubleshooting Guide](./docs/troubleshooting.md) — fixes for common local setup failures (Rust toolchain, wasm target, Node, RPC/CORS, Docker).

---

## 🤝 Contributing
Contributions are welcome! Please read our [**Contributing Guide**](./CONTRIBUTING.md) to learn about our development process, coding standards, and how to submit a pull request. New contributors should start with the [Architecture & Module Ownership](./docs/ARCHITECTURE.md) doc to understand the core/web/contracts boundaries.

---
### 🧪 Live Analysis
SoroScope now supports live simulation via the web dashboard. Connect your wallet, select a function, and get your **Contract Nutrition Label** instantly.

---
Built with ❤️ by **SoroLabs**. Powered by the Soroban ecosystem.