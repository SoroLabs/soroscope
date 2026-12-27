# Frontend Environment Configuration

The SoroScope web dashboard is configured through `NEXT_PUBLIC_*` variables. Copy `web/.env.example` to `web/.env.local` for local development.

## Validation

`web/lib/env.js` validates the public env at Next.js config load (`web/next.config.js`):

- **Production builds** (`NODE_ENV=production`) fail with a clear message when `NEXT_PUBLIC_API_URL` is missing or any configured URL variable is not a valid `http(s)` URL.
- **Local development** allows `NEXT_PUBLIC_API_URL` to be unset and falls back to `http://localhost:8080` (a warning is recorded).
- When `NEXT_PUBLIC_OBSERVABILITY_ENABLED=true` without `NEXT_PUBLIC_OBSERVABILITY_URL`, a warning notes that metrics go to the console only.

Errors are thrown as:

```
Invalid frontend environment configuration:
  - NEXT_PUBLIC_API_URL is required for production builds. ...
See docs/ENVIRONMENT.md and web/.env.example.
```

## Variables

| Variable | Required | Description |
| --- | --- | --- |
| `NEXT_PUBLIC_API_URL` | Production | Base URL of the analyzer backend. Local default: `http://localhost:8080`. |
| `NEXT_PUBLIC_API_URL_MAINNET` / `_TESTNET` / `_FUTURENET` / `_LOCALHOST` | No | Per-network analyzer URLs; unset networks use `NEXT_PUBLIC_API_URL`. |
| `NEXT_PUBLIC_APP_VERSION` | No | App version tag included in anonymous telemetry (default `dev`). |
| `NEXT_PUBLIC_PRICE_FEED_URL` | No | Price feed base URL for the balance card. |
| `NEXT_PUBLIC_TELEMETRY_URL` | No | Anonymous opt-in telemetry ingestion endpoint. |
| `NEXT_PUBLIC_SHARE_BASE_URL` | No | Base URL for shared simulation links. |
| `NEXT_PUBLIC_STELLAR_EXPLORER_URL` | No | Explorer base URL (default `https://stellar.expert/explorer/testnet`). |
| `NEXT_PUBLIC_OBSERVABILITY_ENABLED` | No | Set to `true` to enable web vitals + client error reporting (default `false`). |
| `NEXT_PUBLIC_OBSERVABILITY_URL` | No | Ingestion endpoint for observability events; when unset, events are logged to the console. |

## CI and deployment

- `.github/workflows/ci.yml` passes `NEXT_PUBLIC_API_URL=http://localhost:8080` to the `frontend` and `e2e` jobs (matches the Playwright mock backend).
- `.github/workflows/deploy-frontend.yml` passes `NEXT_PUBLIC_API_URL` from the `NEXT_PUBLIC_API_URL` repository secret during `npm run build`, falling back to `http://localhost:8080` when the secret is unset. Configure the secret with your deployed analyzer URL for production.
- Optional variables only need to be added to the workflow/secret store if you use them; validation only checks variables that are present.
