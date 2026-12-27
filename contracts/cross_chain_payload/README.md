# Cross-Chain Payload Contract

Canonical cross-chain payload format plus a replay-protection contract. The
library parses and validates the wire format from
`docs/CROSS_CHAIN_VERIFIER_STANDARD.md`, and the contract records payload IDs in
temporary storage so the same payload cannot be processed twice. Merkle-proof
message verification lives in the sibling `cross_chain_verifier` contract.

## Purpose
- Shared payload encoding, signature and validation types for bridge
  integrations.
- On-chain replay protection for processed cross-chain payloads
  (`cross-chain-payload`).

## Methods
| Method | Auth | Description |
|---|---|---|
| `record_payload(payload_id)` | none | Records a payload id in temporary storage; rejects duplicates with `ReplayAttack`. |
| `is_payload_replayed(payload_id)` | none | Returns whether the id is already recorded. |
| `process_payload(payload)` | none | Records `payload.payload_id` and returns `true`; fails on replay. |
| `get_replay_ttl()` | none | Returns `REPLAY_PROTECTION_TTL_LEDGERS` (17,280 ledgers ≈ 24h). |

Library exports: `parse_payload` (canonical binary decoding, max
`MAX_PAYLOAD_SIZE = 10 KiB`), `CrossChainPayload`, `PayloadSignature`,
`SignatureScheme` (`Ed25519`, `Secp256k1`, `BLS12381`, `ECDSA`, `MultiSig`),
`ChainInfo`, `BridgeEndpoint`, `CrossChainError`.

## Auth
- The contract methods are permissionless: replay protection is enforced by
  the payload id itself, not by a caller allowlist. Any integration that
  forwards value must still authenticate its own sender before calling
  `process_payload`.

## Storage
- Temporary storage: one entry per `payload_id: BytesN<32>` (`true`), TTL
  extended to `REPLAY_PROTECTION_TTL_LEDGERS` (minimum 17,280 ledgers).

## Events
- None. Replay protection is observable through `is_payload_replayed` and the
  returned `CrossChainError::ReplayAttack`.

## Tests
```bash
cargo test --locked -p cross-chain-payload
```
Tests live in `src/test.rs` (payload parsing, signature schemes, errors and
replay protection).

## Example Invocation
```bash
stellar contract invoke --id <CONTRACT_ID> --source <RELAYER> --network testnet -- \
  is_payload_replayed --payload_id <32_BYTE_HEX_ID>
```

## Security Assumptions
- Replay protection covers only the 24-hour temporary-storage window; callers
  must not accept payloads older than `get_replay_ttl` ledgers without
  additional checks.
- `parse_payload` rejects version ≠ 1, zero nonces (`InvalidNonce`), zero
  chain IDs, empty sender/recipient, trailing bytes and oversized input.
- Signature helpers expose the `SignatureScheme` / `PayloadSignature` /
  `SignatureCollection` types and validation context; cryptographic
  verification against a validator set is enforced by `cross_chain_verifier`
  and off-chain verifiers.
