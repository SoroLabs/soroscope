# Contributing to SoroScope

Thank you for your interest in contributing to **SoroScope**! We are excited to have you as part of our community.

As a project in the **Stellar Wave Program**, we value collaboration, clear communication, and reliable engineering practices. Please use the guides below to get started.

## Guides

- [**Development & Setup**](./docs/development.md): Learn how to set up the monorepo and follow the project's coding standards.
- [**How to Open a Pull Request**](./docs/pull-requests.md): Follow the step-by-step workflow for submitting code.
- [**Reporting Issues**](./docs/issues.md): Report bugs or suggest new features.
- [**Contract Security Checklist**](#contract-security-checklist): Review auth, arithmetic, reentrancy-like flows, storage, events, upgrades, and tests before opening a contract PR or requesting an audit.

## Contract Security Checklist

Any pull request that adds or changes Soroban contract code must be checked against the [Contract Security Checklist](#contract-security-checklist). Use the [security review issue template](./.github/ISSUE_TEMPLATE/contract-security-review.md) when requesting a security review or audit.

At a minimum, confirm that:

- Authorization is enforced on every state-changing entry point.
- Arithmetic uses checked operations and handles overflow/underflow.
- Reentrancy-like flows (cross-contract calls, token transfers) are ordered safely.
- Storage keys, TTLs, and instance/persistent separation are intentional.
- Events are emitted for important state transitions.
- Upgrade paths preserve storage layout and access control.
- Tests cover the happy path, failure paths, and authorization boundaries.

## Mobile Viewport Checklist

To prevent horizontal overflow on mobile devices, follow these steps when changing responsive layouts:

1. Add `max-w-full overflow-x-auto` to resource data-table containers where horizontal scrolling is appropriate.
2. Wrap responsive flex grids with suitable breakpoint utility classes.
3. Test the layout at a 375px viewport width.

### Acceptance Criteria

- Inspect the site using mobile view mode in browser DevTools.
- Confirm that the page has no horizontal body scrollbar.
- Confirm that tables and other wide components remain usable on small screens.

## Fuzz Testing

SoroScope includes Cargo Fuzz targets for testing the XDR decoder and WebAssembly (WASM) parser against malformed and unexpected inputs. Fuzzing helps identify crashes and panics that ordinary unit tests may not cover.

### Prerequisites

Install the nightly Rust toolchain and `cargo-fuzz`:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz --locked
```

You may also need the native build tools required by `libfuzzer-sys`, including Clang.

### Run the Fuzz Targets Locally

From the repository root, change to the `core` directory:

```bash
cd core
```

Run the XDR decoder target:

```bash
cargo +nightly fuzz run fuzz_xdr_decoder
```

Run the WASM parser target:

```bash
cargo +nightly fuzz run fuzz_wasm_parser
```

To run each target for 60 seconds, matching the CI time limit:

```bash
cargo +nightly fuzz run fuzz_xdr_decoder -- -max_total_time=60
cargo +nightly fuzz run fuzz_wasm_parser -- -max_total_time=60
```

### Interpreting Results

Malformed input that is rejected with an ordinary parsing error is expected. A panic, crash, or sanitizer-detected fault should be treated as a failure and investigated.

Cargo Fuzz stores crash artifacts under:

```text
core/fuzz/artifacts/<target>/
```

Corpus inputs are stored under:

```text
core/fuzz/corpus/<target>/
```

If a crash reveals a bug:

1. Preserve the crashing input so the issue can be reproduced.
2. Minimize the input when possible.
3. Add a regression test for the failure.
4. Fix the underlying defect and rerun the relevant fuzz target.

Do not commit large generated corpora or crash artifacts unless they are intentionally curated as regression fixtures.

Fuzzing complements, but does not replace, the standard project checks. Run the applicable checks for your changes, for example:

```bash
cargo check -p soroscope-core
cargo clippy -p soroscope-core --all-targets --all-features -- -D warnings
cargo test -p soroscope-core
```

### CI Fuzzing

The CI workflow runs `fuzz_xdr_decoder` and `fuzz_wasm_parser` for 60 seconds each. A panic or crash detected during either campaign should fail that CI step.

## CI Structure and Caching

The CI pipeline is defined in `.github/workflows/ci.yml` and is organized into a small number of focused jobs so that heavy work is not repeated:

- **Rust checks** (`cargo fmt`, `cargo clippy`, `cargo test`) run once for the `core` crate.
- **WASM build/check** runs in a single job and its output is shared with downstream jobs (no duplicate WASM builds).
- **Web checks** (`npm ci`, lint, type-check, build) run once for the `web` package.
- **Fuzz campaigns** run `fuzz_xdr_decoder` and `fuzz_wasm_parser` for 60 seconds each.
- **Security scans** (see below) run as dedicated jobs.

Caching strategy:

- Rust builds use [`Swatinem/rust-cache`](https://github.com/Swatinem/rust-cache), keyed on `core/Cargo.lock` and the toolchain, so dependency compilation is reused across runs.
- Web builds use `actions/setup-node` with `cache: npm` and `cache-dependency-path: web/package-lock.json`, so `~/.npm` is restored between runs.
- Caches are invalidated automatically when the corresponding lockfiles change. If you see stale cache behavior, bump the cache key prefix in the workflow.

When adding a new job, prefer reusing existing build artifacts over rebuilding, and only split a job when it meaningfully shortens wall-clock time.

## Security Scanning Policy

CI runs dependency security scans for both the Rust and web ecosystems:

- **Rust:** `cargo-audit` against `core/Cargo.lock`.
- **Web:** `npm audit` against `web/package-lock.json`, plus dependency review on pull requests.

### Severity Threshold

- **Rust:** any advisory rated **medium or higher** fails the job. Low-severity advisories are reported but do not fail CI.
- **Web:** `npm audit --audit-level=high` — **high** and **critical** vulnerabilities fail the job. Moderate and lower are reported only.

### Allowlist Process

If an advisory cannot be fixed immediately (for example, no patched version exists yet), it must be allowlisted explicitly rather than silently ignored:

1. Open an issue describing the advisory, its severity, and the mitigation plan.
2. Add the advisory ID (e.g. `RUSTSEC-2024-XXXX` or the npm advisory/GHSA ID) to the allowlist file used by the workflow, with a comment linking the tracking issue and an expiry date.
3. Keep allowlist entries minimal and remove them as soon as an upgrade is available.

### Triage Steps

When a security scan fails:

1. Read the advisory details in the CI log (the job prints the full report).
2. Determine whether the vulnerable code path is reachable in SoroScope.
3. If a patched dependency version exists, update the lockfile (`cargo update -p <crate>` or `npm audit fix`) and commit it.
4. If no fix exists, follow the allowlist process above and document the mitigation.
5. Re-run the security job to confirm it passes.

## Release Process

Releases are produced by `.github/workflows/release.yml`, which is triggered by pushing a version tag of the form `vX.Y.Z`.

Steps performed by the workflow:

1. Validate that the tag matches the version in the manifests.
2. Build the `core` binaries and WASM artifacts with reproducible build flags where supported.
3. Generate a `SHA256SUMS` file covering every released artifact.
4. Publish the artifacts, checksums, and release notes.

### Verifying Artifact Checksums

After downloading the release artifacts, verify them with:

```bash
sha256sum -c SHA256SUMS
```

On macOS use `shasum -a 256 -c SHA256SUMS`. Every artifact must report `OK`; do not use artifacts that fail verification.

Release notes follow the template in the repository; summarize user-facing changes, breaking changes, and any security fixes.

## Pre-commit Hooks (Optional)

Optional [pre-commit](https://pre-commit.com/) hooks are provided in `.pre-commit-config.yaml` to catch formatting and lint issues before pushing. They are opt-in and mirror the checks run in CI.

### Installation

```bash
pip install pre-commit
pre-commit install
```

### Usage

Run the hooks against staged files (automatic on `git commit` after installation), or against the whole repository:

```bash
pre-commit run
pre-commit run --all-files
```

The hooks cover `rustfmt`, a fast `clippy` pass, and `prettier`/`eslint` for the web package. They are intentionally lightweight; full test suites still run in CI. If a hook conflicts with a CI check, prefer the CI configuration as the source of truth and open an issue.

## Questions?

Feel free to open an **Issue** or reach out to the **SoroLabs** team. Let's build the best Soroban developer tools together!
