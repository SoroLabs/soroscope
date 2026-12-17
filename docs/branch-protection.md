# Branch Protection and Required Status Checks

This document describes the recommended branch protection settings and required status checks for the `main` branch, along with stable workflow job names, review guidance, and a maintainer checklist.

## Required Status Checks

The following checks should be marked as **required** for merging into `main`. All check names are derived from the `name:` fields of the corresponding GitHub Actions jobs and must remain stable to avoid breaking branch protection rules.

These jobs run in [SoroScope CI](../.github/workflows/ci.yml). Select the names shown by GitHub after the workflow runs on a pull request.

| Check name | Purpose |
| --- | --- |
| `Build WASM` | Build and optimize the liquidity pool contract for WASM |
| `Security Scan` | Audit Rust and web dependencies |
| `Cargo Check` | Check all Rust targets |
| `Rustfmt` | Check Rust formatting |
| `Clippy` | Lint all targets and features |
| `Test` | Run the Rust test suite |
| `Fuzz Smoke Test` | Exercise the XDR decoder and WASM parser |
| `Frontend Check` | Lint and test the frontend |
| `E.E. Tests` | Run browser tests |

## Branch Protection Settings for `main`

Configure the following in **Settings → Branches → Branch protection rules** for `main`:

- **Require a pull request before merging**
  - Require approvals: **1** (minimum)
  - Dismiss stale pull request approvals when new commits are pushed: **enabled**
  - Require review from Code Owners: **enabled**
  - Require approval of the most recent reviewable push: **enabled**
- **Require status checks to pass before merging**
  - Require branches to be up to date before merging: **enabled**
  - Select all checks listed in [Required Status Checks](#required-status-checks).
- **Require conversation resolution before merging**: **enabled**
- **Require linear history**: **enabled** (recommended)
- **Require signed commits**: **recommended** (optional, per team policy)
- **Do not allow bypassing the above settings**: **enabled** (applies to administrators as well)
- **Restrict who can push to matching branches**: limit to maintainers / release automation
- **Allow force pushes**: **disabled**
- **Allow deletions**: **disabled**

## Stable Workflow Job Names

To keep required checks reliable:

1. Each required job must have an explicit, stable `name:` in its workflow file.
2. Keep the display names in the table above consistent with the workflow.
3. Renaming a required job is a **breaking change** for branch protection — update this document and the branch protection rules in the same PR.
4. Avoid matrix-generated job names as required checks unless the matrix is fixed, since dynamic names can cause checks to appear/disappear.

## CODEOWNERS and Review Guidance

- A `CODEOWNERS` file at `.github/CODEOWNERS` maps paths to owning teams so that reviews are automatically requested.
- Suggested ownership layout:

```text
# Default owners
*                       @<org>/maintainers

# Core Rust code
/core/                  @<org>/core-team
/crates/                @<org>/core-team

# Web frontend
/web/                   @<org>/web-team

# Smart contracts
/contracts/             @<org>/contracts-team

# CI and workflows
/.github/               @<org>/maintainers
/docs/                  @<org>/maintainers
```

- At least one approval from a code owner is required for changes touching owned paths.
- Changes to `.github/workflows/` and branch protection configuration require maintainer review.

## Maintainer Checklist

Use this checklist when reviewing or merging PRs into `main`:

- [ ] All checks in the required status checks table are green.
- [ ] Branch is up to date with `main`.
- [ ] At least one approving review from a code owner (where applicable).
- [ ] All review conversations are resolved.
- [ ] PR description clearly explains the change and links related issues.
- [ ] No force-push or deletion of protected branches.
- [ ] If workflow job names or required checks changed, branch protection rules and this document are updated together.
- [ ] Release/versioning impact considered (if applicable).

### Periodic Maintenance

- [ ] Review required checks quarterly to ensure they still match active workflows.
- [ ] Verify `CODEOWNERS` paths and teams are current.
- [ ] Confirm branch protection settings have not been weakened.