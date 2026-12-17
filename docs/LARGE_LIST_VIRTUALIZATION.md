# Large Tables and Logs: Pagination & Virtualization Limits

Issue #1598 keeps large data sets from freezing the UI by bounding the number of
rendered DOM rows.

## Transforms / logs

- `web/lib/virtualList.js` (`computeVirtualWindow`) computes a fixed-row-height
  render window (`startIndex`, `endIndex`, `paddingTop`, `paddingBottom`) with
  overscan rows on both sides.
- `web/components/InnovocationHistory.tsx` (`TelemetryLogViewer`) renders at
  most `ceil(320 / 64) + 2 * 4 = 13` rows at a time (`LOG_ROW_HEIGHT = 64`,
  `LOG_VIEWPORT_HEIGHT = 320`, `LOG_OVERSCAN = 4`). Logs load in pages of 50 via
  `IntersectionObserver`, up to `LOG_TOTAL_ENTRIES = 1000` mock entries per
  filter.
- `web/components/TransactionHistoryTable.tsx`
  - Paginated mode renders one page of `10`, `25` or `50` rows; large result
    sets stay bounded by the page size.
  - Infinite-scroll mode loads 10 more rows per sentinel hit, and once more
    than `VIRTUALIZE_AFTER = 100` rows are loaded the body is windowed inside a
    `480px` scroll container (`VIRTUAL_ROW_HEIGHT = 44`,
    `VIRTUAL_OVERSCAN = 6`), so roughly 23 rows are in the DOM regardless of
    how many are loaded. Spacer rows preserve the table height.

## Limits

- Windowing assumes a uniform row height. The table row height is an estimate
  (44px); very long wrapped content could cause minor scroll offsets.
- Only the infinite-scroll mode of the transaction table is windowed; paginated
  mode is already bounded by `PAGE_SIZE_OPTIONS`.
- Export actions (CSV/JSON) still operate on the full filtered data set by
  design; only rendering is windowed.
- Search, sorting and filtering run over the full in-memory list; for tens of
  thousands of rows prefer server-side pagination.
- Tests: `web/lib/__tests__/virtualList.test.js` covers 1000-row log windows,
  5000-row table windows and clamping.
