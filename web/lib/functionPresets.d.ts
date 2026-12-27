import type { ContractInput, SimulationInputs } from './sorobantypes';

export interface FunctionPreset {
  id: string;
  name: string;
  contractId: string;
  functionName: string;
  inputs: SimulationInputs;
  createdAt: number;
  updatedAt: number;
}

export interface ReconciledPresetResult {
  values: SimulationInputs;
  missingFields: string[];
  droppedFields: string[];
}

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export declare const PRESETS_STORAGE_KEY: string;
export declare const FAVORITES_STORAGE_KEY: string;

export declare function makePresetKey(
  contractId: string | undefined,
  functionName: string
): string;

export declare function loadPresets(
  contractId: string | undefined,
  functionName: string,
  storage?: StorageLike | null
): FunctionPreset[];

export declare function savePreset(
  contractId: string | undefined,
  functionName: string,
  name: string,
  inputs: SimulationInputs,
  storage?: StorageLike | null
): FunctionPreset | null;

export declare function deletePreset(
  contractId: string | undefined,
  functionName: string,
  presetId: string,
  storage?: StorageLike | null
): FunctionPreset[];

export declare function reconcilePresetInputs(
  presetInputs: unknown,
  functionInputs: ContractInput[]
): ReconciledPresetResult;

export declare function loadFavoriteFunctions(
  contractId: string | undefined,
  storage?: StorageLike | null
): string[];

export declare function toggleFavoriteFunction(
  contractId: string | undefined,
  functionName: string,
  storage?: StorageLike | null
): string[];
