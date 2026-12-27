'use strict';

/**
 * Fixed-row-height windowing helper for large lists and logs (#1598).
 * Returns the slice of indices to render plus the pixel height of the
 * off-screen spacers above and below it.
 */
function computeVirtualWindow({
  total,
  scrollTop = 0,
  viewportHeight,
  rowHeight,
  overscan = 4,
} = {}) {
  const count = Number.isFinite(total) ? Math.max(0, Math.floor(total)) : 0;
  const rows = Math.max(1, Number(rowHeight) || 1);
  const viewport = Math.max(0, Number(viewportHeight) || 0);
  const extra = Math.max(0, Math.floor(Number(overscan) || 0));
  const top = Math.max(0, Number(scrollTop) || 0);

  if (count === 0) {
    return { startIndex: 0, endIndex: 0, paddingTop: 0, paddingBottom: 0 };
  }

  const firstVisible = Math.floor(top / rows);
  const visibleCount = Math.ceil(viewport / rows);
  const startIndex = Math.max(0, Math.min(count, firstVisible) - extra);
  const endIndex = Math.min(count, firstVisible + Math.max(1, visibleCount) + extra);

  return {
    startIndex,
    endIndex,
    paddingTop: startIndex * rows,
    paddingBottom: (count - endIndex) * rows,
  };
}

module.exports = { computeVirtualWindow };
