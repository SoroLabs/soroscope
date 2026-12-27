const test = require('node:test');
const assert = require('node:assert/strict');

const {
  PRESETS_STORAGE_KEY,
  makePresetKey,
  loadPresets,
  savePreset,
  deletePreset,
  reconcilePresetInputs,
  loadFavoriteFunctions,
  toggleFavoriteFunction,
} = require('../lib/functionPresets');

function createMockStorage() {
  const store = new Map();
  return {
    getItem: (k) => (store.has(k) ? store.get(k) : null),
    setItem: (k, v) => store.set(k, String(v)),
    removeItem: (k) => store.delete(k),
  };
}

test('preset round-trip: saves, loads, updates by name, and deletes presets per contract+function', () => {
  const storage = createMockStorage();

  const saved = savePreset(
    'CCONTRACT1',
    'transfer',
    'Alice to Bob',
    { from: 'GALICE', to: 'GBOB', amount: '1000' },
    storage
  );
  assert.ok(saved);
  assert.equal(saved.name, 'Alice to Bob');

  const loaded = loadPresets('CCONTRACT1', 'transfer', storage);
  assert.equal(loaded.length, 1);
  assert.deepEqual(loaded[0].inputs, { from: 'GALICE', to: 'GBOB', amount: '1000' });

  // Isolated by contract+function
  assert.equal(loadPresets('CCONTRACT2', 'transfer', storage).length, 0);
  assert.equal(loadPresets('CCONTRACT1', 'mint', storage).length, 0);

  // Updating with same name overwrites existing preset rather than duplicating
  savePreset(
    'CCONTRACT1',
    'transfer',
    'Alice to Bob',
    { from: 'GALICE', to: 'GBOB', amount: '2500' },
    storage
  );
  const updated = loadPresets('CCONTRACT1', 'transfer', storage);
  assert.equal(updated.length, 1);
  assert.equal(updated[0].inputs.amount, '2500');

  // Delete removes it
  const remaining = deletePreset('CCONTRACT1', 'transfer', updated[0].id, storage);
  assert.equal(remaining.length, 0);
  assert.equal(loadPresets('CCONTRACT1', 'transfer', storage).length, 0);
});

test('loadPresets: handles corrupted or invalid localStorage data without crashing', () => {
  const storage = createMockStorage();

  storage.setItem(PRESETS_STORAGE_KEY, '{not valid json');
  assert.deepEqual(loadPresets('C1', 'transfer', storage), []);

  const key = makePresetKey('C1', 'transfer');
  storage.setItem(
    PRESETS_STORAGE_KEY,
    JSON.stringify({
      [key]: [
        null,
        { id: '', name: 'Bad', functionName: 'transfer', inputs: {} },
        { id: 'ok-1', name: 'Valid', functionName: 'transfer', inputs: { amount: '10' } },
        { id: 'bad-2', name: 'BadInputs', functionName: 'transfer', inputs: 'not-an-object' },
      ],
    })
  );
  const loaded = loadPresets('C1', 'transfer', storage);
  assert.equal(loaded.length, 1);
  assert.equal(loaded[0].id, 'ok-1');
});

test('reconcilePresetInputs: handles missing fields, extra fields, and bool coercion', () => {
  const schema = [
    { name: 'to', type: 'address' },
    { name: 'amount', type: 'u128' },
    { name: 'memo', type: 'string' },
    { name: 'active', type: 'bool' },
  ];

  const presetInputs = {
    to: 'GBOB',
    amount: '500',
    active: 'true',
    legacyField: 'should-be-dropped',
  };

  const result = reconcilePresetInputs(presetInputs, schema);
  assert.deepEqual(result.values, {
    to: 'GBOB',
    amount: '500',
    active: true,
  });
  assert.deepEqual(result.missingFields, ['memo']);
  assert.deepEqual(result.droppedFields, ['legacyField']);
});

test('favorites persistence: toggles and loads favorites per contract', () => {
  const storage = createMockStorage();
  assert.deepEqual(loadFavoriteFunctions('C1', storage), []);

  assert.deepEqual(toggleFavoriteFunction('C1', 'transfer', storage), ['transfer']);
  assert.deepEqual(toggleFavoriteFunction('C1', 'mint', storage), ['transfer', 'mint']);
  assert.deepEqual(loadFavoriteFunctions('C2', storage), []);

  assert.deepEqual(toggleFavoriteFunction('C1', 'transfer', storage), ['mint']);
  assert.deepEqual(loadFavoriteFunctions('C1', storage), ['mint']);
});
