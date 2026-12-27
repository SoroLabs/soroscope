# Licensing & Third-Party Notices

## Project License

SoroScope is licensed under the **MIT License** (see [`LICENSE`](../LICENSE)), matching the MIT badge in `README.md`.

## Contribution Licensing

By submitting a pull request or other contribution to this repository, contributors agree that their contributions are licensed under the same MIT License that covers the project.

## Third-Party Dependency Review

- **Rust workspace (`/core`, `/contracts`)**: Dependencies are managed via `Cargo.toml` and `Cargo.lock`. Permissive licenses (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC) are standard across the Soroban/Rust ecosystem. Run `cargo metadata` or `cargo deny check licenses` when auditing before releases.
- **Web dashboard (`/web`)**: Dependencies are managed via `web/package.json` and lockfiles. Run `npm ls` or a license-checker tool before packaging production builds to confirm no unexpected copyleft or incompatible licenses are introduced.