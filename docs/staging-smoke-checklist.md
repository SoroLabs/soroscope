# Staging & Production Smoke Test Checklist

## Usage

Run the automated smoke test script against a deployed environment without embedding secrets:

```bash
SOROSCOPE_BASE_URL="https://staging.soroscope.example.com" ./scripts/smoke-test.sh
```

The script exits with a non-zero status code if any endpoint fails to return `HTTP 200` within `SOROSCOPE_SMOKE_TIMEOUT` seconds (default `10`).

## Endpoints Verified

1. `GET /healthz` — Confirms the process is alive and serving HTTP traffic (`200`).
2. `GET /readyz` — Confirms downstream dependencies and readiness gates are healthy (`200`).
3. `GET /api/v1/fees/quote` — Confirms core API routing and fee quote handler respond (`200`).

## Rollback Criteria

Trigger an immediate rollback to the previous release if any of the following occur:
- `/healthz` or `/readyz` returns non-200 for more than 2 consecutive checks after deployment.
- Key API endpoints return `5xx` errors or time out beyond `SOROSCOPE_SMOKE_TIMEOUT`.
- Error rates or p99 latency spike above baseline in post-deploy monitoring.