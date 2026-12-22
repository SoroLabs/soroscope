# Frontend Observability

The web dashboard can report Web Vitals and client-side errors to an ingestion endpoint. Observability is **opt-in** and disabled by default.

## Enabling

Set both variables in `web/.env.local` or in the deployment environment:

| Variable | Description |
| --- | --- |
| `NEXT_PUBLIC_OBSERVABILITY_ENABLED` | Set to `true` to enable Web Vitals and error reporting. Any other value (or unset) leaves it disabled. |
| `NEXT_PUBLIC_OBSERVABILITY_URL` | Optional ingestion endpoint (`POST` JSON). When unset, events are logged to the browser console so you can verify the wiring locally. |

`NEXT_PUBLIC_APP_VERSION` is attached to every event (`dev` when unset).

## What is collected

- **Web Vitals** — `LCP`, `CLS`, `FCP`, `TTFB`, and `INP` with value, unit, and `good` / `needs-improvement` / `poor` rating. Collected with `PerformanceObserver` (where supported) plus Navigation Timing.
- **Client errors** — `window.onerror` and `unhandledrejection` events with error name, message, a truncated stack trace, and source URL/line/column when available.

Each payload is an object with `type` (`web_vital` or `client_error`), `app_version`, and `timestamp`.

## Redaction

All events pass through `redactObservabilityData` in `web/lib/observability.js` before being sent or logged:

- Object keys matching `token`, `authorization`, `password`, `secret`, `cookie`, `api_key`, `session`, `email`, `private_key`, `seed` are replaced with `[REDACTED]`.
- `Bearer <token>` fragments, `token=`/`api_key=` query parameters, and email addresses inside strings (messages, stacks, URLs) are redacted.

## Lifecycle

`initObservability` is called once from `web/pages/_app.tsx` in a `useEffect`; its return value disconnects all `PerformanceObserver` instances and removes event listeners on unmount. When `NEXT_PUBLIC_OBSERVABILITY_ENABLED` is not `true`, `initObservability` returns a no-op cleanup and registers nothing.
