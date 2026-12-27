import React, { createContext, useContext, useEffect, useMemo, useReducer } from 'react';
import {
  callSelectionReducer,
  initialSelectionState,
  type CallSelectionAction,
  type CallSelectionState,
} from '../lib/callSelection';

/**
 * Shares the selected call between CallGraphVisualizer and ResourceHeatmap
 * (#1582). Mount it above both views (and above any tabs) so the selection
 * survives tab and view switches; pass a key that changes per simulation so a
 * new result starts with nothing selected.
 */
interface CallSelectionContextValue extends CallSelectionState {
  dispatch: React.Dispatch<CallSelectionAction>;
}

const CallSelectionContext = createContext<CallSelectionContextValue | null>(null);

export function CallSelectionProvider({
  graphKey,
  children,
}: {
  graphKey: string | null;
  children: React.ReactNode;
}) {
  const [state, dispatch] = useReducer(callSelectionReducer, { ...initialSelectionState, graphKey });

  useEffect(() => {
    dispatch({ type: 'graphChanged', graphKey });
  }, [graphKey]);

  const value = useMemo(() => ({ ...state, dispatch }), [state]);
  return <CallSelectionContext.Provider value={value}>{children}</CallSelectionContext.Provider>;
}

/** The shared selection, or null when no provider is mounted. */
export function useOptionalCallSelection(): CallSelectionContextValue | null {
  return useContext(CallSelectionContext);
}

/**
 * Shared selection when a provider exists, otherwise component-local state
 * with the same reducer, so each view still works on its own.
 */
export function useCallSelection(graphKey: string | null): CallSelectionContextValue {
  const shared = useContext(CallSelectionContext);
  const [local, localDispatch] = useReducer(callSelectionReducer, { ...initialSelectionState, graphKey });

  useEffect(() => {
    if (!shared) localDispatch({ type: 'graphChanged', graphKey });
  }, [shared, graphKey]);

  return useMemo(
    () => shared ?? { ...local, dispatch: localDispatch },
    [shared, local],
  );
}
