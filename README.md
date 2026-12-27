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
# Coordinator Ethereum Listener — Deterministic Range Splitting & Safe Checkpointing

## Overview

Ethereum RPC providers enforce heterogeneous and often undocumented maximum block-range limits for `eth_getLogs` queries. Some providers limit ranges by block span (for example, 1,000, 2,000, or 10,000 blocks), others by the number of returned log entries (for example, 10,000 logs per response), and others by dynamic query execution timeouts.

Previously, when a log query failed, retrying the exact same block range caused the listener to stall indefinitely or loop against a hard provider limit. This README documents how to replace static range retries with a **deterministic range splitter** featuring bounded retries, strict error classification, explicit handling of empty successful ranges, and atomic checkpoint advancement.

---

## Table of Contents

1. [Problem Statement & Design Goals](#1-problem-statement--design-goals)
2. [Step 1: Inspect Existing Range Selection & Retry Helpers](#2-step-1-inspect-existing-range-selection--retry-helpers)
3. [Step 2: Error Classification Taxonomy](#3-step-2-error-classification-taxonomy)
4. [Step 3: Deterministic Range Splitter Architecture](#4-step-3-deterministic-range-splitter-architecture)
5. [Step 4: Safe Checkpoint Persistence Model](#5-step-4-safe-checkpoint-persistence-model)
6. [Edge Cases & Operational Behavior](#6-edge-cases--operational-behavior)
7. [Testing Strategy & Verification Matrix](#7-testing-strategy--verification-matrix)
8. [Observability & Metrics](#8-observability--metrics)
9. [Acceptance Criteria Checklist](#9-acceptance-criteria-checklist)

---

## 1. Problem Statement & Design Goals

When the Coordinator Ethereum listener polls for contract events between `fromBlock` and `toBlock`, a naive implementation sends a single `eth_getLogs` call and retries it identically on failure. Under heterogeneous RPC providers, this introduces three failure modes:

1. **Non-convergent retry loops:** A query spanning 5,000 blocks rejected for exceeding a 2,000-block limit will fail on every retry until the process crashes or operators intervene.
2. **Conflated error semantics:** Treating a range-limit rejection the same as a transient network drop (or worse, a local ABI decoding bug) leads to wasted backoff time or unnecessary splitting on non-recoverable errors.
3. **Checkpoint corruption:** Advancing the persisted block cursor prematurely—or skipping a subrange that failed—permanently drops on-chain events from the Coordinator's state.

### Design Goals

- **Deterministic forward progress:** Any rejected range that can be split is deterministically bisected (`mid = from + floor((to - from) / 2)`) into bounded subranges until it succeeds or reaches a singleton block (`from == to`).
- **Strict error separation:** Provider range limits, transient transport failures, and contract/log parsing errors follow distinct handling paths.
- **Bounded retries:** Transient transport errors use a capped retry budget with backoff; splitting does not infinitely recurse.
- **Empty range clarity:** A successful RPC response with `logs.length === 0` is a valid terminal state for that subrange and allows checkpoint advancement.
- **Zero skipped blocks:** The persisted checkpoint only advances after **every** block in a contiguous range has been fetched, parsed, and processed successfully.

---

## 2. Step 1: Inspect Existing Range Selection & Retry Helpers

Before introducing the splitter, audit the Coordinator Ethereum listener codebase to locate:

1. **Range selection logic:**
   - How `fromBlock` is read from the checkpoint store (last persisted block + 1, or configured start block).
   - How `toBlock` is capped (head block minus confirmation depth, and any static `maxBlockRange` config).
2. **RPC client and retry helpers:**
   - Where `eth_getLogs` (or library equivalents like `provider.getLogs` / `viem.getLogs`) is called.
   - How existing retry middleware wraps RPC calls (ensure the range splitter sits *outside* or *coordinates with* the transport retry helper so you do not multiply retries exponentially).
3. **Log decoding and event handler pipeline:**
   - Where raw RPC logs are parsed against the contract ABI.
   - Confirm that parsing errors throw a distinct error type rather than being swallowed or wrapped as generic RPC errors.
4. **Checkpoint persistence:**
   - Where the last processed block number is written to storage (DB, file, or KV store).
   - Verify whether checkpoint writes are currently executed per batch, per log, or per poll cycle.

---

## 3. Step 2: Error Classification Taxonomy

The listener must classify every failure into one of three mutually exclusive categories before deciding whether to split, retry, or fail fast.

| Category | Typical Causes / Signals | Required Action |
| :--- | :--- | :--- |
| **1. Range-Limit Error** (`RANGE_LIMIT`) | JSON-RPC error codes (`-32005`, `-32602` with range text), HTTP 413, provider messages matching patterns like `"query returned more than"`, `"block range is too wide"`, `"exceeds max block range"`, `"response size exceeded"`, `"limit exceeded"`. | **Split deterministically.** Do not burn transport retries on the same oversized range. If already a singleton (`from == to`), escalate as fatal/unrecoverable for that block. |
| **2. Transport / Transient Error** (`TRANSPORT`) | Network timeouts (`ETIMEDOUT`, `ECONNRESET`), HTTP `429` (rate limit), HTTP `502`/`503`/`504`, provider node temporarily out of sync. | **Retry same subrange** with bounded exponential backoff + jitter up to `maxTransportRetries`. If retries exhaust, abort the poll cycle without advancing the checkpoint. |
| **3. Parsing / Domain Error** (`PARSING`) | ABI decoding failure, unknown event signature, malformed log topic/data, schema validation error, downstream DB write failure. | **Do not split and do not blindly retry.** Fail immediately and halt checkpoint advancement so the bad log or bug is surfaced and never skipped. |

### Classification Helper (Reference Interface)

```ts
export type ListenerErrorKind = 'RANGE_LIMIT' | 'TRANSPORT' | 'PARSING' | 'UNKNOWN';

export interface ClassifiedError {
  kind: ListenerErrorKind;
  original: unknown;
  message: string;
}

const RANGE_LIMIT_PATTERNS = [
  /query returned more than/i,
  /exceeds? max(imum)? (block )?range/i,
  /block range (is )?too (wide|large)/i,
  /response size exceeded/i,
  /log response size/i,
  /too many results/i,
];

export function classifyRpcError(err: unknown): ClassifiedError {
  const message = extractMessage(err);
  const code = extractCode(err);

  if (code === -32005 || RANGE_LIMIT_PATTERNS.some((re) => re.test(message))) {
    return { kind: 'RANGE_LIMIT', original: err, message };
  }

  if (isTransientTransportError(err, code, message)) {
    return { kind: 'TRANSPORT', original: err, message };
  }

  if (isParsingError(err)) {
    return { kind: 'PARSING', original: err, message };
  }

  return { kind: 'UNKNOWN', original: err, message };
}
# Coordinator Ethereum Listener — Deterministic Range Splitting & Safe Checkpointing

## Overview

Ethereum RPC providers enforce heterogeneous and often undocumented maximum block-range limits for `eth_getLogs` queries. Some providers limit ranges by block span (for example, 1,000, 2,000, or 10,000 blocks), others by the number of returned log entries (for example, 10,000 logs per response), and others by dynamic query execution timeouts.

Previously, when a log query failed, retrying the exact same block range caused the listener to stall indefinitely or loop against a hard provider limit. This README documents how to replace static range retries with a **deterministic range splitter** featuring bounded retries, strict error classification, explicit handling of empty successful ranges, and atomic checkpoint advancement.

---

## Table of Contents

1. [Problem Statement & Design Goals](#1-problem-statement--design-goals)
2. [Step 1: Inspect Existing Range Selection & Retry Helpers](#2-step-1-inspect-existing-range-selection--retry-helpers)
3. [Step 2: Error Classification Taxonomy](#3-step-2-error-classification-taxonomy)
4. [Step 3: Deterministic Range Splitter Architecture](#4-step-3-deterministic-range-splitter-architecture)
5. [Step 4: Safe Checkpoint Persistence Model](#5-step-4-safe-checkpoint-persistence-model)
6. [Edge Cases & Operational Behavior](#6-edge-cases--operational-behavior)
7. [Testing Strategy & Verification Matrix](#7-testing-strategy--verification-matrix)
8. [Observability & Metrics](#8-observability--metrics)
9. [Acceptance Criteria Checklist](#9-acceptance-criteria-checklist)

---

## 1. Problem Statement & Design Goals

When the Coordinator Ethereum listener polls for contract events between `fromBlock` and `toBlock`, a naive implementation sends a single `eth_getLogs` call and retries it identically on failure. Under heterogeneous RPC providers, this introduces three failure modes:

1. **Non-convergent retry loops:** A query spanning 5,000 blocks rejected for exceeding a 2,000-block limit will fail on every retry until the process crashes or operators intervene.
2. **Conflated error semantics:** Treating a range-limit rejection the same as a transient network drop (or worse, a local ABI decoding bug) leads to wasted backoff time or unnecessary splitting on non-recoverable errors.
3. **Checkpoint corruption:** Advancing the persisted block cursor prematurely—or skipping a subrange that failed—permanently drops on-chain events from the Coordinator's state.

### Design Goals

- **Deterministic forward progress:** Any rejected range that can be split is deterministically bisected (`mid = from + floor((to - from) / 2)`) into bounded subranges until it succeeds or reaches a singleton block (`from == to`).
- **Strict error separation:** Provider range limits, transient transport failures, and contract/log parsing errors follow distinct handling paths.
- **Bounded retries:** Transient transport errors use a capped retry budget with backoff; splitting does not infinitely recurse.
- **Empty range clarity:** A successful RPC response with `logs.length === 0` is a valid terminal state for that subrange and allows checkpoint advancement.
- **Zero skipped blocks:** The persisted checkpoint only advances after **every** block in a contiguous range has been fetched, parsed, and processed successfully.

---

## 2. Step 1: Inspect Existing Range Selection & Retry Helpers

Before introducing the splitter, audit the Coordinator Ethereum listener codebase to locate:

1. **Range selection logic:**
   - How `fromBlock` is read from the checkpoint store (last persisted block + 1, or configured start block).
   - How `toBlock` is capped (head block minus confirmation depth, and any static `maxBlockRange` config).
2. **RPC client and retry helpers:**
   - Where `eth_getLogs` (or library equivalents like `provider.getLogs` / `viem.getLogs`) is called.
   - How existing retry middleware wraps RPC calls (ensure the range splitter sits *outside* or *coordinates with* the transport retry helper so you do not multiply retries exponentially).
3. **Log decoding and event handler pipeline:**
   - Where raw RPC logs are parsed against the contract ABI.
   - Confirm that parsing errors throw a distinct error type rather than being swallowed or wrapped as generic RPC errors.
4. **Checkpoint persistence:**
   - Where the last processed block number is written to storage (DB, file, or KV store).
   - Verify whether checkpoint writes are currently executed per batch, per log, or per poll cycle.

---

## 3. Step 2: Error Classification Taxonomy

The listener must classify every failure into one of three mutually exclusive categories before deciding whether to split, retry, or fail fast.

| Category | Typical Causes / Signals | Required Action |
| :--- | :--- | :--- |
| **1. Range-Limit Error** (`RANGE_LIMIT`) | JSON-RPC error codes (`-32005`, `-32602` with range text), HTTP 413, provider messages matching patterns like `"query returned more than"`, `"block range is too wide"`, `"exceeds max block range"`, `"response size exceeded"`, `"limit exceeded"`. | **Split deterministically.** Do not burn transport retries on the same oversized range. If already a singleton (`from == to`), escalate as fatal/unrecoverable for that block. |
| **2. Transport / Transient Error** (`TRANSPORT`) | Network timeouts (`ETIMEDOUT`, `ECONNRESET`), HTTP `429` (rate limit), HTTP `502`/`503`/`504`, provider node temporarily out of sync. | **Retry same subrange** with bounded exponential backoff + jitter up to `maxTransportRetries`. If retries exhaust, abort the poll cycle without advancing the checkpoint. |
| **3. Parsing / Domain Error** (`PARSING`) | ABI decoding failure, unknown event signature, malformed log topic/data, schema validation error, downstream DB write failure. | **Do not split and do not blindly retry.** Fail immediately and halt checkpoint advancement so the bad log or bug is surfaced and never skipped. |

### Classification Helper (Reference Interface)

```ts
export type ListenerErrorKind = 'RANGE_LIMIT' | 'TRANSPORT' | 'PARSING' | 'UNKNOWN';

export interface ClassifiedError {
  kind: ListenerErrorKind;
  original: unknown;
  message: string;
}

const RANGE_LIMIT_PATTERNS = [
  /query returned more than/i,
  /exceeds? max(imum)? (block )?range/i,
  /block range (is )?too (wide|large)/i,
  /response size exceeded/i,
  /log response size/i,
  /too many results/i,
];

export function classifyRpcError(err: unknown): ClassifiedError {
  const message = extractMessage(err);
  const code = extractCode(err);

  if (code === -32005 || RANGE_LIMIT_PATTERNS.some((re) => re.test(message))) {
    return { kind: 'RANGE_LIMIT', original: err, message };
  }

  if (isTransientTransportError(err, code, message)) {
    return { kind: 'TRANSPORT', original: err, message };
  }

  if (isParsingError(err)) {
    return { kind: 'PARSING', original: err, message };
  }

  return { kind: 'UNKNOWN', original: err, message };
}
# Coordinator Ethereum Listener — Deterministic Range Splitting & Safe Checkpointing

## Overview

Ethereum RPC providers enforce heterogeneous and often undocumented maximum block-range limits for `eth_getLogs` queries. Some providers limit ranges by block span (for example, 1,000, 2,000, or 10,000 blocks), others by the number of returned log entries (for example, 10,000 logs per response), and others by dynamic query execution timeouts.

Previously, when a log query failed, retrying the exact same block range caused the listener to stall indefinitely or loop against a hard provider limit. This README documents how to replace static range retries with a **deterministic range splitter** featuring bounded retries, strict error classification, explicit handling of empty successful ranges, and atomic checkpoint advancement.

---

## Table of Contents

1. [Problem Statement & Design Goals](#1-problem-statement--design-goals)
2. [Step 1: Inspect Existing Range Selection & Retry Helpers](#2-step-1-inspect-existing-range-selection--retry-helpers)
3. [Step 2: Error Classification Taxonomy](#3-step-2-error-classification-taxonomy)
4. [Step 3: Deterministic Range Splitter Architecture](#4-step-3-deterministic-range-splitter-architecture)
5. [Step 4: Safe Checkpoint Persistence Model](#5-step-4-safe-checkpoint-persistence-model)
6. [Edge Cases & Operational Behavior](#6-edge-cases--operational-behavior)
7. [Testing Strategy & Verification Matrix](#7-testing-strategy--verification-matrix)
8. [Observability & Metrics](#8-observability--metrics)
9. [Acceptance Criteria Checklist](#9-acceptance-criteria-checklist)

---

## 1. Problem Statement & Design Goals

When the Coordinator Ethereum listener polls for contract events between `fromBlock` and `toBlock`, a naive implementation sends a single `eth_getLogs` call and retries it identically on failure. Under heterogeneous RPC providers, this introduces three failure modes:

1. **Non-convergent retry loops:** A query spanning 5,000 blocks rejected for exceeding a 2,000-block limit will fail on every retry until the process crashes or operators intervene.
2. **Conflated error semantics:** Treating a range-limit rejection the same as a transient network drop (or worse, a local ABI decoding bug) leads to wasted backoff time or unnecessary splitting on non-recoverable errors.
3. **Checkpoint corruption:** Advancing the persisted block cursor prematurely—or skipping a subrange that failed—permanently drops on-chain events from the Coordinator's state.

### Design Goals

- **Deterministic forward progress:** Any rejected range that can be split is deterministically bisected (`mid = from + floor((to - from) / 2)`) into bounded subranges until it succeeds or reaches a singleton block (`from == to`).
- **Strict error separation:** Provider range limits, transient transport failures, and contract/log parsing errors follow distinct handling paths.
- **Bounded retries:** Transient transport errors use a capped retry budget with backoff; splitting does not infinitely recurse.
- **Empty range clarity:** A successful RPC response with `logs.length === 0` is a valid terminal state for that subrange and allows checkpoint advancement.
- **Zero skipped blocks:** The persisted checkpoint only advances after **every** block in a contiguous range has been fetched, parsed, and processed successfully.

---

## 2. Step 1: Inspect Existing Range Selection & Retry Helpers

Before introducing the splitter, audit the Coordinator Ethereum listener codebase to locate:

1. **Range selection logic:**
   - How `fromBlock` is read from the checkpoint store (last persisted block + 1, or configured start block).
   - How `toBlock` is capped (head block minus confirmation depth, and any static `maxBlockRange` config).
2. **RPC client and retry helpers:**
   - Where `eth_getLogs` (or library equivalents like `provider.getLogs` / `viem.getLogs`) is called.
   - How existing retry middleware wraps RPC calls (ensure the range splitter sits *outside* or *coordinates with* the transport retry helper so you do not multiply retries exponentially).
3. **Log decoding and event handler pipeline:**
   - Where raw RPC logs are parsed against the contract ABI.
   - Confirm that parsing errors throw a distinct error type rather than being swallowed or wrapped as generic RPC errors.
4. **Checkpoint persistence:**
   - Where the last processed block number is written to storage (DB, file, or KV store).
   - Verify whether checkpoint writes are currently executed per batch, per log, or per poll cycle.

---

## 3. Step 2: Error Classification Taxonomy

The listener must classify every failure into one of three mutually exclusive categories before deciding whether to split, retry, or fail fast.

| Category | Typical Causes / Signals | Required Action |
| :--- | :--- | :--- |
| **1. Range-Limit Error** (`RANGE_LIMIT`) | JSON-RPC error codes (`-32005`, `-32602` with range text), HTTP 413, provider messages matching patterns like `"query returned more than"`, `"block range is too wide"`, `"exceeds max block range"`, `"response size exceeded"`, `"limit exceeded"`. | **Split deterministically.** Do not burn transport retries on the same oversized range. If already a singleton (`from == to`), escalate as fatal/unrecoverable for that block. |
| **2. Transport / Transient Error** (`TRANSPORT`) | Network timeouts (`ETIMEDOUT`, `ECONNRESET`), HTTP `429` (rate limit), HTTP `502`/`503`/`504`, provider node temporarily out of sync. | **Retry same subrange** with bounded exponential backoff + jitter up to `maxTransportRetries`. If retries exhaust, abort the poll cycle without advancing the checkpoint. |
| **3. Parsing / Domain Error** (`PARSING`) | ABI decoding failure, unknown event signature, malformed log topic/data, schema validation error, downstream DB write failure. | **Do not split and do not blindly retry.** Fail immediately and halt checkpoint advancement so the bad log or bug is surfaced and never skipped. |

### Classification Helper (Reference Interface)

```ts
export type ListenerErrorKind = 'RANGE_LIMIT' | 'TRANSPORT' | 'PARSING' | 'UNKNOWN';

export interface ClassifiedError {
  kind: ListenerErrorKind;
  original: unknown;
  message: string;
}

const RANGE_LIMIT_PATTERNS = [
  /query returned more than/i,
  /exceeds? max(imum)? (block )?range/i,
  /block range (is )?too (wide|large)/i,
  /response size exceeded/i,
  /log response size/i,
  /too many results/i,
];

export function classifyRpcError(err: unknown): ClassifiedError {
  const message = extractMessage(err);
  const code = extractCode(err);

  if (code === -32005 || RANGE_LIMIT_PATTERNS.some((re) => re.test(message))) {
    return { kind: 'RANGE_LIMIT', original: err, message };
  }

  if (isTransientTransportError(err, code, message)) {
    return { kind: 'TRANSPORT', original: err, message };
  }

  if (isParsingError(err)) {
    return { kind: 'PARSING', original: err, message };
  }

  return { kind: 'UNKNOWN', original: err, message };
}
# Coordinator Ethereum Listener — Deterministic Range Splitting & Safe Checkpointing

## Overview

Ethereum RPC providers enforce heterogeneous and often undocumented maximum block-range limits for `eth_getLogs` queries. Some providers limit ranges by block span (for example, 1,000, 2,000, or 10,000 blocks), others by the number of returned log entries (for example, 10,000 logs per response), and others by dynamic query execution timeouts.

Previously, when a log query failed, retrying the exact same block range caused the listener to stall indefinitely or loop against a hard provider limit. This README documents how to replace static range retries with a **deterministic range splitter** featuring bounded retries, strict error classification, explicit handling of empty successful ranges, and atomic checkpoint advancement.

---

## Table of Contents

1. [Problem Statement & Design Goals](#1-problem-statement--design-goals)
2. [Step 1: Inspect Existing Range Selection & Retry Helpers](#2-step-1-inspect-existing-range-selection--retry-helpers)
3. [Step 2: Error Classification Taxonomy](#3-step-2-error-classification-taxonomy)
4. [Step 3: Deterministic Range Splitter Architecture](#4-step-3-deterministic-range-splitter-architecture)
5. [Step 4: Safe Checkpoint Persistence Model](#5-step-4-safe-checkpoint-persistence-model)
6. [Edge Cases & Operational Behavior](#6-edge-cases--operational-behavior)
7. [Testing Strategy & Verification Matrix](#7-testing-strategy--verification-matrix)
8. [Observability & Metrics](#8-observability--metrics)
9. [Acceptance Criteria Checklist](#9-acceptance-criteria-checklist)

---

## 1. Problem Statement & Design Goals

When the Coordinator Ethereum listener polls for contract events between `fromBlock` and `toBlock`, a naive implementation sends a single `eth_getLogs` call and retries it identically on failure. Under heterogeneous RPC providers, this introduces three failure modes:

1. **Non-convergent retry loops:** A query spanning 5,000 blocks rejected for exceeding a 2,000-block limit will fail on every retry until the process crashes or operators intervene.
2. **Conflated error semantics:** Treating a range-limit rejection the same as a transient network drop (or worse, a local ABI decoding bug) leads to wasted backoff time or unnecessary splitting on non-recoverable errors.
3. **Checkpoint corruption:** Advancing the persisted block cursor prematurely—or skipping a subrange that failed—permanently drops on-chain events from the Coordinator's state.

### Design Goals

- **Deterministic forward progress:** Any rejected range that can be split is deterministically bisected (`mid = from + floor((to - from) / 2)`) into bounded subranges until it succeeds or reaches a singleton block (`from == to`).
- **Strict error separation:** Provider range limits, transient transport failures, and contract/log parsing errors follow distinct handling paths.
- **Bounded retries:** Transient transport errors use a capped retry budget with backoff; splitting does not infinitely recurse.
- **Empty range clarity:** A successful RPC response with `logs.length === 0` is a valid terminal state for that subrange and allows checkpoint advancement.
- **Zero skipped blocks:** The persisted checkpoint only advances after **every** block in a contiguous range has been fetched, parsed, and processed successfully.

---

## 2. Step 1: Inspect Existing Range Selection & Retry Helpers

Before introducing the splitter, audit the Coordinator Ethereum listener codebase to locate:

1. **Range selection logic:**
   - How `fromBlock` is read from the checkpoint store (last persisted block + 1, or configured start block).
   - How `toBlock` is capped (head block minus confirmation depth, and any static `maxBlockRange` config).
2. **RPC client and retry helpers:**
   - Where `eth_getLogs` (or library equivalents like `provider.getLogs` / `viem.getLogs`) is called.
   - How existing retry middleware wraps RPC calls (ensure the range splitter sits *outside* or *coordinates with* the transport retry helper so you do not multiply retries exponentially).
3. **Log decoding and event handler pipeline:**
   - Where raw RPC logs are parsed against the contract ABI.
   - Confirm that parsing errors throw a distinct error type rather than being swallowed or wrapped as generic RPC errors.
4. **Checkpoint persistence:**
   - Where the last processed block number is written to storage (DB, file, or KV store).
   - Verify whether checkpoint writes are currently executed per batch, per log, or per poll cycle.

---

## 3. Step 2: Error Classification Taxonomy

The listener must classify every failure into one of three mutually exclusive categories before deciding whether to split, retry, or fail fast.

| Category | Typical Causes / Signals | Required Action |
| :--- | :--- | :--- |
| **1. Range-Limit Error** (`RANGE_LIMIT`) | JSON-RPC error codes (`-32005`, `-32602` with range text), HTTP 413, provider messages matching patterns like `"query returned more than"`, `"block range is too wide"`, `"exceeds max block range"`, `"response size exceeded"`, `"limit exceeded"`. | **Split deterministically.** Do not burn transport retries on the same oversized range. If already a singleton (`from == to`), escalate as fatal/unrecoverable for that block. |
| **2. Transport / Transient Error** (`TRANSPORT`) | Network timeouts (`ETIMEDOUT`, `ECONNRESET`), HTTP `429` (rate limit), HTTP `502`/`503`/`504`, provider node temporarily out of sync. | **Retry same subrange** with bounded exponential backoff + jitter up to `maxTransportRetries`. If retries exhaust, abort the poll cycle without advancing the checkpoint. |
| **3. Parsing / Domain Error** (`PARSING`) | ABI decoding failure, unknown event signature, malformed log topic/data, schema validation error, downstream DB write failure. | **Do not split and do not blindly retry.** Fail immediately and halt checkpoint advancement so the bad log or bug is surfaced and never skipped. |

### Classification Helper (Reference Interface)

```ts
export type ListenerErrorKind = 'RANGE_LIMIT' | 'TRANSPORT' | 'PARSING' | 'UNKNOWN';

export interface ClassifiedError {
  kind: ListenerErrorKind;
  original: unknown;
  message: string;
}

const RANGE_LIMIT_PATTERNS = [
  /query returned more than/i,
  /exceeds? max(imum)? (block )?range/i,
  /block range (is )?too (wide|large)/i,
  /response size exceeded/i,
  /log response size/i,
  /too many results/i,
];

export function classifyRpcError(err: unknown): ClassifiedError {
  const message = extractMessage(err);
  const code = extractCode(err);

  if (code === -32005 || RANGE_LIMIT_PATTERNS.some((re) => re.test(message))) {
    return { kind: 'RANGE_LIMIT', original: err, message };
  }

  if (isTransientTransportError(err, code, message)) {
    return { kind: 'TRANSPORT', original: err, message };
  }

  if (isParsingError(err)) {
    return { kind: 'PARSING', original: err, message };
  }

  return { kind: 'UNKNOWN', original: err, message };
}
