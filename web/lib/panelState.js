/**
 * Loading / empty / error / ready resolution shared by the dashboard panels
 * (#1586), plus the copy each panel shows when it has nothing to display.
 *
 * Pure and DOM-free so the rules can be unit tested directly.
 */

/**
 * Decide which state a panel is in. Loading wins over everything so a panel
 * never flashes stale content or an error while a new request is running;
 * an error wins over empty so failures are never hidden behind "no data".
 *
 * @param {{ loading?: boolean, error?: unknown, isEmpty?: boolean }} input
 * @returns {'loading' | 'error' | 'empty' | 'ready'}
 */
function resolvePanelState(input = {}) {
  if (input.loading) return 'loading';
  if (input.error !== undefined && input.error !== null && input.error !== false && input.error !== '') {
    return 'error';
  }
  if (input.isEmpty) return 'empty';
  return 'ready';
}

/** Human-readable message for an error of unknown shape. */
function panelErrorMessage(error, fallback = 'Something went wrong.') {
  if (typeof error === 'string' && error.trim() !== '') return error;
  if (error && typeof error === 'object' && typeof error.message === 'string' && error.message.trim() !== '') {
    return error.message;
  }
  return fallback;
}

/**
 * Empty-state copy per panel. `actions` name the workflow that fills the
 * panel; pages map each action id to a handler.
 */
const PANEL_EMPTY_STATES = Object.freeze({
  explorer: Object.freeze({
    title: 'No simulation yet',
    description: 'Pick a contract function and run a simulation, or upload a WASM file to analyze it.',
    actions: Object.freeze([
      Object.freeze({ id: 'run-simulation', label: 'Run simulation' }),
      Object.freeze({ id: 'upload-wasm', label: 'Upload WASM' }),
    ]),
  }),
  gasGolfing: Object.freeze({
    title: 'No gas golfing suggestions',
    description: 'Upload a WASM file to get suggestions for reducing its resource usage.',
    actions: Object.freeze([Object.freeze({ id: 'upload-wasm', label: 'Upload WASM' })]),
  }),
});

/** Fixed panel heights (px) so a skeleton and the content it replaces occupy the same space. */
const PANEL_MIN_HEIGHTS = Object.freeze({
  explorer: 320,
  gasGolfing: 160,
});

module.exports = {
  resolvePanelState,
  panelErrorMessage,
  PANEL_EMPTY_STATES,
  PANEL_MIN_HEIGHTS,
};
