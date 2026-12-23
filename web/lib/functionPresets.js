/**
 * Local storage schema and helpers for function parameter presets and favorites
 * (CommonJS / ES compatible).
 *
 * Presets are keyed by contractId + functionName and validated defensively so
 * corrupted or outdated data never crashes the UI.
 */

const PRESETS_STORAGE_KEY = 'soroscope.function.presets.v1';
const FAVORITES_STORAGE_KEY = 'soroscope.function.favorites.v1';

function getDefaultStorage() {
  if (typeof window !== 'undefined' && window.localStorage) {
    return window.localStorage;
  }
  return null;
}

/**
 * Builds a deterministic storage key for a contract + function pair.
 */
function makePresetKey(contractId, functionName) {
  const safeContract = String(contractId || 'default').trim() || 'default';
  const safeFn = String(functionName || '').trim();
  return `${safeContract}::${safeFn}`;
}

function readJsonMap(key, storage) {
  if (!storage) return {};
  try {
    const raw = storage.getItem(key);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return {};
    }
    return parsed;
  } catch {
    return {};
  }
}

function writeJsonMap(key, map, storage) {
  if (!storage) return false;
  try {
    storage.setItem(key, JSON.stringify(map));
    return true;
  } catch {
    return false;
  }
}

function isValidPresetRecord(item) {
  return (
    item !== null &&
    typeof item === 'object' &&
    typeof item.id === 'string' &&
    item.id.length > 0 &&
    typeof item.name === 'string' &&
    item.name.length > 0 &&
    typeof item.functionName === 'string' &&
    item.inputs !== null &&
    typeof item.inputs === 'object' &&
    !Array.isArray(item.inputs)
  );
}

/**
 * Loads all valid presets for a given contract + function pair.
 */
function loadPresets(contractId, functionName, storage = getDefaultStorage()) {
  const map = readJsonMap(PRESETS_STORAGE_KEY, storage);
  const key = makePresetKey(contractId, functionName);
  const list = map[key];
  if (!Array.isArray(list)) return [];
  return list.filter(isValidPresetRecord);
}

/**
 * Saves a new preset (or updates one with the same name) for contract + function.
 */
function savePreset(
  contractId,
  functionName,
  name,
  inputs,
  storage = getDefaultStorage()
) {
  const trimmedName = String(name || '').trim();
  if (!trimmedName || !functionName) return null;

  const safeInputs =
    inputs && typeof inputs === 'object' && !Array.isArray(inputs) ? { ...inputs } : {};
  const map = readJsonMap(PRESETS_STORAGE_KEY, storage);
  const key = makePresetKey(contractId, functionName);
  const existing = Array.isArray(map[key]) ? map[key].filter(isValidPresetRecord) : [];

  const now = Date.now();
  const existingIdx = existing.findIndex(
    (p) => p.name.toLowerCase() === trimmedName.toLowerCase()
  );

  let saved;
  if (existingIdx >= 0) {
    saved = {
      ...existing[existingIdx],
      name: trimmedName,
      inputs: safeInputs,
      updatedAt: now,
    };
    existing[existingIdx] = saved;
  } else {
    saved = {
      id: `preset-${now}-${Math.random().toString(36).slice(2, 8)}`,
      name: trimmedName,
      contractId: String(contractId || 'default'),
      functionName: String(functionName),
      inputs: safeInputs,
      createdAt: now,
      updatedAt: now,
    };
    existing.unshift(saved);
  }

  map[key] = existing;
  writeJsonMap(PRESETS_STORAGE_KEY, map, storage);
  return saved;
}

/**
 * Deletes a preset by id for contract + function and returns the remaining presets.
 */
function deletePreset(contractId, functionName, presetId, storage = getDefaultStorage()) {
  const map = readJsonMap(PRESETS_STORAGE_KEY, storage);
  const key = makePresetKey(contractId, functionName);
  const existing = Array.isArray(map[key]) ? map[key].filter(isValidPresetRecord) : [];
  const next = existing.filter((p) => p.id !== presetId);
  map[key] = next;
  writeJsonMap(PRESETS_STORAGE_KEY, map, storage);
  return next;
}

/**
 * Reconciles saved preset inputs against the current ContractFunction schema.
 * Gracefully handles missing fields, extra/removed fields, and invalid value types.
 */
function reconcilePresetInputs(presetInputs, functionInputs) {
  const schemaInputs = Array.isArray(functionInputs) ? functionInputs : [];
  const rawInputs =
    presetInputs && typeof presetInputs === 'object' && !Array.isArray(presetInputs)
      ? presetInputs
      : {};

  const schemaNames = new Set(schemaInputs.map((i) => i.name));
  const droppedFields = Object.keys(rawInputs).filter((k) => !schemaNames.has(k));
  const missingFields = [];
  const values = {};

  for (const field of schemaInputs) {
    if (!Object.prototype.hasOwnProperty.call(rawInputs, field.name)) {
      missingFields.push(field.name);
      continue;
    }

    const rawVal = rawInputs[field.name];
    if (rawVal === undefined || rawVal === null) {
      missingFields.push(field.name);
      continue;
    }

    if (field.type === 'bool') {
      if (typeof rawVal === 'boolean') {
        values[field.name] = rawVal;
      } else if (rawVal === 'true' || rawVal === 'false') {
        values[field.name] = rawVal === 'true';
      } else {
        missingFields.push(field.name);
      }
    } else if (typeof rawVal === 'string' || typeof rawVal === 'number') {
      values[field.name] = rawVal;
    } else if (typeof rawVal === 'boolean') {
      values[field.name] = String(rawVal);
    } else {
      try {
        values[field.name] = JSON.stringify(rawVal);
      } catch {
        missingFields.push(field.name);
      }
    }
  }

  return { values, missingFields, droppedFields };
}

/**
 * Loads favorite function names for a contract.
 */
function loadFavoriteFunctions(contractId, storage = getDefaultStorage()) {
  const map = readJsonMap(FAVORITES_STORAGE_KEY, storage);
  const key = String(contractId || 'default').trim() || 'default';
  const list = map[key];
  if (!Array.isArray(list)) return [];
  return list.filter((name) => typeof name === 'string' && name.length > 0);
}

/**
 * Toggles a function's favorite status for a contract and returns the updated list.
 */
function toggleFavoriteFunction(contractId, functionName, storage = getDefaultStorage()) {
  const map = readJsonMap(FAVORITES_STORAGE_KEY, storage);
  const key = String(contractId || 'default').trim() || 'default';
  const current = new Set(loadFavoriteFunctions(contractId, storage));
  if (current.has(functionName)) {
    current.delete(functionName);
  } else {
    current.add(functionName);
  }
  const next = Array.from(current);
  map[key] = next;
  writeJsonMap(FAVORITES_STORAGE_KEY, map, storage);
  return next;
}

module.exports = {
  PRESETS_STORAGE_KEY,
  FAVORITES_STORAGE_KEY,
  makePresetKey,
  loadPresets,
  savePreset,
  deletePreset,
  reconcilePresetInputs,
  loadFavoriteFunctions,
  toggleFavoriteFunction,
};
