//! Configurable Soroban network presets (local, testnet, futurenet, mainnet).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkPreset {
    pub name: String,
    pub rpc_url: String,
    pub passphrase: String,
}

impl NetworkPreset {
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "local" | "standalone" => Ok(Self {
                name: "local".to_string(),
                rpc_url: "http://localhost:8000/soroban/rpc".to_string(),
                passphrase: "Standalone Network ; February 2017".to_string(),
            }),
            "testnet" => Ok(Self {
                name: "testnet".to_string(),
                rpc_url: "https://soroban-testnet.stellar.org".to_string(),
                passphrase: "Test SDF Network ; September 2015".to_string(),
            }),
            "futurenet" => Ok(Self {
                name: "futurenet".to_string(),
                rpc_url: "https://rpc-futurenet.stellar.org".to_string(),
                passphrase: "Test SDF Future Network ; October 2022".to_string(),
            }),
            "mainnet" | "pubnet" => Ok(Self {
                name: "mainnet".to_string(),
                rpc_url: "https://soroban-rpc.mainnet.stellar.gateway.fm".to_string(),
                passphrase: "Public Global Stellar Network ; September 2015".to_string(),
            }),
            other => Err(format!("Unknown Soroban network preset: {other}")),
        }
    }

    pub fn with_overrides(
        mut self,
        rpc_url_override: Option<String>,
        passphrase_override: Option<String>,
    ) -> Result<Self, String> {
        if let Some(url) = rpc_url_override.filter(|s| !s.trim().is_empty()) {
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err(format!("Invalid RPC URL scheme: {url}"));
            }
            self.rpc_url = url;
        }
        if let Some(pass) = passphrase_override.filter(|s| !s.trim().is_empty()) {
            self.passphrase = pass;
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_presets() {
        let testnet = NetworkPreset::from_name("testnet").unwrap();
        assert_eq!(testnet.name, "testnet");
        assert!(testnet.passphrase.contains("Test SDF Network"));
    }

    #[test]
    fn applies_valid_overrides() {
        let custom = NetworkPreset::from_name("local")
            .unwrap()
            .with_overrides(Some("https://rpc.example.com".to_string()), None)
            .unwrap();
        assert_eq!(custom.rpc_url, "https://rpc.example.com");
    }

    #[test]
    fn rejects_invalid_rpc_scheme() {
        let err = NetworkPreset::from_name("testnet")
            .unwrap()
            .with_overrides(Some("ftp://invalid".to_string()), None)
            .unwrap_err();
        assert!(err.contains("Invalid RPC URL scheme"));
    }
}