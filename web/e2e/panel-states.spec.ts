import { test, expect } from '@playwright/test';
import { MINIMAL_WASM, mockBackend } from './support/mockBackend';

/**
 * Visual smoke tests for panel loading / empty states (#1586).
 */
test.describe('dashboard panel states', () => {
  test('the explorer shows an empty state with its actions before any run', async ({ page }) => {
    await mockBackend(page);
    await page.goto('/');

    const empty = page.getByTestId('panel-empty-state');
    await expect(empty).toBeVisible();
    await expect(empty.getByRole('button', { name: 'Run simulation' })).toBeVisible();
    await expect(empty.getByRole('button', { name: 'Upload WASM' })).toBeVisible();
  });

  test('the results panel keeps its height between empty and loaded states', async ({ page }) => {
    await mockBackend(page);
    await page.goto('/');

    const panel = page.getByTestId('panel-empty-state').locator('xpath=ancestor::div[contains(@style,"min-height")][1]');
    const before = await panel.boundingBox();

    await page.setInputFiles('input[type="file"]', {
      name: 'contract.wasm',
      mimeType: 'application/wasm',
      buffer: MINIMAL_WASM,
    });
    await expect(page.getByRole('heading', { name: 'Nutrition Facts' })).toBeVisible();

    const after = await panel.boundingBox();
    expect(before).not.toBeNull();
    expect(after).not.toBeNull();
    // The panel may grow to fit results but never collapses below its reserved height.
    expect(after!.height).toBeGreaterThanOrEqual(before!.height - 1);
  });
});
