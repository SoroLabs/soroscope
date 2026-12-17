# API Contract Alignment

## Workflow
1. `core/src/openapi.rs` defines the canonical OpenAPI schema for the Soroscope backend.
2. `web/lib/api/` consumes generated TypeScript types derived from the OpenAPI schema.
3. Run `scripts/check-api-contract.sh` in CI to detect schema/type drift before merge.