# Timelocked Escrow Contract

A token escrow that locks funds until a ledger-based timelock expires. Release
to the beneficiary needs a 3-of-5 guardian quorum; funds can be recovered by
the depositor with a separate guardian quorum after expiry, cancelled (with a
configurable protocol fee) before release, or released by an admin after a
72-hour emergency delay.

## Purpose
- Timelocked, guardian-approved escrow for token transfers.
- Benchmark contract for storage-heavy / multi-step flows in SoroScope
  (`soroban-timelocked-escrow`).

## Methods
| Method | Auth | Description |
|---|---|---|
| `initialize(depositor, beneficiary, token, guardians, lock_ledgers, cancellation_fee_bps, protocol_vault, admin)` | none (one-shot) | Configures the escrow; unlock ledger = current + `lock_ledgers`. |
| `create_escrow(..., unlock_ledger, ...)` | none (one-shot) | Same as `initialize` with an absolute unlock ledger; admin defaults to the depositor. |
| `deposit(amount)` | depositor | Transfers the escrowed tokens once. |
| `approve(guardian)` / `approve_recovery(guardian)` | guardian | Records release / recovery approval in a bitmap; returns approval count. |
| `release()` | permissionless | Pays the beneficiary once unlocked and 3 guardians have approved. |
| `recover()` | permissionless | Returns funds to the depositor once unlocked and 3 guardians approved recovery. |
| `extend_timelock(new_unlock_ledger)` | depositor | Extends (never shortens) the lock. |
| `cancel()` | depositor | Reclaims funds; fee goes to `protocol_vault`. Blocked after expiry if any release approval exists. |
| `mutual_cancel()` | depositor + beneficiary | Both parties cancel and refund the depositor (fee still applies). |
| `rotate_guardians(new_guardians, approving_guardians)` | 3 current guardians | Replaces the guardian set and bumps the approval epoch. |
| `vote_release()` / `execute_release()` | admin | Emergency release when the beneficiary key is lost; execution requires `ADMIN_RELEASE_DELAY_LEDGERS`. |
| getters (`get_config`, `get_guardians`, `get_approval_bitmap`, `get_approval_count`, `get_recovery_approval_count`, `is_releasable`, `get_admin`, `get_admin_release_vote`) | none | View helpers. |

## Auth
- Depositor: `deposit`, `extend_timelock`, `cancel`; also signs `mutual_cancel`.
- Beneficiary: signs `mutual_cancel`.
- Guardians: sign `approve`, `approve_recovery`; 3 distinct guardians sign
  `rotate_guardians`.
- Admin: `vote_release`, `execute_release`.
- `release` and `recover` are permissionless triggers once quorum and the
  timelock are satisfied.

## Storage
- Instance: `Config` (`EscrowConfig`), `Guardians` (exactly 5 unique
  addresses), `Approvals`, `RecoveryApprovals` (5-bit bitmaps),
  `ApprovalEpoch`, `Admin`, `AdminReleaseVote`. Instance TTL is extended on
  every state change.

## Events
| Topic | Payload | When |
|---|---|---|
| `deposit` | `DepositEvent` | Escrow funded. |
| `approval` / `recovery_approval` | `ApprovalEvent` | Guardian approval recorded. |
| `release` | `ReleaseEvent` | Funds paid to beneficiary. |
| `cancel` / `mutual_cancel` | `CancelEvent` / `MutualCancelEvent` | Escrow cancelled. |
| `guardian_rotation` | `GuardianRotationEvent` | Guardian set replaced. |
| `admin_vote_release` / `admin_execute_release` | `AdminReleaseVoteEvent` / `AdminReleaseEvent` | Emergency release flow. |
| `status_change` | `StatusChangeEvent` | Any `EscrowStatus` transition. |

## Tests
```bash
cargo test --locked -p soroban-timelocked-escrow
```
Tests live in `src/test.rs` (lifecycle, quorum, recovery, cancellation,
rotation and admin release flows).

## Example Invocation
```bash
stellar contract invoke --id <CONTRACT_ID> --source <GUARDIAN> --network testnet -- \
  approve --guardian <GUARDIAN_ADDRESS>
```

## Security Assumptions
- Constants: `MIN_LOCK_LEDGERS = 100`, `REQUIRED_GUARDIANS = 5`,
  `REQUIRED_APPROVALS = 3`, `ADMIN_RELEASE_DELAY_LEDGERS = 51_840` (~72h).
- Duplicate guardians are rejected and an approval cannot be counted twice
  (bitmap per guardian).
- `cancellation_fee_bps` is capped at `10_000`.
- The admin is trusted for the emergency-release flow; the 72-hour delay gives
  users time to observe a vote before execution.
