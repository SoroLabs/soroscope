/**
 * Action registry for the command palette (#1587).
 *
 * Navigation entries live in `searchCommands.js`; this module adds commands
 * that *do* something (open settings, switch network, upload a WASM, re-run
 * the last simulation, toggle the theme), keeps a short persisted history of
 * recently used commands, and routes a picked command to its handler.
 *
 * Pure and DOM-free (storage is injected) so it can be unit tested directly.
 */

const { filterCommands } = require('./searchCommands.js');

const RECENT_COMMANDS_STORAGE_KEY = 'soroscope:recent-commands';
const MAX_RECENT_COMMANDS = 5;

const NETWORK_OPTIONS = [
  { id: 'testnet', label: 'Testnet' },
  { id: 'mainnet', label: 'Mainnet' },
  { id: 'futurenet', label: 'Futurenet' },
  { id: 'localhost', label: 'Localhost' },
];

/**
 * Every action. `scope: 'explorer'` actions need the explorer page (they act
 * on its upload zone or simulation form) and are only offered there.
 */
const ACTION_COMMANDS = [
  {
    id: 'action-open-settings',
    title: 'Open settings',
    subtitle: 'Custom RPC and indexer endpoints, preferences',
    group: 'Actions',
    href: '/settings',
    keywords: ['preferences', 'config', 'rpc', 'options'],
  },
  ...NETWORK_OPTIONS.map((network) => ({
    id: `action-switch-network-${network.id}`,
    title: `Switch network to ${network.label}`,
    subtitle: 'Change the network used for simulations and explorer links',
    group: 'Actions',
    action: 'switch-network',
    payload: { networkId: network.id },
    keywords: ['network', 'switch', 'change', network.id],
  })),
  {
    id: 'action-upload-wasm',
    title: 'Upload WASM',
    subtitle: 'Pick a .wasm file to analyze',
    group: 'Actions',
    action: 'upload-wasm',
    scope: 'explorer',
    keywords: ['wasm', 'file', 'upload', 'open', 'contract'],
  },
  {
    id: 'action-run-last-simulation',
    title: 'Run last simulation',
    subtitle: 'Repeat the most recent simulation with the same inputs',
    group: 'Actions',
    action: 'run-last-simulation',
    scope: 'explorer',
    keywords: ['simulate', 'rerun', 'repeat', 'again', 'last'],
  },
  {
    id: 'action-toggle-theme',
    title: 'Toggle light/dark theme',
    subtitle: 'Switch between the light and dark color scheme',
    group: 'Actions',
    action: 'toggle-theme',
    keywords: ['theme', 'dark', 'light', 'mode', 'appearance'],
  },
];

/** Actions available on the current page. */
function availableActions(pathname) {
  const onExplorer = pathname === '/' || pathname === '' || pathname === undefined;
  return ACTION_COMMANDS.filter((command) => command.scope !== 'explorer' || onExplorer);
}

function readStorage(storage) {
  try {
    const raw = storage && storage.getItem(RECENT_COMMANDS_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((id) => typeof id === 'string') : [];
  } catch {
    return [];
  }
}

/** Ids of recently used commands, most recent first. */
function loadRecentCommandIds(storage) {
  return readStorage(storage).slice(0, MAX_RECENT_COMMANDS);
}

/**
 * Move `id` to the front of the recent list, persist it, and return the
 * new list. Storage failures (quota, privacy mode) are ignored.
 */
function recordRecentCommand(storage, id) {
  if (typeof id !== 'string' || id === '') return loadRecentCommandIds(storage);
  const next = [id, ...readStorage(storage).filter((existing) => existing !== id)].slice(
    0,
    MAX_RECENT_COMMANDS,
  );
  try {
    if (storage) storage.setItem(RECENT_COMMANDS_STORAGE_KEY, JSON.stringify(next));
  } catch {
    // ignore
  }
  return next;
}

function clearRecentCommands(storage) {
  try {
    if (storage) storage.removeItem(RECENT_COMMANDS_STORAGE_KEY);
  } catch {
    // ignore
  }
}

/**
 * The list the palette shows. With an empty query, recently used commands
 * come first (in a "Recent" group), followed by everything else; with a query,
 * navigation and actions are ranked together.
 */
function buildPaletteResults(commands, query, recentIds = [], options = {}) {
  const limit = typeof options.limit === 'number' ? options.limit : 12;
  const list = Array.isArray(commands) ? commands : [];
  if (String(query == null ? '' : query).trim() !== '') {
    return filterCommands(list, query, { limit });
  }
  const byId = new Map(list.map((command) => [command.id, command]));
  const recent = recentIds
    .map((id) => byId.get(id))
    .filter(Boolean)
    .map((command) => ({ ...command, group: 'Recent' }));
  const recentSet = new Set(recent.map((command) => command.id));
  return [...recent, ...list.filter((command) => !recentSet.has(command.id))].slice(0, limit);
}

/**
 * Run a picked command.
 *
 * @param {object} command
 * @param {{
 *   navigate?: (href: string) => void,
 *   switchNetwork?: (networkId: string) => void,
 *   toggleTheme?: () => void,
 *   emit?: (action: string, payload?: object) => void,
 * }} handlers
 * @returns {'navigated' | 'handled' | 'emitted' | 'ignored'}
 */
function dispatchCommand(command, handlers = {}) {
  if (!command) return 'ignored';
  if (command.href && handlers.navigate) {
    handlers.navigate(command.href);
    return 'navigated';
  }
  if (command.action === 'switch-network' && handlers.switchNetwork && command.payload && command.payload.networkId) {
    handlers.switchNetwork(command.payload.networkId);
    return 'handled';
  }
  if (command.action === 'toggle-theme' && handlers.toggleTheme) {
    handlers.toggleTheme();
    return 'handled';
  }
  // Page-level actions (upload-wasm, run-last-simulation, select-function).
  if (command.action && handlers.emit) {
    handlers.emit(command.action, command.payload);
    return 'emitted';
  }
  return 'ignored';
}

module.exports = {
  ACTION_COMMANDS,
  MAX_RECENT_COMMANDS,
  NETWORK_OPTIONS,
  RECENT_COMMANDS_STORAGE_KEY,
  availableActions,
  buildPaletteResults,
  clearRecentCommands,
  dispatchCommand,
  loadRecentCommandIds,
  recordRecentCommand,
};
