# Web E2E tests (Playwright)

Smoke coverage for the core SoroScope journey lives in `smoke.spec.ts`:

1. Load the dashboard, upload a `.wasm` contract, run the simulation and assert the
   result panels (Nutrition Facts, CPU/RAM meters, Resource Execution Analytics,
   Network Fee Estimation).
2. Pick a contract function, click **Simulate** and assert the `/analyze` request
   and the same result panels.

## Running locally

```bash
cd web
npm ci
npx playwright install chromium
# Full e2e suite (accessibility specs excluded, same as CI)
npm run e2e
# Smoke test only
npx playwright test e2e/smoke.spec.ts
```

## Determinism

All specs stub the Rust simulation engine with `mockBackend()` from
`support/mockBackend.ts`, so no backend is required and `/analyze`,
`/analyze/wasm` and `/analyze/gas-golfing` always return the same fixture.

## Failure artifacts

`playwright.config.ts` captures a trace on the first retry (`trace: 'on-first-retry'`)
and a screenshot for every failure (`screenshot: 'only-on-failure'`). CI also
uploads the HTML report from `web/playwright-report` on every run.

CI runs the suite in the `e2e` job in `.github/workflows/ci.yml` after installing
Chromium.
