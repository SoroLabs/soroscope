const assert = require("node:assert/strict");

// Minimal CJS mirror of getNetworkConfig / getExplorerTxUrl behavior
const NETWORKS = {
  mainnet: "https://stellar.expert/explorer/public",
  testnet: "https://stellar.expert/explorer/testnet",
  futurenet: "https://stellar.expert/explorer/futurenet",
  local: null,
};

function getExplorerTxUrl(networkId, txHash) {
  const base = NETWORKS[String(networkId).trim().toLowerCase()] ?? null;
  if (!base || !txHash) return null;
  return `${base}/tx/${encodeURIComponent(txHash)}`;
}

assert.equal(
  getExplorerTxUrl("testnet", "abc123"),
  "https://stellar.expert/explorer/testnet/tx/abc123"
);
assert.equal(getExplorerTxUrl("local", "abc123"), null);
assert.equal(getExplorerTxUrl("custom-net", "abc123"), null);