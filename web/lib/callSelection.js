// Shared selection state for the call graph and the resource heatmap (#1582).
//
// A call is identified by its structural path in the call tree: the root is
// "0", its second child "0.1", that child's first child "0.1.0", and so on.
// Both views derive the same path from the same graph, so selecting a node in
// one view highlights the matching entry in the other without any lookup
// tables, and the selection stays valid across remounts (tab/view switches).

const ROOT_PATH = '0';

/** Path of the child at `index` under `parentPath`. */
function childPath(parentPath, index) {
  return parentPath === null || parentPath === undefined ? ROOT_PATH : `${parentPath}.${index}`;
}

/** Parent path, or null for the root. */
function parentPath(path) {
  if (typeof path !== 'string' || !path.includes('.')) return null;
  return path.slice(0, path.lastIndexOf('.'));
}

const initialSelectionState = Object.freeze({ graphKey: null, selectedPath: null });

/**
 * Reducer for the shared selection.
 *
 * Actions:
 *   { type: 'select', path }            select a call (null clears)
 *   { type: 'toggle', path }            select, or clear if already selected
 *   { type: 'clear' }
 *   { type: 'graphChanged', graphKey }  a different simulation replaced the
 *                                       graph: drop a selection that no longer
 *                                       applies. The same key is a no-op, so a
 *                                       remount never loses the selection.
 *   { type: 'move', direction, paths }  keyboard navigation over `paths`
 *                                       (pre-order list): next | prev |
 *                                       first | last | parent | child
 */
function callSelectionReducer(state, action) {
  const current = state || initialSelectionState;
  switch (action && action.type) {
    case 'select':
      return { ...current, selectedPath: typeof action.path === 'string' ? action.path : null };
    case 'toggle':
      return {
        ...current,
        selectedPath: current.selectedPath === action.path ? null : action.path ?? null,
      };
    case 'clear':
      return current.selectedPath === null ? current : { ...current, selectedPath: null };
    case 'graphChanged':
      if (current.graphKey === action.graphKey) return current;
      return { graphKey: action.graphKey ?? null, selectedPath: null };
    case 'move':
      return { ...current, selectedPath: movePath(current.selectedPath, action.direction, action.paths) };
    default:
      return current;
  }
}

/** Compute the next selected path for keyboard navigation. */
function movePath(selected, direction, paths) {
  const list = Array.isArray(paths) ? paths : [];
  if (list.length === 0) return null;
  const index = selected === null ? -1 : list.indexOf(selected);

  switch (direction) {
    case 'first':
      return list[0];
    case 'last':
      return list[list.length - 1];
    case 'next':
      return index < 0 ? list[0] : list[Math.min(index + 1, list.length - 1)];
    case 'prev':
      return index < 0 ? list[list.length - 1] : list[Math.max(index - 1, 0)];
    case 'parent': {
      if (index < 0) return list[0];
      const parent = parentPath(selected);
      return parent !== null && list.includes(parent) ? parent : selected;
    }
    case 'child': {
      if (index < 0) return list[0];
      const first = childPath(selected, 0);
      return list.includes(first) ? first : selected;
    }
    default:
      return index < 0 ? null : selected;
  }
}

/** Map arrow/Home/End keys to navigation directions (null = not handled). */
function directionForKey(key) {
  switch (key) {
    case 'ArrowDown':
      return 'next';
    case 'ArrowUp':
      return 'prev';
    case 'ArrowLeft':
      return 'parent';
    case 'ArrowRight':
      return 'child';
    case 'Home':
      return 'first';
    case 'End':
      return 'last';
    default:
      return null;
  }
}

module.exports = {
  ROOT_PATH,
  childPath,
  parentPath,
  initialSelectionState,
  callSelectionReducer,
  movePath,
  directionForKey,
};
