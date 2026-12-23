export declare const ROOT_PATH: string;
export declare function childPath(parentPath: string | null | undefined, index: number): string;
export declare function parentPath(path: string | null | undefined): string | null;

export interface CallSelectionState {
  graphKey: string | null;
  selectedPath: string | null;
}

export type MoveDirection = 'next' | 'prev' | 'first' | 'last' | 'parent' | 'child';

export type CallSelectionAction =
  | { type: 'select'; path: string | null }
  | { type: 'toggle'; path: string }
  | { type: 'clear' }
  | { type: 'graphChanged'; graphKey: string | null }
  | { type: 'move'; direction: MoveDirection; paths: string[] };

export declare const initialSelectionState: CallSelectionState;
export declare function callSelectionReducer(
  state: CallSelectionState | undefined,
  action: CallSelectionAction,
): CallSelectionState;
export declare function movePath(
  selected: string | null,
  direction: MoveDirection,
  paths: string[],
): string | null;
export declare function directionForKey(key: string): MoveDirection | null;
