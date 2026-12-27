# Dependency Update Policy

Automated dependency updates are managed via .github/dependabot.yml on a **weekly** cadence for Cargo (/core), npm (/web), and GitHub Actions (/).

- Minor and patch updates are grouped to reduce PR noise.
- All dependency PRs must pass required CI checks before merging.