use std::sync::Arc;

use axum::Router;
use serde::de::DeserializeOwned;

pub fn load_fixture<T: DeserializeOwned>(name: &str) -> T {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    let path = format!("{manifest_dir}/tests/fixtures/{name}");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read fixture {path}: {e}"));
    serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse fixture {path}: {e}"))
}

#[derive(Clone, Debug)]
pub enum MockRpcBehavior {
    Healthy,
    SimulateFixture(serde_json::Value),
    FeeFixture(serde_json::Value),
    RpcTimeout,
}

#[derive(Clone, Debug)]
pub struct MockRpcProvider {
    pub behavior: MockRpcBehavior,
}

impl MockRpcProvider {
    pub fn new(behavior: MockRpcBehavior) -> Self {
        Self { behavior }
    }
}

/// Boots the core router with deterministic test config and a mocked RPC provider.
/// Adapt `AppState::for_test` / `build_router` to match `core/src/server.rs` and `core/src/api_routes.rs`.
pub fn build_test_app(provider: MockRpcProvider) -> Router {
    let _provider = Arc::new(provider);
    // Example wiring:
    // let state = AppState::with_rpc_provider(TestConfig::default(), _provider);
    // crate::api_routes::router(state)
    crate::api_routes::build_test_router(_provider)
}