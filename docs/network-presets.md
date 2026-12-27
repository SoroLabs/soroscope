# Soroban Network Presets

SoroScope supports named network presets with safe defaults and explicit environment variable overrides:

| Preset | Default RPC URL | Network Passphrase |
| :--- | :--- | :--- |
| `local` | `http://localhost:8000/soroban/rpc` | `Standalone Network ; February 2017` |
| `testnet` | `https://soroban-testnet.stellar.org` | `Test SDF Network ; September 2015` |
| `futurenet` | `https://rpc-futurenet.stellar.org` | `Test SDF Future Network ; October 2022` |
| `mainnet` | `https://soroban-rpc.mainnet.stellar.gateway.fm` | `Public Global Stellar Network ; September 2015` |

## Environment Overrides

- `SOROSCOPE_NETWORK`: Preset name (`local`, `testnet`, `futurenet`, `mainnet`).
- `SOROBAN_RPC_URL`: Overrides the preset RPC URL (must use `http://` or `https://`).
- `SOROBAN_NETWORK_PASSPHRASE`: Overrides the preset network passphrase.