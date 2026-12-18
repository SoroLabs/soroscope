export interface NetworkConfig {
  id: string;
  label: string;
  rpcUrl: string;
  explorerBaseUrl: string | null;
}

export const NETWORK_CONFIGS: Record<string, NetworkConfig> = {
  mainnet: {
    id: "mainnet",
    label: "Mainnet",
    rpcUrl: "https://soroban-rpc.mainnet.stellar.gateway.fm",
    explorerBaseUrl: "https://stellar.expert/explorer/public",
  },
  testnet: {
    id: "testnet",
    label: "Testnet",
    rpcUrl: "https://soroban-testnet.stellar.org",
    explorerBaseUrl: "https://stellar.expert/explorer/testnet",
  },
  futurenet: {
    id: "futurenet",
    label: "Futurenet",
    rpcUrl: "https://rpc-futurenet.stellar.org",
    explorerBaseUrl: "https://stellar.expert/explorer/futurenet",
  },
  local: {
    id: "local",
    label: "Local",
    rpcUrl: "http://localhost:8000/soroban/rpc",
    explorerBaseUrl: null,
  },
};

export function getNetworkConfig(networkId: string): NetworkConfig {
  const key = networkId.trim().toLowerCase();
  if (key in NETWORK_CONFIGS) {
    return NETWORK_CONFIGS[key];
  }
  return {
    id: key || "custom",
    label: networkId.trim() || "Custom Network",
    rpcUrl: "",
    explorerBaseUrl: null,
  };
}

export function getExplorerTxUrl(networkId: string, txHash: string): string | null {
  const config = getNetworkConfig(networkId);
  if (!config.explorerBaseUrl || !txHash.trim()) {
    return null;
  }
  return `${config.explorerBaseUrl}/tx/${encodeURIComponent(txHash.trim())}`;
}