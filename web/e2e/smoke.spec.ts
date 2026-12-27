import { test, expect, type Page } from '@playwright/test';
import { MINIMAL_WASM, mockBackend } from './support/mockBackend';

// Default contract ID from `context/NetworkContext.tsx` in testnet mode.
const TESTNET_CONTRACT_ID = 'CAEZJVJ4N7P7GRUVD5NG5LYYH23AQHJUKQEUHW54LR5PGQX3V7FXD7Q';

/** Selects a contract function that takes no inputs so Simulate can be clicked directly. */
async function selectNoArgFunction(page: Page) {
  await page.getByRole('button', { name: /^symbol/ }).first().click();
  await expect(page.getByRole('heading', { name: 'symbol', level: 2 })).toBeVisible();
}

async function expectResultPanels(page: Page) {
  await expect(page.getByRole('heading', { name: 'Nutrition Facts' })).toBeVisible();
  await expect(page.getByRole('meter', { name: /^CPU Instructions:/ })).toBeVisible();
  await expect(page.getByRole('meter', { name: /^Memory \(RAM\):/ })).toBeVisible();
  await expect(
    page.getByRole('heading', { name: 'Resource Execution Analytics' }),
  ).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Network Fee Estimation' })).toBeVisible();
}

test.describe('core simulation smoke', () => {
  test('loads the app, uploads a contract and renders the result panels', async ({ page }) => {
    const backend = await mockBackend(page);
    await page.goto('/');

    await expect(page.getByRole('heading', { name: 'Simulation Report' })).toBeVisible();
    await expect(page.getByText('Run an analysis to see results')).toBeVisible();

    await page.setInputFiles('input[type="file"]', {
      name: 'smoke.wasm',
      mimeType: 'application/wasm',
      buffer: MINIMAL_WASM,
    });

    await expectResultPanels(page);
    expect(backend.wasmRequests.length).toBeGreaterThan(0);
    expect(backend.analyzeRequests.length).toBeGreaterThan(0);
  });

  test('chooses a contract function, runs the simulation and shows the result', async ({
    page,
  }) => {
    const backend = await mockBackend(page);
    await page.goto('/');

    await selectNoArgFunction(page);
    await page.getByRole('button', { name: 'Simulate', exact: true }).click();

    await expectResultPanels(page);
    await expect(
      page.getByRole('button', { name: 'Clear current analysis' }),
    ).toBeVisible();
    expect(backend.analyzeRequests).toHaveLength(1);
    expect(backend.analyzeRequests[0]).toMatchObject({
      contract_id: TESTNET_CONTRACT_ID,
      function_name: 'symbol',
    });
  });
});
