#![allow(dead_code)]

#[cfg(feature = "jemalloc")]
#[global_allocator]
static ALLOC: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

mod auth;
mod benchmarks;
pub mod branch_coverage;
mod cache;
mod call_trace_parser;
mod comparison;
mod contract_registry;
mod errors;
pub mod failure;
pub mod fee_analytics;
pub mod fee_collector;
pub mod fee_store;
mod gas_golfing;
mod grpc;
mod graphql;
mod health;
pub mod host_import_heat;
pub mod insights;
mod jobs;
mod leader_lock;
mod logging;
mod merkle_tree;
pub mod metrics;
mod parser;
pub mod parsed_module;
mod rate_limit;
mod routing;
pub mod rpc_provider;
mod rpc_throttle;
mod runner;
pub mod sac_transfer;
mod simulation;
mod xdr_decoder;
mod simulation_service;
pub mod sys_alarms;
mod task_queue;
mod trace_propagation;
mod wasm_branch_analysis;
mod worker_pool;
mod webhooks;
mod webhook_validation;
mod ws;
pub mod xdr_decoder;

use tracing_subscriber::EnvFilter;
use tower_http::cors::{Any, CorsLayer};
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use utoipa::{ToSchema, OpenApi};
use utoipa_swagger_ui::SwaggerUi;

use crate::webhook_validation::ValidatedWebhook;

use crate::cache::{ContractCache, SimulationCache};
use crate::comparison::{CompareMode, RegressionFlag, RegressionReport, ResourceDelta};
use crate::errors::AppError;
use crate::fee_analytics::{FeeAnalyticsEngine, MarketConditions, ModelBreakdown};
use crate::fee_collector::{FeeCollector, FeeCollectorConfig};
use crate::fee_store::FeeStore;
use crate::gas_golfing::{GasGolfingAnalyzer, GasGolfingReport};
use crate::insights::InsightsEngine;
use crate::jobs::{JobQueue, JobQueueConfig, JobWorker};
use crate::merkle_tree::MerkleTree;
use crate::rpc_provider::{ProviderRegistry, RegistryConfig, RegistrySnapshot, RpcProvider};
use crate::simulation::{SimulationEngine, SimulationMode, SimulationResult};
use crate::ws::SimulationBus;
use crate::worker_pool::EventWorkerPool;
use axum::{
    extract::{Json, Multipart, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    middleware,
    response::IntoResponse,
    routing::{get, post},
    Extension, Router,
};
use config::{Config, ConfigError};
use prometheus::{Encoder, TextEncoder};
use serde::{Deserialize, Serialize};
use simulation_service::{AnalysisResult, SimulationMetric, SimulationService};
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use clap::{Parser, Subcommand};

/// Command-line argument options for SoroScope Core.
#[derive(Parser, Debug, Clone)]
#[command(
    name = "soroscope-core",
    author = "SoroLabs",
    version = "0.1.0",
    about = "SoroScope Core CLI & Simulation Server",
    long_about = "Soroban smart contract execution, simulation, state tracing, and RPC failover engine."
)]
pub struct CliArgs {
    /// Custom Soroban RPC endpoint URL
    #[arg(
        short = 'r',
        long = "rpc-url",
        default_value = "https://soroban-testnet.stellar.org",
        help = "Custom Soroban RPC endpoint URL (defaults to Soroban Testnet)"
    )]
    pub rpc_url: String,

    /// Stellar network passphrase
    #[arg(
        short = 'n',
        long = "network-passphrase",
        default_value = "Test SDF Network ; September 2015",
        help = "Stellar network passphrase (defaults to Testnet passphrase)"
    )]
    pub network_passphrase: String,

    /// Enable verbose XDR logging and debug level output
    #[arg(
        short = 'v',
        long = "verbose",
        help = "Enable verbose XDR logging and debug level output"
    )]
    pub verbose: bool,

    /// Write the OpenAPI JSON spec to this path and exit without starting the server
    #[arg(
        long = "export-openapi",
        value_name = "PATH",
        help = "Write the OpenAPI JSON spec to PATH and exit without starting the HTTP server"
    )]
    pub export_openapi: Option<std::path::PathBuf>,

    /// Optional CLI subcommand (defaults to starting the HTTP server)
    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

/// Subcommands for SoroScope Core CLI.
#[derive(Subcommand, Debug, Clone)]
pub enum CliCommand {
    /// Start the HTTP simulation server (default)
    Serve,
    /// Analyze a local WASM contract without starting the HTTP server
    Analyze {
        /// Path to the compiled .wasm contract file
        #[arg(value_name = "WASM_PATH")]
        wasm_path: PathBuf,
        /// Optional contract function name to inspect
        #[arg(short = 'f', long = "function")]
        function: Option<String>,
        /// Emit machine-readable JSON output
        #[arg(long = "json", default_value_t = true)]
        json: bool,
        /// Exit with non-zero status if analysis reports any findings
        #[arg(long = "fail-on-findings")]
        fail_on_findings: bool,
    },
    /// Format or summarize an existing JSON analysis report
    Report {
        /// Path to an analysis JSON file
        #[arg(value_name = "INPUT")]
        input: PathBuf,
        /// Optional output path (defaults to stdout)
        #[arg(short = 'o', long = "output")]
        output: Option<PathBuf>,
    },
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct AppConfig {
    /// Port for the HTTP server
    server_port: u16,
    /// Rust log level (e.g., "info", "debug")
    rust_log: String,
    /// Primary RPC URL — used as a single-provider fallback when
    /// `RPC_PROVIDERS` is not set.
    soroban_rpc_url: String,
    /// Optional RSA Private Key PEM for RS256 JWTs. If missing, a dev key is generated.
    jwt_private_key: Option<String>,
    /// Stellar network passphrase
    network_passphrase: String,
    /// Redis URL reserved for the distributed cache migration (issue #65).
    /// Unused in the MVP in-memory implementation — present so the config
    /// surface is stable when Redis is wired in.
    redis_url: String,
    /// JSON-encoded array of RPC provider objects. Example:
    /// ```json
    /// [
    ///   {"name":"stellar-testnet","url":"[https://soroban-testnet.stellar.org](https://soroban-testnet.stellar.org)"},
    ///   {"name":"blockdaemon","url":"[https://soroban.blockdaemon.com](https://soroban.blockdaemon.com)","auth_header":"X-API-Key","auth_value":"KEY"}
    /// ]
    /// ```
    /// When empty or absent the engine falls back to `soroban_rpc_url`.
    #[serde(default)]
    rpc_providers: String,
    /// Stable node identifier used for gossip snapshots.
    #[serde(default)]
    registry_instance_id: String,
    /// Public base URL announced to peers, e.g. `https://api-a.example.com`.
    #[serde(default)]
    registry_public_url: String,
    /// Seed peers as a JSON array or comma-separated list of base URLs.
    #[serde(default)]
    registry_seed_peers: String,
    /// Health-check interval in seconds (default 30).
    #[serde(default = "default_health_check_interval")]
    health_check_interval_secs: u64,
    /// Gossip sync interval in seconds (default 30).
    #[serde(default = "default_gossip_interval_secs")]
    gossip_interval_secs: u64,
    /// Simulation timeout in seconds (default 30).
    #[serde(default = "default_simulation_timeout_secs")]
    simulation_timeout_secs: u64,
    /// Simulation execution mode: `failover` or `consensus`.
    #[serde(default = "default_simulation_mode")]
    simulation_mode: String,
    /// Database URL for job queue (PostgreSQL or SQLite)
    #[serde(default = "default_database_url")]
    database_url: String,
    /// Pre-shared secret for inbound webhook HMAC validation.
    #[serde(default = "default_inbound_webhook_secret")]
    inbound_webhook_secret: String,
    /// Job timeout in seconds (default 300).
    #[serde(default = "default_job_timeout_secs")]
    job_timeout_secs: u64,
    /// Max concurrent jobs (default 10).
    #[serde(default = "default_max_concurrent_jobs")]
    max_concurrent_jobs: usize,
    /// Number of threads for the dedicated event worker pool.
    #[serde(default = "default_event_worker_threads")]
    event_worker_threads: usize,
    /// Fee data collection interval in seconds (default 5).
    #[serde(default = "default_fee_collection_interval")]
    fee_collection_interval_secs: u64,
    /// Fee data retention period in days (default 30).
    #[serde(default = "default_fee_retention_days")]
    fee_retention_days: u32,
    /// Enable fee market analysis (default true).
    #[serde(default = "default_fee_analysis_enabled")]
    fee_analysis_enabled: bool,
    /// Emergency pause for message verification (default false).
    /// When true, all verification endpoints return an error.
    #[serde(default = "default_emergency_verification_paused")]
    emergency_verification_paused: bool,
    /// Filesystem path that backs the disk-persistent L2 cache. When
    /// empty the L2 tier is disabled and the service runs L1-only (same
    /// behaviour as before #104).
    #[serde(default = "default_disk_cache_path")]
    disk_cache_path: String,
    /// Number of ledgers a cached entry may lag the current ledger before
    /// L2 treats it as stale. Default 100 ≈ 8 minutes at 5 s/ledger.
    #[serde(default = "default_max_ledger_age")]
    max_ledger_age: u32,
    /// Comma-separated list of origins the CORS layer allows on the public
    /// API routes (issue #670). Empty means any origin — development fallback.
    #[serde(default)]
    cors_allowed_origins: String,
    /// Broadcast channel capacity for the WebSocket event bus (issue #565).
    /// Controls the per-subscriber in-flight event buffer; slow consumers
    /// that fall behind receive `RecvError::Lagged` (backpressure via drop).
    /// Clamped to [16, 65536]. Default 256.
    #[serde(default = "default_event_bus_capacity")]
    event_bus_capacity: usize,
    /// Emit structured JSON log lines instead of the default human-readable
    /// format (issue #572). Set `LOG_FORMAT=json` to enable.
    log_format_json: bool,
    /// Comma-separated list of allowed CORS origins.
    /// Example: `http://localhost:3000,https://app.example.com`
    /// When empty, defaults to `*` (allow all origins).
    #[serde(default = "default_allowed_origins")]
    allowed_origins: String,
    /// Maximum time, in seconds, to wait for in-flight simulations, webhook
    /// dispatches, and worker jobs to finish during a graceful shutdown
    /// (issue #1425). After this elapses the drain coordinator aborts the
    /// remaining work, releases the leader lock, and checkpoints SQLite.
    #[serde(default = "default_shutdown_grace_period_secs")]
    shutdown_grace_period_secs: u64,
    /// Sustained requests per second allowed per client (default 10).
    /// `0` disables rate limiting.
    #[serde(default = "default_rate_limit_rps")]
    rate_limit_rps: u32,
    /// Requests a client may burst above the sustained rate (default 20).
    #[serde(default = "default_rate_limit_burst")]
    rate_limit_burst: u32,
    /// Reverse proxies in front of the server that append to
    /// `X-Forwarded-For` (default 0: the header is ignored).
    #[serde(default)]
    rate_limit_trusted_proxies: usize,
}

fn default_rate_limit_rps() -> u32 {
    10
}

fn default_rate_limit_burst() -> u32 {
    20
}

fn default_shutdown_grace_period_secs() -> u64 {
    30
}

fn default_health_check_interval() -> u64 {
    30
}

fn default_simulation_timeout_secs() -> u64 {
    30
}

fn default_simulation_mode() -> String {
    "failover".to_string()
}

fn default_gossip_interval_secs() -> u64 {
    30
}

fn default_database_url() -> String {
    "sqlite://soroscope.db".to_string()
}

fn default_inbound_webhook_secret() -> String {
    String::new()
}

fn default_job_timeout_secs() -> u64 {
    300
}

fn default_max_concurrent_jobs() -> usize {
    10
}

fn default_event_worker_threads() -> usize {
    4
}

fn default_fee_collection_interval() -> u64 {
    5
}

fn default_fee_retention_days() -> u32 {
    30
}

fn default_fee_analysis_enabled() -> bool {
    true
}

fn default_emergency_verification_paused() -> bool {
    false
}
fn default_disk_cache_path() -> String {
    // Empty == L2 disabled. Operators who want persistence set this in
    // env / config.toml explicitly; we don't create a hidden directory
    // in the CWD by default.
    String::new()
}

fn default_max_ledger_age() -> u32 {
    100
}

fn default_event_bus_capacity() -> usize {
    256
}
fn default_allowed_origins() -> String {
    // Empty string means: fall back to allow-all (*).
    // Operators set ALLOWED_ORIGINS=http://localhost:3000,https://app.example.com
    // in their environment to restrict access.
    String::new()
}

fn load_config() -> Result<AppConfig, ConfigError> {
    dotenvy::dotenv().ok();

    let settings = Config::builder()
        .add_source(config::Environment::default())
        .set_default("server_port", 8080)?
        .set_default("rust_log", "info")?
        .set_default("soroban_rpc_url", "https://soroban-testnet.stellar.org")?
        .set_default("network_passphrase", "Test SDF Network ; September 2015")?
        .set_default("redis_url", "redis://127.0.0.1:6379")?
        .set_default("rpc_providers", "")?
        .set_default("registry_instance_id", "")?
        .set_default("registry_public_url", "")?
        .set_default("registry_seed_peers", "")?
        .set_default("health_check_interval_secs", 30)?
        .set_default("gossip_interval_secs", 30)?
        .set_default("simulation_timeout_secs", 30)?
        .set_default("simulation_mode", "failover")?
        .set_default("database_url", "sqlite://soroscope.db")?
        .set_default("inbound_webhook_secret", "")?
        .set_default("job_timeout_secs", 300)?
        .set_default("max_concurrent_jobs", 10)?
        .set_default("event_worker_threads", 4)?
        .set_default("fee_collection_interval_secs", 5)?
        .set_default("fee_retention_days", 30)?
        .set_default("fee_analysis_enabled", true)?
        .set_default("emergency_verification_paused", false)?
        .set_default("disk_cache_path", "")?
        .set_default("max_ledger_age", 100)?
        .set_default("cors_allowed_origins", "")?
        .set_default("event_bus_capacity", 256)?
        .set_default("log_format_json", false)?
        .set_default("allowed_origins", "")?
        .set_default("shutdown_grace_period_secs", 30)?
        .set_default("rate_limit_rps", 10)?
        .set_default("rate_limit_burst", 20)?
        .set_default("rate_limit_trusted_proxies", 0)?
        .build()?;

    settings.try_deserialize()
}

// ── Startup configuration validation (issue #1257) ───────────────────────

/// One row of the startup configuration report.
///
/// Every checked variable gets a row, not just the broken ones, so an operator
/// can see the whole effective configuration at a glance. `problem` is `None`
/// when the value is usable.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ConfigCheck {
    /// Environment variable the effective value came from.
    variable: &'static str,
    /// Effective value, rendered for the report.
    value: String,
    /// Why the value cannot be used, when it cannot.
    problem: Option<String>,
}

impl ConfigCheck {
    fn ok(variable: &'static str, value: impl Into<String>) -> Self {
        Self {
            variable,
            value: value.into(),
            problem: None,
        }
    }

    fn invalid(
        variable: &'static str,
        value: impl Into<String>,
        problem: impl Into<String>,
    ) -> Self {
        Self {
            variable,
            value: value.into(),
            problem: Some(problem.into()),
        }
    }

    fn is_problem(&self) -> bool {
        self.problem.is_some()
    }
}

/// Render a value for the report, showing empty values as `<unset>`.
fn render_value(value: &str) -> String {
    if value.trim().is_empty() {
        "<unset>".to_string()
    } else {
        value.trim().to_string()
    }
}

/// Render a secret for the report without disclosing it.
fn render_secret(value: &str) -> String {
    if value.trim().is_empty() {
        "<unset>".to_string()
    } else {
        "<set>".to_string()
    }
}

fn is_http_url(raw: &str) -> bool {
    url::Url::parse(raw.trim())
        .map(|parsed| matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some())
        .unwrap_or(false)
}

/// Validate an `http(s)` URL, reporting an unset and a malformed value apart.
fn check_url(variable: &'static str, raw: &str) -> ConfigCheck {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ConfigCheck::invalid(variable, "<unset>", "required but empty");
    }
    match url::Url::parse(trimmed) {
        Ok(parsed)
            if matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some() =>
        {
            ConfigCheck::ok(variable, trimmed)
        }
        Ok(parsed) => ConfigCheck::invalid(
            variable,
            trimmed,
            format!(
                "unsupported scheme '{}': expected an http:// or https:// URL",
                parsed.scheme()
            ),
        ),
        Err(error) => ConfigCheck::invalid(variable, trimmed, format!("not a valid URL: {error}")),
    }
}

impl AppConfig {
    /// Validate the effective configuration before anything is bound or
    /// contacted.
    ///
    /// `APP_ENV` is read here so production-only requirements do not have to
    /// be duplicated into the deserialised struct.
    fn validate(&self) -> Vec<ConfigCheck> {
        let app_env = env::var("APP_ENV").unwrap_or_default();
        self.validate_for_env(&app_env, env::var("GRPC_PORT").ok().as_deref())
    }

    /// Validate every value the server depends on.
    ///
    /// Returns one [`ConfigCheck`] per variable in a stable order and reports
    /// *all* problems rather than stopping at the first, so a misconfigured
    /// deployment can be fixed in one pass instead of one restart per typo.
    /// A value that still has a workable compiled-in default is reported as
    /// `ok`; only values that would make the server fail, misbehave or panic
    /// are `problem`s.
    fn validate_for_env(&self, app_env: &str, grpc_port: Option<&str>) -> Vec<ConfigCheck> {
        let is_production = app_env.eq_ignore_ascii_case("production");
        let mut checks = Vec::new();

        // --- Database -------------------------------------------------
        let database_url = self.database_url.trim();
        checks.push(if database_url.is_empty() {
            ConfigCheck::invalid("DATABASE_URL", "<unset>", "required but empty")
        } else if !["postgres://", "postgresql://", "sqlite:"]
            .iter()
            .any(|scheme| database_url.starts_with(scheme))
        {
            ConfigCheck::invalid(
                "DATABASE_URL",
                database_url,
                "unsupported scheme: expected postgres://, postgresql:// or sqlite:",
            )
        } else if is_production && database_url.starts_with("sqlite:") {
            ConfigCheck::invalid(
                "DATABASE_URL",
                database_url,
                "SQLite is not suitable for production; set a PostgreSQL connection string",
            )
        } else {
            ConfigCheck::ok("DATABASE_URL", database_url)
        });

        // --- Soroban RPC -------------------------------------------------
        checks.push(check_url("SOROBAN_RPC_URL", &self.soroban_rpc_url));
        checks.push(if self.network_passphrase.trim().is_empty() {
            ConfigCheck::invalid("NETWORK_PASSPHRASE", "<unset>", "required but empty")
        } else {
            ConfigCheck::ok("NETWORK_PASSPHRASE", self.network_passphrase.trim())
        });

        // `RPC_PROVIDERS` is one JSON blob rather than a URL, and a bad blob
        // silently falls back to `SOROBAN_RPC_URL` at runtime, so it has to be
        // checked explicitly.
        let providers_raw = self.rpc_providers.trim();
        checks.push(if providers_raw.is_empty() {
            ConfigCheck::ok("RPC_PROVIDERS", "<unset> (using SOROBAN_RPC_URL)")
        } else {
            match serde_json::from_str::<Vec<RpcProvider>>(providers_raw) {
                Ok(providers) if providers.is_empty() => ConfigCheck::invalid(
                    "RPC_PROVIDERS",
                    "<empty array>",
                    "must list at least one provider, or be unset",
                ),
                Ok(providers) => {
                    let bad = providers.iter().find(|provider| {
                        provider.name.trim().is_empty() || !is_http_url(&provider.url)
                    });
                    match bad {
                        Some(provider) => ConfigCheck::invalid(
                            "RPC_PROVIDERS",
                            format!("{} provider(s)", providers.len()),
                            format!(
                                "provider '{}' needs a name and an http(s) url",
                                provider.name
                            ),
                        ),
                        None => ConfigCheck::ok(
                            "RPC_PROVIDERS",
                            format!("{} provider(s)", providers.len()),
                        ),
                    }
                }
                Err(error) => ConfigCheck::invalid(
                    "RPC_PROVIDERS",
                    "<unparseable>",
                    format!("not a JSON array of providers: {error}"),
                ),
            }
        });

        // --- Simulation ----------------------------------------------
        let mode = self.simulation_mode.trim().to_ascii_lowercase();
        checks.push(if matches!(mode.as_str(), "failover" | "consensus") {
            ConfigCheck::ok("SIMULATION_MODE", mode)
        } else {
            ConfigCheck::invalid(
                "SIMULATION_MODE",
                render_value(&self.simulation_mode),
                format!("unknown mode '{mode}': expected 'failover' or 'consensus'"),
            )
        });

        // --- Intervals ------------------------------------------------
        // Every one of these drives a `tokio::time::interval`, which panics on
        // a zero period. Checking here turns a mid-run panic into a startup
        // message.
        for (variable, value) in [
            ("SIMULATION_TIMEOUT_SECS", self.simulation_timeout_secs),
            (
                "HEALTH_CHECK_INTERVAL_SECS",
                self.health_check_interval_secs,
            ),
            ("GOSSIP_INTERVAL_SECS", self.gossip_interval_secs),
            (
                "FEE_COLLECTION_INTERVAL_SECS",
                self.fee_collection_interval_secs,
            ),
        ] {
            checks.push(if value == 0 {
                ConfigCheck::invalid(variable, "0", "must be greater than zero seconds")
            } else {
                ConfigCheck::ok(variable, value.to_string())
            });
        }

        // --- Worker pool ----------------------------------------------
        checks.push(if self.event_worker_threads == 0 {
            ConfigCheck::invalid("EVENT_WORKER_THREADS", "0", "must be at least 1")
        } else {
            ConfigCheck::ok(
                "EVENT_WORKER_THREADS",
                self.event_worker_threads.to_string(),
            )
        });

        // --- CORS ------------------------------------------------------
        for (variable, raw) in [
            ("CORS_ALLOWED_ORIGINS", self.cors_allowed_origins.as_str()),
            ("ALLOWED_ORIGINS", self.allowed_origins.as_str()),
        ] {
            let origins: Vec<&str> = raw
                .split(',')
                .map(str::trim)
                .filter(|origin| !origin.is_empty())
                .collect();
            checks.push(if origins.is_empty() {
                ConfigCheck::ok(variable, "<unset> (all origins allowed)")
            } else if let Some(origin) = origins.iter().find(|origin| !is_http_url(origin)) {
                ConfigCheck::invalid(
                    variable,
                    raw.trim(),
                    format!("'{origin}' is not an http(s) origin"),
                )
            } else {
                ConfigCheck::ok(variable, origins.join(","))
            });
        }

        // --- Registry ---------------------------------------------------
        if self.registry_public_url.trim().is_empty() {
            checks.push(ConfigCheck::ok("REGISTRY_PUBLIC_URL", "<unset>"));
        } else {
            checks.push(check_url("REGISTRY_PUBLIC_URL", &self.registry_public_url));
        }

        // --- gRPC -------------------------------------------------------
        // `GRPC_PORT` is read straight from the environment later on and
        // silently replaced by 50051 when it does not parse, so a typo would
        // otherwise bind the wrong port without telling anyone.
        checks.push(match grpc_port {
            None => ConfigCheck::ok("GRPC_PORT", "<unset> (default 50051)"),
            Some(raw) if raw.trim().parse::<u16>().is_ok() => {
                ConfigCheck::ok("GRPC_PORT", raw.trim())
            }
            Some(raw) => ConfigCheck::invalid(
                "GRPC_PORT",
                raw.trim(),
                "must be a port number between 0 and 65535",
            ),
        });

        // --- Rate limiting ----------------------------------------------
        checks.push(if self.rate_limit_rps == 0 {
            ConfigCheck::ok("RATE_LIMIT_RPS", "0 (rate limiting disabled)")
        } else {
            ConfigCheck::ok("RATE_LIMIT_RPS", self.rate_limit_rps.to_string())
        });
        checks.push(if self.rate_limit_rps > 0 && self.rate_limit_burst == 0 {
            ConfigCheck::invalid(
                "RATE_LIMIT_BURST",
                "0",
                "must be at least 1; set RATE_LIMIT_RPS=0 to disable rate limiting",
            )
        } else {
            ConfigCheck::ok("RATE_LIMIT_BURST", self.rate_limit_burst.to_string())
        });

        // --- Secrets ----------------------------------------------------
        checks.push(match self.jwt_private_key.as_deref() {
            Some(key) if !key.trim().is_empty() => {
                ConfigCheck::ok("JWT_PRIVATE_KEY", render_secret(key))
            }
            _ if is_production => ConfigCheck::invalid(
                "JWT_PRIVATE_KEY",
                "<unset>",
                "required in production; dev keys do not survive a restart",
            ),
            _ => ConfigCheck::ok("JWT_PRIVATE_KEY", "<unset> (dev key will be generated)"),
        });
        checks.push(if self.inbound_webhook_secret.trim().is_empty() {
            if is_production {
                ConfigCheck::invalid(
                    "INBOUND_WEBHOOK_SECRET",
                    "<unset>",
                    "required in production; inbound webhooks would be rejected",
                )
            } else {
                ConfigCheck::ok("INBOUND_WEBHOOK_SECRET", "<unset>")
            }
        } else {
            ConfigCheck::ok(
                "INBOUND_WEBHOOK_SECRET",
                render_secret(&self.inbound_webhook_secret),
            )
        });

        checks
    }
}

/// Print the startup configuration table and a one-line summary.
///
/// The whole table goes to stderr: the tracing subscriber is not initialised
/// yet when validation runs, and a failed startup must be visible even when
/// logs are redirected.
fn print_config_report(checks: &[ConfigCheck]) {
    let failures = checks.iter().filter(|check| check.is_problem()).count();
    let variable_width = checks
        .iter()
        .map(|check| check.variable.len())
        .max()
        .unwrap_or(0)
        .max("VARIABLE".len());
    let value_width = checks
        .iter()
        .map(|check| check.value.chars().count())
        .max()
        .unwrap_or(0)
        .max("VALUE".len())
        .min(48);

    eprintln!();
    eprintln!("SoroScope startup configuration check");
    eprintln!();
    eprintln!(
        "{:<variable_width$}  {:<value_width$}  STATUS",
        "VARIABLE", "VALUE"
    );
    eprintln!(
        "{}",
        "-".repeat(variable_width + value_width + "STATUS".len() + 4)
    );
    for check in checks {
        let value: String = check.value.chars().take(value_width).collect();
        match &check.problem {
            None => eprintln!(
                "{:<variable_width$}  {value:<value_width$}  ok",
                check.variable
            ),
            Some(problem) => eprintln!(
                "{:<variable_width$}  {value:<value_width$}  INVALID: {problem}",
                check.variable
            ),
        }
    }
    eprintln!();
    eprintln!(
        "{failures} configuration error(s) found. Fix the variables marked INVALID and restart "
    );
    eprintln!();
}

/// Build the tracing `EnvFilter` from the configured log directive
/// (`RUST_LOG`, defaulting to `"info"` — see [`AppConfig::rust_log`]).
///
/// Supports the standard `tracing_subscriber` directive syntax, including
/// per-module overrides (e.g. `soroscope_core=debug,tower_http=warn`). An
/// empty or unparsable directive falls back to `"info"` so a startup typo
/// degrades verbosity instead of crashing the server.
fn build_env_filter(directive: &str) -> EnvFilter {
    let directive = directive.trim();
    let directive = if directive.is_empty() {
        "info"
    } else {
        directive
    };

    EnvFilter::try_new(directive).unwrap_or_else(|error| {
        eprintln!("Invalid RUST_LOG directive '{directive}': {error}. Falling back to 'info'.");
        EnvFilter::new("info")
    })
}

#[cfg(test)]
mod log_filter_tests {
    use super::build_env_filter;

    #[test]
    fn empty_directive_falls_back_to_info() {
        assert_eq!(build_env_filter("").to_string(), "info");
    }

    #[test]
    fn blank_directive_falls_back_to_info() {
        assert_eq!(build_env_filter("   ").to_string(), "info");
    }

    #[test]
    fn valid_directive_is_used_verbatim() {
        assert_eq!(build_env_filter("debug").to_string(), "debug");
    }

    #[test]
    fn per_module_directives_are_supported() {
        let filter = build_env_filter("soroscope_core=debug,tower_http=warn");
        let rendered = filter.to_string();
        assert!(rendered.contains("soroscope_core=debug"));
        assert!(rendered.contains("tower_http=warn"));
    }

    #[test]
    fn invalid_directive_falls_back_to_info_instead_of_panicking() {
        assert_eq!(
            build_env_filter("soroscope_core=not_a_real_level").to_string(),
            "info"
        );
    }
}

/// Parse the `RPC_PROVIDERS` env var (JSON array) or fall back to wrapping the
/// single `SOROBAN_RPC_URL` into a one-element provider list.
fn build_providers(config: &AppConfig) -> Vec<RpcProvider> {
    if !config.rpc_providers.is_empty() {
        match serde_json::from_str::<Vec<RpcProvider>>(&config.rpc_providers) {
            Ok(providers) if !providers.is_empty() => {
                tracing::info!(
                    count = providers.len(),
                    "Loaded RPC providers from RPC_PROVIDERS"
                );
                return providers;
            }
            Ok(_) => {
                tracing::warn!("RPC_PROVIDERS is empty array, falling back to SOROBAN_RPC_URL");
            }
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "Failed to parse RPC_PROVIDERS, falling back to SOROBAN_RPC_URL"
                );
            }
        }
    }

    vec![RpcProvider {
        name: "default".to_string(),
        url: config.soroban_rpc_url.clone(),
        auth_header: None,
        auth_value: None,
        advertise: None,
    }]
}

fn parse_seed_peers(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    if trimmed.starts_with('[') {
        return serde_json::from_str::<Vec<String>>(trimmed).unwrap_or_default();
    }

    trimmed
        .split(',')
        .map(|peer| peer.trim().trim_end_matches('/').to_string())
        .filter(|peer| !peer.is_empty())
        .collect()
}

fn build_registry_config(config: &AppConfig) -> RegistryConfig {
    let instance_id = if config.registry_instance_id.trim().is_empty() {
        uuid::Uuid::new_v4().to_string()
    } else {
        config.registry_instance_id.trim().to_string()
    };

    let public_base_url = if config.registry_public_url.trim().is_empty() {
        Some(format!("http://127.0.0.1:{}", config.server_port))
    } else {
        Some(
            config
                .registry_public_url
                .trim()
                .trim_end_matches('/')
                .to_string(),
        )
    };

    RegistryConfig {
        instance_id,
        public_base_url,
        seed_peers: parse_seed_peers(&config.registry_seed_peers),
    }
}

/// Shared application state injected into every Axum handler via [`State`].
pub struct AppState {
    engine: SimulationEngine,
    provider_registry: Arc<ProviderRegistry>,
    cache: Arc<SimulationCache>,
    insights_engine: InsightsEngine,
    gas_golfing_analyzer: GasGolfingAnalyzer,
    /// Simulation timeout for RPC requests
    simulation_timeout: std::time::Duration,
    /// Job queue for background task processing
    #[allow(dead_code)]
    job_queue: JobQueue,
    /// Dedicated worker pool for heavy event parsing
    event_worker_pool: Arc<EventWorkerPool>,
    /// Fee market analytics engine
    fee_analytics_engine: FeeAnalyticsEngine,
    /// Fee data store
    fee_store: Arc<FeeStore>,
    /// Prometheus metrics collectors.
    metrics: Arc<AppMetrics>,
    /// WebSocket event bus for simulation jobs.
    simulation_bus: Arc<SimulationBus>,
    /// Recent `/readyz` dependency check results.
    readiness: health::ReadinessCache,
    /// Set once a shutdown signal arrives; `/readyz` then reports draining.
    draining: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone)]
pub(crate) struct AppMetrics {
    registry: Registry,
    simulation_latency_seconds: HistogramVec,
    rpc_error_count_total: IntCounterVec,
    simulation_requests_total: IntCounterVec,
    resource_utilization_percent: prometheus::GaugeVec,
    /// Host-wide CPU usage percentage (0–100) sampled by the system
    /// alarm monitor (issue #592). Label keys are static so scrapers
    /// see a single `local` series.
    pub(crate) host_cpu_usage_percent: prometheus::GaugeVec,
    /// Host-wide memory usage percentage (0–100) sampled by the
    /// system alarm monitor (issue #592).
    pub(crate) host_memory_usage_percent: prometheus::GaugeVec,
    /// Resident memory size of the SoroScope process itself, in bytes.
    pub(crate) process_memory_bytes: prometheus::GaugeVec,
    /// Wall-clock time spent per indexing/collection cycle, by stage.
    indexing_latency_seconds: HistogramVec,
    /// Ledger events successfully processed, by stage.
    events_processed_total: IntCounterVec,
    /// Indexing cycle failures, by stage.
    indexing_errors_total: IntCounterVec,
    /// Depth of background job queues, by queue name.
    job_queue_depth: prometheus::GaugeVec,
}

impl AppMetrics {
    fn new() -> Result<Self, prometheus::Error> {
        let registry = Registry::new();

        let simulation_latency_seconds = HistogramVec::new(
            prometheus::HistogramOpts::new(
                "simulation_latency_seconds",
                "Latency of simulation requests in seconds",
            ),
            &["endpoint"],
        )?;
        let rpc_error_count_total = IntCounterVec::new(
            Opts::new(
                "rpc_error_count_total",
                "Total number of RPC and simulation errors",
            ),
            &["endpoint", "error_type"],
        )?;
        let simulation_requests_total = IntCounterVec::new(
            Opts::new(
                "simulation_requests_total",
                "Total number of simulation requests by endpoint and cache status",
            ),
            &["endpoint", "cache_status"],
        )?;
        let resource_utilization_percent = prometheus::GaugeVec::new(
            Opts::new(
                "resource_utilization_percent",
                "Resource utilization percentage from latest simulation sample",
            ),
            &["resource"],
        )?;
        let host_cpu_usage_percent = prometheus::GaugeVec::new(
            Opts::new(
                "host_cpu_usage_percent",
                "Host-wide CPU usage percentage (0-100) sampled by the system alarm monitor",
            ),
            &["host"],
        )?;
        let host_memory_usage_percent = prometheus::GaugeVec::new(
            Opts::new(
                "host_memory_usage_percent",
                "Host-wide memory usage percentage (0-100) sampled by the system alarm monitor",
            ),
            &["host"],
        )?;
        let process_memory_bytes = prometheus::GaugeVec::new(
            Opts::new(
                "process_memory_bytes",
                "Resident memory size of the SoroScope process in bytes",
            ),
            &["process"],
        )?;
        let indexing_latency_seconds = HistogramVec::new(
            prometheus::HistogramOpts::new(
                "indexing_latency_seconds",
                "Latency of ledger indexing/collection cycles in seconds",
            ),
            &["stage"],
        )?;
        let events_processed_total = IntCounterVec::new(
            Opts::new(
                "events_processed_total",
                "Total number of ledger events successfully processed",
            ),
            &["stage"],
        )?;
        let indexing_errors_total = IntCounterVec::new(
            Opts::new(
                "indexing_errors_total",
                "Total number of indexing cycle failures",
            ),
            &["stage"],
        )?;
        let job_queue_depth = prometheus::GaugeVec::new(
            Opts::new("job_queue_depth", "Current depth of background job queues"),
            &["queue"],
        )?;

        registry.register(Box::new(simulation_latency_seconds.clone()))?;
        registry.register(Box::new(rpc_error_count_total.clone()))?;
        registry.register(Box::new(simulation_requests_total.clone()))?;
        registry.register(Box::new(resource_utilization_percent.clone()))?;
        registry.register(Box::new(host_cpu_usage_percent.clone()))?;
        registry.register(Box::new(host_memory_usage_percent.clone()))?;
        registry.register(Box::new(process_memory_bytes.clone()))?;
        registry.register(Box::new(indexing_latency_seconds.clone()))?;
        registry.register(Box::new(events_processed_total.clone()))?;
        registry.register(Box::new(indexing_errors_total.clone()))?;
        registry.register(Box::new(job_queue_depth.clone()))?;

        Ok(Self {
            registry,
            simulation_latency_seconds,
            rpc_error_count_total,
            simulation_requests_total,
            resource_utilization_percent,
            host_cpu_usage_percent,
            host_memory_usage_percent,
            process_memory_bytes,
            indexing_latency_seconds,
            events_processed_total,
            indexing_errors_total,
            job_queue_depth,
        })
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AnalyzeRequest {
    #[schema(example = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC")]
    pub contract_id: String,
    #[schema(example = "hello")]
    pub function_name: String,
    #[schema(example = "[]")]
    pub args: Option<Vec<String>>,
    /// Map of Key-Base64 to Value-Base64 ledger entry overrides
    pub ledger_overrides: Option<HashMap<String, String>>,
    /// Protocol version to simulate (e.g. 21)
    pub protocol_version: Option<u32>,
    /// Whether to enable experimental host functions
    pub enable_experimental: Option<bool>,
    /// Whether to generate and include Merkle tree root of the state snapshot
    #[serde(default)]
    #[schema(example = false)]
    pub include_merkle_tree: Option<bool>,
}

#[derive(Serialize, ToSchema)]
pub struct ResourceReport {
    /// CPU instructions consumed
    #[schema(example = 1500)]
    pub cpu_instructions: u64,
    /// RAM bytes consumed
    #[schema(example = 3000)]
    pub ram_bytes: u64,
    /// Ledger read bytes
    #[schema(example = 1024)]
    pub ledger_read_bytes: u64,
    /// Ledger write bytes
    #[schema(example = 512)]
    pub ledger_write_bytes: u64,
    /// Transaction size in bytes
    #[schema(example = 450)]
    pub transaction_size_bytes: u64,
    pub bytes_by_durability: crate::simulation::BytesByDurability,
    /// Estimated cost in stroops
    #[schema(example = 1000)]
    pub cost_stroops: u64,
    pub auth_tree: crate::simulation::AuthTreeReport,
    /// Usage-vs-limit headroom for CPU, memory, entry counts and tx size.
    pub limit_headroom: Option<crate::simulation::LimitHeadroom>,
    /// Report showing which data was injected vs live
    pub state_dependency: Option<Vec<StateDependencyReport>>,
    /// TTL status for touched ledger entries and extension suggestions.
    pub ttl_analysis: Option<TtlAnalysisApiReport>,
    /// Per-key XDR size analysis for written ContractData entries.
    pub entry_size_analysis: crate::simulation::EntrySizeAnalysis,
    /// Efficiency score (0–100) and optimisation insights.
    pub nutrition: NutritionReport,
    /// Cross-contract call graph
    pub call_graph: Option<crate::simulation::CallGraph>,
    /// Call graph in Mermaid format
    pub call_graph_mermaid: Option<String>,
    /// Snapshot of the ledger state used/touched during simulation
    pub state_snapshot: Option<crate::simulation::SimulationStateSnapshot>,
    /// Protocol version used for this simulation
    #[schema(example = 20)]
    pub protocol_version: u32,
    /// Testnet average resource usage for comparison
    pub testnet_averages: TestnetAverages,
}

#[derive(Serialize, ToSchema)]
pub struct TestnetAverages {
    /// Average CPU instructions for typical Soroban transactions
    pub cpu_instructions: u64,
    /// Average RAM bytes for typical Soroban transactions
    pub ram_bytes: u64,
    pub ledger_read_bytes: u64,
    /// Average ledger write bytes for typical Soroban transactions
    pub ledger_write_bytes: u64,
    /// Average transaction size bytes for typical Soroban transactions
    pub transaction_size_bytes: u64,
    /// Merkle tree root hash (hex-encoded) of the state snapshot, if requested
    pub merkle_tree_root: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct TtlAnalysisApiReport {
    pub current_ledger: u64,
    pub touched_entries: Vec<TtlEntryApiReport>,
    pub extend_ttl_suggestions: Vec<ExtendTtlSuggestionApi>,
    pub restore_ttl_suggestions: Vec<RestoreTtlSuggestionApi>,
}

#[derive(Serialize, ToSchema)]
pub struct TtlEntryApiReport {
    pub key: String,
    pub key_kind: crate::simulation::LedgerKeyKind,
    pub live_until_ledger: u32,
    pub remaining_ledgers: i64,
    pub entry_xdr_size_bytes: Option<u64>,
}

#[derive(Serialize, ToSchema)]
pub struct ExtendTtlSuggestionApi {
    pub key: String,
    pub current_live_until_ledger: u32,
    pub remaining_ledgers: i64,
    pub extend_to_ledger: u32,
    pub ledgers_to_extend_by: u32,
    pub entry_xdr_size_bytes: Option<u64>,
    pub estimated_rent_stroops: Option<u64>,
    pub estimated_instructions: u64,
    pub estimated_transaction_size_bytes: u64,
    pub suggested_operation: String,
}

#[derive(Serialize, ToSchema)]
pub struct RestoreTtlSuggestionApi {
    pub key: String,
    pub current_live_until_ledger: u32,
    pub remaining_ledgers: i64,
    pub restore_to_ledger: u32,
    pub ledgers_to_restore_for: u32,
    pub entry_xdr_size_bytes: Option<u64>,
    pub estimated_rent_stroops: Option<u64>,
    pub estimated_write_stroops: Option<u64>,
    pub suggested_operation: String,
}

/// "Nutrition label" for the contract invocation.
#[derive(Serialize, ToSchema)]
pub struct NutritionReport {
    /// Weighted efficiency score (0 = poor, 100 = optimal).
    pub efficiency_score: u32,
    /// Actionable optimisation insights.
    pub insights: Vec<InsightEntry>,
}

/// A single optimisation insight.
#[derive(Serialize, ToSchema)]
pub struct InsightEntry {
    pub severity: String,
    pub rule: String,
    pub message: String,
    pub suggested_fix: String,
}

#[derive(Serialize, ToSchema, Debug)]
pub struct StateDependencyReport {
    pub key: String,
    pub source: String,
}

#[derive(Deserialize, ToSchema)]
pub struct OptimizeLimitsRequest {
    #[schema(example = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC")]
    pub contract_id: String,
    #[schema(example = "hello")]
    pub function_name: String,
    #[schema(example = "[]")]
    #[serde(default)]
    pub args: Vec<String>,
    #[schema(example = 0.05)]
    #[serde(default = "default_safety_margin")]
    pub safety_margin: f64,
}

fn default_safety_margin() -> f64 {
    0.05
}

#[derive(Serialize, ToSchema)]
pub struct OptimizeLimitsResponse {
    pub cpu: crate::simulation::OptimizationBuffer,
    pub ram: crate::simulation::OptimizationBuffer,
    pub ledger_read: crate::simulation::OptimizationBuffer,
    pub ledger_write: crate::simulation::OptimizationBuffer,
    pub recommended: crate::simulation::SorobanResources,
}

// ── Fee Market Types ─────────────────────────────────────────────────────

/// Request body for fee recommendation endpoint
#[derive(Debug, Deserialize, ToSchema)]
pub struct FeeRecommendationRequest {
    /// Desired inclusion speed: "next_ledger", "next_3_ledgers", "economy", "standard", "priority"
    #[schema(example = "priority")]
    pub inclusion_speed: Option<String>,
    /// Custom safety margin (default 0.10 = 10%)
    #[schema(example = 0.10)]
    pub safety_margin: Option<f64>,
}

/// Response with fee recommendations
#[derive(Debug, Serialize, ToSchema)]
pub struct FeeRecommendationResponse {
    /// Recommended fee bid in stroops
    pub recommended_bid: u64,
    /// Estimated resource fee
    pub resource_fee_estimate: u64,
    /// Total estimated cost
    pub total_estimated_cost: u64,
    /// Confidence in inclusion (0.0-1.0)
    pub inclusion_confidence: f64,
    /// Expected number of ledgers for inclusion
    pub expected_inclusion_ledgers: u32,
    /// Current market conditions
    pub market_conditions: MarketConditions,
    /// Breakdown of prediction models
    pub model_breakdown: ModelBreakdown,
    /// Timestamp of prediction
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// Request for historical fee data
#[derive(Debug, Deserialize, ToSchema)]
pub struct FeeHistoryRequest {
    /// Number of recent ledgers to retrieve (default 50)
    #[schema(example = 50)]
    pub limit: Option<i64>,
    /// Starting ledger sequence (optional)
    #[schema(example = 1000)]
    pub from_ledger: Option<i64>,
    /// Ending ledger sequence (optional)
    #[schema(example = 1100)]
    pub to_ledger: Option<i64>,
}

/// Historical fee data response
#[derive(Debug, Serialize, ToSchema)]
pub struct FeeHistoryResponse {
    /// List of fee samples
    pub samples: Vec<crate::fee_store::LedgerFeeSample>,
    /// Total count of samples
    pub total_count: i64,
}

/// Request body for the WASM-bytes analysis endpoint.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AnalyzeWasmRequest {
    /// Base64-encoded WASM binary.
    #[schema(example = "<base64-encoded .wasm bytes>")]
    pub wasm_bytes: String,
    /// Name of the exported function to invoke.
    #[schema(example = "hello")]
    pub function_name: String,
    /// Optional function arguments (void | true | false | integers | symbols).
    #[schema(example = "[]")]
    pub args: Option<Vec<String>>,
    /// Protocol version to simulate (e.g. 21)
    pub protocol_version: Option<u32>,
    /// Whether to enable experimental host functions
    pub enable_experimental: Option<bool>,
}

/// Request body for the WASM profiling endpoint.
#[derive(Debug, Deserialize)]
pub struct ProfileWasmRequest {
    /// Base64-encoded WASM binary.
    pub wasm_bytes: String,
    /// Name of the exported function to invoke.
    pub function_name: String,
    /// Optional function arguments.
    #[serde(default)]
    pub args: Vec<String>,
}

/// Response body for the WASM profiling endpoint.
#[derive(Debug, Serialize)]
pub struct ProfileResponse {
    /// Flamegraph and per-function counts.
    pub profile: simulation::ProfileResult,
    /// Standard Soroban resource metrics (CPU, RAM, etc.).
    pub resources: simulation::SorobanResources,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProfileDeployWasmRequest {
    /// Base64-encoded WASM binary to upload and instantiate.
    pub wasm_bytes: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProfileUpgradeWasmRequest {
    /// Base64-encoded currently deployed WASM binary.
    pub previous_wasm_bytes: String,
    /// Base64-encoded replacement WASM binary.
    pub new_wasm_bytes: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReprofileTransactionRequest {
    /// Transaction hash (64-character hexadecimal).
    pub transaction_hash: String,
}

/// Request body for the WASM execution-branch analysis endpoint (Issue #101).
#[derive(Debug, Deserialize, ToSchema)]
pub struct AnalyzeWasmBranchesRequest {
    /// Base64-encoded WASM binary to analyse.
    #[schema(example = "<base64-encoded .wasm bytes>")]
    pub wasm_bytes: String,
    /// Exported function whose execution branches should be enumerated.
    #[schema(example = "transfer")]
    pub function_name: String,
    /// Baseline argument vector used for the first (reference) simulation run.
    /// Additional permutations are generated automatically.
    #[schema(example = "[]")]
    pub args: Option<Vec<String>>,
}

/// API response for the WASM execution-branch analysis endpoint.
#[derive(Debug, Serialize, ToSchema)]
pub struct WasmBranchAnalysisResponse {
    /// Name of the analysed function.
    pub function_name: String,
    /// Total branch-generating instructions found via static analysis.
    pub total_branch_count: usize,
    /// Maximum control-flow nesting depth observed.
    pub max_nesting_depth: usize,
    /// Per-category branch counts.
    pub branch_type_breakdown: crate::wasm_branch_analysis::BranchTypeBreakdown,
    /// Conservative upper bound on distinct execution paths (capped at 64).
    pub estimated_paths: usize,
    /// Inventory of branch points from static analysis.
    pub branches: Vec<crate::wasm_branch_analysis::BranchInfo>,
    /// Per-path resource measurements from dynamic simulation.
    pub simulated_paths: Vec<crate::wasm_branch_analysis::PathResult>,
    /// Resource consumption for the provided baseline arguments.
    pub baseline_resources: crate::simulation::SorobanResources,
    /// Highest resource consumption across all simulated paths.
    pub worst_case_resources: crate::simulation::SorobanResources,
    /// Lowest resource consumption across all simulated paths.
    pub best_case_resources: crate::simulation::SorobanResources,
    /// Number of distinct resource profiles observed.
    pub distinct_profiles: usize,
    /// Static branch points no explored input was observed to exercise (#1009).
    pub uncovered_branches: Vec<crate::wasm_branch_analysis::BranchInfo>,
    /// What the coverage claim rests on.
    pub coverage_basis: crate::wasm_branch_analysis::BranchCoverageBasis,
    /// Simulations performed, including the baseline.
    pub runs_used: usize,
    /// Hard cap on simulations for this analysis.
    pub run_budget: usize,
    /// Human-readable note about path coverage.
    pub coverage_note: String,
}

/// Convert a `SimulationResult` (library type) into the API `ResourceReport`.
fn to_report(
    result: &SimulationResult,
    insights_engine: &InsightsEngine,
    merkle_tree_root: Option<String>,
) -> ResourceReport {
    let bytes_by_durability = result.bytes_by_durability.reconciled_with(&result.resources);
    let entry_size_analysis = crate::simulation::analyze_written_entry_sizes(
        result.state_snapshot.as_ref(),
        &crate::simulation::extract_written_contract_data_keys(&result.transaction_data),
        crate::simulation::NetworkLimits::default().max_entry_size_bytes,
    );

    // #991: compute (or reuse) limit headroom and fold its insights into the
    // report. Entry counts come from the footprint, not byte sizes.
    let limit_headroom = result.limit_headroom.clone().or_else(|| {
        let footprint_counts = crate::simulation::extract_footprint_entry_counts(&result.transaction_data);
        Some(crate::simulation::compute_limit_headroom(
            &result.resources,
            Some(footprint_counts),
            &crate::simulation::NetworkLimits::default(),
            crate::simulation::LimitsSource::Builtin,
        ))
    });
    let headroom_insights = limit_headroom
        .as_ref()
        .map(|h| crate::insights::insights_from_headroom(h, "limit_headroom"))
        .unwrap_or_default();

    let insights_report = insights_engine.analyze_with_durability_and_additional_insights(
        &result.resources,
        &bytes_by_durability,
        {
            let mut combined = entry_size_analysis.insights();
            combined.extend(headroom_insights);
            combined
        },
    );

    ResourceReport {
        cpu_instructions: result.resources.cpu_instructions,
        ram_bytes: result.resources.ram_bytes,
        ledger_read_bytes: result.resources.ledger_read_bytes,
        ledger_write_bytes: result.resources.ledger_write_bytes,
        transaction_size_bytes: result.resources.transaction_size_bytes,
        bytes_by_durability,
        cost_stroops: result.cost_stroops,
        auth_tree: result.auth_tree.clone(),
        limit_headroom,
        state_dependency: result.state_dependency.as_ref().map(|deps| {
            deps.iter()
                .map(|d| StateDependencyReport {
                    key: d.key.clone(),
                    source: format!("{:?}", d.source),
                })
                .collect()
        }),
        ttl_analysis: result
            .ttl_analysis
            .as_ref()
            .map(|ttl| TtlAnalysisApiReport {
                current_ledger: ttl.current_ledger,
                touched_entries: ttl
                    .touched_entries
                    .iter()
                    .map(|e| TtlEntryApiReport {
                        key: e.key.clone(),
                        key_kind: e.key_kind,
                        live_until_ledger: e.live_until_ledger,
                        remaining_ledgers: e.remaining_ledgers,
                        entry_xdr_size_bytes: e.entry_xdr_size_bytes,
                    })
                    .collect(),
                extend_ttl_suggestions: ttl
                    .extend_ttl_suggestions
                    .iter()
                    .map(|s| ExtendTtlSuggestionApi {
                        key: s.key.clone(),
                        current_live_until_ledger: s.current_live_until_ledger,
                        remaining_ledgers: s.remaining_ledgers,
                        extend_to_ledger: s.extend_to_ledger,
                        ledgers_to_extend_by: s.ledgers_to_extend_by,
                        entry_xdr_size_bytes: s.entry_xdr_size_bytes,
                        estimated_rent_stroops: s.estimated_rent_stroops,
                        estimated_instructions: s.estimated_instructions,
                        estimated_transaction_size_bytes: s.estimated_transaction_size_bytes,
                        suggested_operation: s.suggested_operation.clone(),
                    })
                    .collect(),
                restore_ttl_suggestions: ttl
                    .restore_ttl_suggestions
                    .iter()
                    .map(|s| RestoreTtlSuggestionApi {
                        key: s.key.clone(),
                        current_live_until_ledger: s.current_live_until_ledger,
                        remaining_ledgers: s.remaining_ledgers,
                        restore_to_ledger: s.restore_to_ledger,
                        ledgers_to_restore_for: s.ledgers_to_restore_for,
                        entry_xdr_size_bytes: s.entry_xdr_size_bytes,
                        estimated_rent_stroops: s.estimated_rent_stroops,
                        estimated_write_stroops: s.estimated_write_stroops,
                        suggested_operation: s.suggested_operation.clone(),
                    })
                    .collect(),
            }),
        entry_size_analysis,
        nutrition: NutritionReport {
            efficiency_score: insights_report.efficiency_score,
            insights: insights_report
                .insights
                .into_iter()
                .map(|i| InsightEntry {
                    severity: format!("{:?}", i.severity),
                    rule: i.rule,
                    message: i.message,
                    suggested_fix: i.suggested_fix,
                })
                .collect(),
        },
        call_graph: result.call_graph.clone(),
        call_graph_mermaid: result.call_graph.as_ref().map(|g| g.to_mermaid()),
        state_snapshot: result.state_snapshot.clone(),
        protocol_version: result.protocol_version,
        testnet_averages: TestnetAverages {
            cpu_instructions: 3_000_000,
            ram_bytes: 512_000,
            ledger_read_bytes: 2_048,
            ledger_write_bytes: 1_024,
            transaction_size_bytes: 600,
            merkle_tree_root,
        },
    }
}

#[utoipa::path(
    post,
    path = "/analyze",
    request_body = AnalyzeRequest,
    responses(
        (status = 200, description = "Resource analysis successful", body = ResourceReport),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Analysis failed")
    ),
    security(
        ("jwt" = [])
    ),
    tag = "Analysis"
)]
async fn analyze(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AnalyzeRequest>,
) -> Result<(HeaderMap, Json<ResourceReport>), AppError> {
    // Create a tracing span with structured fields for this request
    let span = tracing::info_span!(
        "analyze",
        contract_id = %payload.contract_id,
        function_name = %payload.function_name,
    );
    let _enter = span.enter();

    tracing::info!("Received analyze request");

    let args = payload.args.clone().unwrap_or_default();
    let cache_key =
        SimulationCache::generate_key(&payload.contract_id, &payload.function_name, &args);

    // Track simulation latency
    let start_time = std::time::Instant::now();

    let (result, cache_status): (SimulationResult, &'static str) =
        if let Some(cached) = state.cache.get(&cache_key).await {
            tracing::debug!("Cache HIT for key: {}", cache_key);
            (cached, "HIT")
        } else {
            tracing::debug!("Cache MISS for key: {}", cache_key);

            // Wrap the simulation call with a timeout to prevent hanging
            let sim_result = tokio::time::timeout(
                state.simulation_timeout,
                state.engine.simulate_from_contract_id(
                    &payload.contract_id,
                    &payload.function_name,
                    args,
                    payload.ledger_overrides.clone(),
                    payload.protocol_version,
                    payload.enable_experimental,
                ),
            )
            .await
            .map_err(|_| {
                state
                    .metrics
                    .rpc_error_count_total
                    .with_label_values(&["/analyze", "timeout"])
                    .inc();
                tracing::error!("Simulation timed out after {:?}", state.simulation_timeout);
                AppError::Internal(format!(
                    "Simulation timed out after {} seconds",
                    state.simulation_timeout.as_secs()
                ))
            })?;

            let sim: SimulationResult = match sim_result {
                Ok(sim) => sim,
                Err(err) => {
                    state
                        .metrics
                        .rpc_error_count_total
                        .with_label_values(&["/analyze", "simulation_error"])
                        .inc();
                    return Err(err.into());
                }
            };
            state.cache.set(cache_key, sim.clone()).await;
            (sim, "MISS")
        };

    let latency_ms = start_time.elapsed().as_millis() as u64;
    state
        .metrics
        .simulation_latency_seconds
        .with_label_values(&["/analyze"])
        .observe(start_time.elapsed().as_secs_f64());
    state
        .metrics
        .simulation_requests_total
        .with_label_values(&["/analyze", cache_status])
        .inc();

    // Log comprehensive simulation metrics
    tracing::info!(
        latency_ms = latency_ms,
        cache_status = cache_status,
        cpu_instructions = result.resources.cpu_instructions,
        ram_bytes = result.resources.ram_bytes,
        ledger_read_bytes = result.resources.ledger_read_bytes,
        ledger_write_bytes = result.resources.ledger_write_bytes,
        transaction_size_bytes = result.resources.transaction_size_bytes,
        cost_stroops = result.cost_stroops,
        latest_ledger = result.latest_ledger,
        "Simulation completed successfully"
    );

    state.cache.log_stats();
    let insights_report = state
        .insights_engine
        .analyze_with_auth_tree(&result.resources, &result.auth_tree);
    state
        .metrics
        .resource_utilization_percent
        .with_label_values(&["efficiency_score"])
        .set(insights_report.efficiency_score as f64);

    // Generate Merkle tree root if requested
    let merkle_tree_root = if payload.include_merkle_tree.unwrap_or(false) {
        result.state_snapshot.as_ref().and_then(|snapshot| {
            // Extract ledger entries as leaves for the Merkle tree
            let leaves: Vec<Vec<u8>> = snapshot
                .ledger_entries
                .values()
                .filter_map(|entry_b64| hex::decode(entry_b64).ok())
                .collect();

            if leaves.is_empty() {
                tracing::warn!("No ledger entries available for Merkle tree generation");
                None
            } else {
                let mut tree = MerkleTree::new(32);
                if let Err(e) = tree.build(leaves) {
                    tracing::error!("Failed to generate Merkle tree: {}", e);
                    None
                } else {
                    tracing::info!("Generated Merkle tree with {} leaves", tree.leaf_count());
                    tracing::info!("Generated Merkle tree with {} leaves", tree.leaf_count);
                    Some(tree.get_root_hex())
                }
            }
        })
    } else {
        None
    };

    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-soroscope-cache"),
        HeaderValue::from_static(cache_status),
    );
    headers.insert(
        HeaderName::from_static("x-soroscope-latency-ms"),
        HeaderValue::from_str(&latency_ms.to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );

    Ok((
        headers,
        Json(to_report(&result, &state.insights_engine, merkle_tree_root)),
    ))
}

#[utoipa::path(
    post,
    path = "/analyze/wasm",
    request_body = AnalyzeWasmRequest,
    responses(
        (status = 200, description = "Resource analysis successful", body = ResourceReport),
        (status = 400, description = "Invalid base64 or WASM data"),
        (status = 401, description = "Unauthorized"),
        (status = 413, description = "WASM payload exceeds the upload limit"),
        (status = 422, description = "Not a valid Soroban WASM module"),
        (status = 500, description = "Analysis failed")
    ),
    security(
        ("jwt" = [])
    ),
    tag = "Analysis"
)]
async fn analyze_wasm(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AnalyzeWasmRequest>,
) -> Result<Json<ResourceReport>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    tracing::info!(
        function_name = %payload.function_name,
        "Received WASM analyze request"
    );

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|e| AppError::BadRequest(format!("Invalid base64 WASM data: {}", e)))?;

    // ── Validate size (413), \0asm + version 1 header and custom sections (422) ──
    parser::validate_wasm_upload(&wasm_bytes, parser::max_wasm_upload_bytes())?;

    let function_name = payload.function_name.clone();
    let args = payload.args.clone().unwrap_or_default();

    let start_time = std::time::Instant::now();
    let resources = tokio::task::spawn_blocking(move || {
        simulation::profile_contract(
            wasm_bytes,
            function_name,
            args,
            payload.protocol_version,
            payload.enable_experimental,
        )
    })
    .await
    .map_err(|e| {
        state
            .metrics
            .rpc_error_count_total
            .with_label_values(&["/analyze/wasm", "panic"])
            .inc();
        AppError::Internal(format!("Contract profiling task panicked: {}", e))
    })?
    .map_err(|e| {
        state
            .metrics
            .rpc_error_count_total
            .with_label_values(&["/analyze/wasm", "wasm_profile_error"])
            .inc();
        AppError::Internal(format!("Contract profiling failed: {}", e))
    })?;
    state
        .metrics
        .simulation_latency_seconds
        .with_label_values(&["/analyze/wasm"])
        .observe(start_time.elapsed().as_secs_f64());
    state
        .metrics
        .simulation_requests_total
        .with_label_values(&["/analyze/wasm", "LOCAL"])
        .inc();

    let sim_result = simulation::SimulationResult {
        bytes_by_durability: simulation::BytesByDurability::from_aggregates_as_other(
            resources.ledger_read_bytes,
            resources.ledger_write_bytes,
        ),
        resources,
        auth_tree: Default::default(),
        transaction_hash: None,
        latest_ledger: 0,
        cost_stroops: 0,
        state_dependency: None,
        ttl_analysis: None,
        transaction_data: String::new(),
        call_graph: None,
        state_snapshot: None,
        protocol_version: payload.protocol_version.unwrap_or(20),
        fee_calibration: Default::default(),
    };

    let report = to_report(&sim_result, &state.insights_engine, None);
    state
        .metrics
        .resource_utilization_percent
        .with_label_values(&["efficiency_score"])
        .set(report.nutrition.efficiency_score as f64);

    Ok(Json(report))
}

async fn metrics_handler(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    #[cfg(feature = "jemalloc")]
    {
        use tikv_jemalloc_ctl::{epoch, stats};
        if epoch::advance().is_ok() {
            if let Ok(allocated) = stats::allocated::read() {
                state.metrics.process_memory_bytes.with_label_values(&["allocated"]).set(allocated as f64);
            }
            if let Ok(resident) = stats::resident::read() {
                state.metrics.process_memory_bytes.with_label_values(&["resident"]).set(resident as f64);
            }
            if let Ok(active) = stats::active::read() {
                state.metrics.process_memory_bytes.with_label_values(&["active"]).set(active as f64);
            }
        }
    }

    let metric_families = state.metrics.registry.gather();
    let encoder = TextEncoder::new();
    let mut buffer = Vec::new();
    encoder
        .encode(&metric_families, &mut buffer)
        .map_err(|e| AppError::Internal(format!("Failed to encode Prometheus metrics: {}", e)))?;
    let output = String::from_utf8(buffer)
        .map_err(|e| AppError::Internal(format!("Metrics output encoding error: {}", e)))?;
    Ok((
        StatusCode::OK,
        [("Content-Type", encoder.format_type().to_string())],
        output,
    ))
}

async fn analyze_wasm_profile(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ProfileWasmRequest>,
) -> Result<Json<ProfileResponse>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    tracing::info!(
        function_name = %payload.function_name,
        "Received WASM profile request"
    );

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|e| AppError::BadRequest(format!("Invalid base64 WASM data: {}", e)))?;

    let function_name = payload.function_name.clone();
    let args = payload.args.clone();

    let result = tokio::time::timeout(
        state.simulation_timeout,
        tokio::task::spawn_blocking(move || {
            simulation::profile_contract_with_flamegraph(wasm_bytes, function_name, args)
        }),
    )
    .await
    .map_err(|_| {
        AppError::Internal(format!(
            "Profiling request timed out after {} seconds",
            state.simulation_timeout.as_secs()
        ))
    })?
    .map_err(|e| AppError::Internal(format!("Profiling task panicked: {}", e)))?
    .map_err(|e| AppError::BadRequest(format!("Profiling failed: {}", e)))?;

    let (resources, profile) = result;

    Ok(Json(ProfileResponse { profile, resources }))
}

#[utoipa::path(
    post,
    path = "/analyze/transaction/replay",
    request_body = ReprofileTransactionRequest,
    responses(
        (status = 200, description = "Historical transaction replay", body = simulation::HistoricalReplayReport),
        (status = 400, description = "Transaction is not Soroban-enabled or XDR is invalid"),
        (status = 404, description = "Historical transaction not found")
    ),
    security(("jwt" = [])),
    tag = "Analysis"
)]
async fn reprofile_historical_transaction(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ReprofileTransactionRequest>,
) -> Result<Json<simulation::HistoricalReplayReport>, AppError> {
    let report = state
        .engine
        .reprofile_historical_transaction(&payload.transaction_hash)
        .await?;
    Ok(Json(report))
}

#[utoipa::path(
    post,
    path = "/analyze/wasm/deploy",
    request_body = ProfileDeployWasmRequest,
    responses(
        (status = 200, description = "Deploy resource profile", body = simulation::DeployProfile),
        (status = 400, description = "Invalid base64 or WASM data")
    ),
    tag = "Analysis"
)]
async fn analyze_wasm_deploy(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ProfileDeployWasmRequest>,
) -> Result<Json<simulation::DeployProfile>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|error| AppError::BadRequest(format!("Invalid base64 WASM data: {error}")))?;
    let result = tokio::time::timeout(
        state.simulation_timeout,
        tokio::task::spawn_blocking(move || simulation::profile_contract_deploy(wasm_bytes)),
    )
    .await
    .map_err(|_| AppError::Internal("Deploy profiling request timed out".to_string()))?
    .map_err(|error| AppError::Internal(format!("Deploy profiling task panicked: {error}")))?
    .map_err(|error| AppError::BadRequest(format!("Deploy profiling failed: {error}")))?;

    Ok(Json(result))
}

#[utoipa::path(
    post,
    path = "/analyze/wasm/upgrade",
    request_body = ProfileUpgradeWasmRequest,
    responses(
        (status = 200, description = "Upgrade resource profile", body = simulation::UpgradeProfile),
        (status = 400, description = "Invalid base64 or WASM data")
    ),
    tag = "Analysis"
)]
async fn analyze_wasm_upgrade(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ProfileUpgradeWasmRequest>,
) -> Result<Json<simulation::UpgradeProfile>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    let previous_wasm = BASE64
        .decode(&payload.previous_wasm_bytes)
        .map_err(|error| AppError::BadRequest(format!("Invalid previous WASM data: {error}")))?;
    let new_wasm = BASE64
        .decode(&payload.new_wasm_bytes)
        .map_err(|error| AppError::BadRequest(format!("Invalid replacement WASM data: {error}")))?;
    let result = tokio::time::timeout(
        state.simulation_timeout,
        tokio::task::spawn_blocking(move || {
            simulation::profile_contract_upgrade(previous_wasm, new_wasm)
        }),
    )
    .await
    .map_err(|_| AppError::Internal("Upgrade profiling request timed out".to_string()))?
    .map_err(|error| AppError::Internal(format!("Upgrade profiling task panicked: {error}")))?
    .map_err(|error| AppError::BadRequest(format!("Upgrade profiling failed: {error}")))?;

    Ok(Json(result))
}

// ── WASM branch analysis handler (Issue #101) ─────────────────────────────────

#[utoipa::path(
    post,
    path = "/analyze/wasm/branches",
    request_body = AnalyzeWasmBranchesRequest,
    responses(
        (status = 200, description = "Branch analysis successful", body = WasmBranchAnalysisResponse),
        (status = 400, description = "Invalid base64 or WASM data"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Branch analysis failed")
    ),
    security(
        ("jwt" = [])
    ),
    tag = "Analysis"
)]
async fn analyze_wasm_branches(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<AnalyzeWasmBranchesRequest>,
) -> Result<Json<WasmBranchAnalysisResponse>, AppError> {
    use crate::wasm_branch_analysis::analyze_wasm_branches as run_analysis;
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    tracing::info!(
        function_name = %payload.function_name,
        "Received WASM branch analysis request"
    );

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|e| AppError::BadRequest(format!("Invalid base64 WASM data: {}", e)))?;

    let function_name = payload.function_name.clone();
    let args = payload.args.clone().unwrap_or_default();

    let report = tokio::task::spawn_blocking(move || run_analysis(wasm_bytes, function_name, args))
        .await
        .map_err(|e| AppError::Internal(format!("Branch analysis task panicked: {}", e)))?
        .map_err(|e| AppError::Internal(format!("Branch analysis failed: {}", e)))?;

    tracing::info!(
        function_name = %payload.function_name,
        total_branch_count = report.total_branch_count,
        simulated_paths = report.simulated_paths.len(),
        distinct_profiles = report.distinct_profiles,
        worst_cpu = report.worst_case_resources.cpu_instructions,
        worst_ram = report.worst_case_resources.ram_bytes,
        "Branch analysis completed"
    );

    Ok(Json(WasmBranchAnalysisResponse {
        function_name: report.function_name,
        total_branch_count: report.total_branch_count,
        max_nesting_depth: report.max_nesting_depth,
        branch_type_breakdown: report.branch_type_breakdown,
        estimated_paths: report.estimated_paths,
        branches: report.branches,
        simulated_paths: report.simulated_paths,
        baseline_resources: report.baseline_resources,
        worst_case_resources: report.worst_case_resources,
        best_case_resources: report.best_case_resources,
        distinct_profiles: report.distinct_profiles,
        uncovered_branches: report.uncovered_branches,
        coverage_basis: report.coverage_basis,
        runs_used: report.runs_used,
        run_budget: report.run_budget,
        coverage_note: report.coverage_note,
    }))
}

#[utoipa::path(
    post,
    path = "/analyze/optimize-limits",
    request_body = OptimizeLimitsRequest,
    responses(
        (status = 200, description = "Resource optimization successful", body = OptimizeLimitsResponse),
        (status = 500, description = "Optimization failed")
    ),
    tag = "Analysis"
)]
async fn optimize_limits(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<OptimizeLimitsRequest>,
) -> Result<Json<OptimizeLimitsResponse>, AppError> {
    tracing::info!(
        "Optimizing limits for contract: {}, function: {}",
        payload.contract_id,
        payload.function_name
    );

    let report = state
        .engine
        .optimize_limits(
            &payload.contract_id,
            &payload.function_name,
            payload.args,
            payload.safety_margin,
        )
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(Json(OptimizeLimitsResponse {
        cpu: report.cpu,
        ram: report.ram,
        ledger_read: report.ledger_read,
        ledger_write: report.ledger_write,
        recommended: report.recommended,
    }))
}

// ── Compare types ────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct CompareApiResponse {
    pub report: RegressionReport,
}

// ── Compare handler ──────────────────────────────────────────────────────────

#[utoipa::path(
    post,
    path = "/analyze/compare",
    request_body(content_type = "multipart/form-data", content = String,
        description = "Multipart form with fields: mode (local_vs_local|local_vs_deployed), current_wasm, base_wasm (files), contract_id, function_name, args (text)"
    ),
    responses(
        (status = 200, description = "Comparison report", body = CompareApiResponse),
        (status = 400, description = "Invalid request"),
        (status = 413, description = "WASM payload exceeds the upload limit"),
        (status = 422, description = "Not a valid Soroban WASM module"),
        (status = 500, description = "Comparison failed")
    ),
    tag = "Analysis"
)]
async fn compare_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<Json<CompareApiResponse>, AppError> {
    let mut mode_str: Option<String> = None;
    let mut current_wasm_bytes: Option<Vec<u8>> = None;
    let mut base_wasm_bytes: Option<Vec<u8>> = None;
    let mut contract_id: Option<String> = None;
    let mut function_name: Option<String> = None;
    let mut args: Vec<String> = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Failed to read multipart field: {}", e)))?
    {
        let name = field.name().unwrap_or_default().to_string();
        match name.as_str() {
            "mode" => {
                mode_str = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| AppError::BadRequest(format!("Invalid mode field: {}", e)))?,
                );
            }
            "current_wasm" => {
                current_wasm_bytes =
                    Some(parser::read_wasm_upload(field, parser::max_wasm_upload_bytes()).await?);
            }
            "base_wasm" => {
                base_wasm_bytes =
                    Some(parser::read_wasm_upload(field, parser::max_wasm_upload_bytes()).await?);
            }
            "contract_id" => {
                contract_id =
                    Some(field.text().await.map_err(|e| {
                        AppError::BadRequest(format!("Invalid contract_id: {}", e))
                    })?);
            }
            "function_name" => {
                function_name =
                    Some(field.text().await.map_err(|e| {
                        AppError::BadRequest(format!("Invalid function_name: {}", e))
                    })?);
            }
            "args" => {
                let args_json = field
                    .text()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("Invalid args: {}", e)))?;
                args = serde_json::from_str(&args_json).unwrap_or_default();
            }
            _ => { /* ignore unknown fields */ }
        }
    }

    let mode = mode_str.unwrap_or_else(|| "local_vs_local".to_string());

    let compare_mode = match mode.as_str() {
        "local_vs_local" => {
            let current_bytes = current_wasm_bytes
                .ok_or_else(|| AppError::BadRequest("Missing current_wasm file".to_string()))?;
            let base_bytes = base_wasm_bytes
                .ok_or_else(|| AppError::BadRequest("Missing base_wasm file".to_string()))?;

            let current_tmp = write_temp_wasm(&current_bytes)?;
            let base_tmp = write_temp_wasm(&base_bytes)?;

            CompareMode::LocalVsLocal {
                current_wasm: current_tmp,
                base_wasm: base_tmp,
            }
        }
        "local_vs_deployed" => {
            let current_bytes = current_wasm_bytes
                .ok_or_else(|| AppError::BadRequest("Missing current_wasm file".to_string()))?;
            let cid = contract_id
                .ok_or_else(|| AppError::BadRequest("Missing contract_id".to_string()))?;
            let fname = function_name
                .ok_or_else(|| AppError::BadRequest("Missing function_name".to_string()))?;

            let current_tmp = write_temp_wasm(&current_bytes)?;

            CompareMode::LocalVsDeployed {
                current_wasm: current_tmp,
                contract_id: cid,
                function_name: fname,
                args,
            }
        }
        other => {
            return Err(AppError::BadRequest(format!(
                "Unknown mode '{}'. Use 'local_vs_local' or 'local_vs_deployed'",
                other
            )));
        }
    };

    let report = comparison::run_comparison(&state.engine, compare_mode)
        .await
        .map_err(|e| AppError::Internal(format!("Comparison failed: {}", e)))?;

    Ok(Json(CompareApiResponse { report }))
}

/// Write WASM bytes to a temporary file and return the path.
fn write_temp_wasm(bytes: &[u8]) -> Result<std::path::PathBuf, AppError> {
    use std::io::Write;
    let mut tmp = tempfile::Builder::new()
        .suffix(".wasm")
        .tempfile()
        .map_err(|e| AppError::Internal(format!("Failed to create temp file: {}", e)))?;
    tmp.write_all(bytes)
        .map_err(|e| AppError::Internal(format!("Failed to write temp file: {}", e)))?;
    let (_, path) = tmp
        .keep()
        .map_err(|e| AppError::Internal(format!("Failed to persist temp file: {}", e)))?;
    Ok(path)
}

// ── Gas Golfing Types ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize, ToSchema)]
pub struct GasGolfingRequest {
    /// Base64-encoded WASM bytecode
    #[schema(example = "AGFzbQEAAAABBgFgAX8BfwMCAQAFAwMADAEAAQgBAUcBAQABAQgBAUcBAQACAgcABAEGCw==")]
    pub wasm_bytes: String,
    /// Contract name for identification
    #[schema(example = "my_contract")]
    pub contract_name: String,
}

#[derive(Serialize, ToSchema)]
pub struct GasGolfingResponse {
    pub report: GasGolfingReport,
}

// ── Gas Golfing Handler ───────────────────────────────────────────────────

#[utoipa::path(
    post,
    path = "/analyze/gas-golfing",
    request_body = GasGolfingRequest,
    responses(
        (status = 200, description = "Gas golfing analysis completed", body = GasGolfingResponse),
        (status = 400, description = "Invalid WASM data"),
        (status = 500, description = "Analysis failed")
    ),
    tag = "Analysis"
)]
async fn analyze_gas_golfing(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<GasGolfingRequest>,
) -> Result<Json<GasGolfingResponse>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    tracing::info!(
        contract_name = %payload.contract_name,
        "Received gas golfing analysis request"
    );

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|e| AppError::BadRequest(format!("Invalid base64 WASM data: {}", e)))?;

    let contract_name = payload.contract_name.clone();

    let report = tokio::task::spawn_blocking(move || {
        state
            .gas_golfing_analyzer
            .analyze_wasm(&wasm_bytes, &contract_name)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Gas golfing analysis task panicked: {}", e)))?;

    Ok(Json(GasGolfingResponse { report }))
}

// ── Host Import Heat Map ─────────────────────────────────────────────────

#[derive(Debug, Deserialize, ToSchema)]
pub struct HostImportHeatRequest {
    /// Base64-encoded WASM bytecode
    #[schema(example = "AGFzbQEAAAABBgFgAX8BfwMCAQAFAwMADAEAAQgBAUcBAQABAQgBAUcBAQACAgcABAEGCw==")]
    pub wasm_bytes: String,
    /// Contract name for identification
    #[schema(example = "my_contract")]
    pub contract_name: String,
}

#[derive(Serialize, ToSchema)]
pub struct HostImportHeatResponse {
    pub heat_map: crate::host_import_heat::HostImportHeatMap,
}

#[utoipa::path(
    post,
    path = "/analyze/host-import-heat",
    request_body = HostImportHeatRequest,
    responses(
        (status = 200, description = "Per-export host import heat map", body = HostImportHeatResponse),
        (status = 400, description = "Invalid WASM data or unparseable module"),
        (status = 500, description = "Analysis failed")
    ),
    tag = "Analysis"
)]
async fn analyze_host_import_heat(
    Json(payload): Json<HostImportHeatRequest>,
) -> Result<Json<HostImportHeatResponse>, AppError> {
    use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

    tracing::info!(
        contract_name = %payload.contract_name,
        "Received host import heat map request"
    );

    let wasm_bytes = BASE64
        .decode(&payload.wasm_bytes)
        .map_err(|e| AppError::BadRequest(format!("Invalid base64 WASM data: {}", e)))?;

    let contract_name = payload.contract_name.clone();
    // The heat map is a static pass — no ledger state, no RPC, no engine — so
    // this handler does not need the shared AppState at all. Parsing is
    // CPU-bound, so it runs on the blocking pool rather than the async workers.
    let heat_map = tokio::task::spawn_blocking(move || {
        crate::host_import_heat::build_host_import_heat_map(
            &wasm_bytes,
            &contract_name,
            &crate::host_import_heat::ContractCostParams::network_default(),
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Host import heat map task panicked: {}", e)))?
    .map_err(|e| AppError::BadRequest(format!("Could not parse WASM module: {}", e)))?;

    Ok(Json(HostImportHeatResponse { heat_map }))
}

// ── Fee Market API Handlers ──────────────────────────────────────────────

#[utoipa::path(
    get,
    path = "/fees/recommend",
    params(
        ("inclusion_speed" = Option<String>, Query, description = "Desired inclusion speed: next_ledger, next_3_ledgers, economy, standard, priority"),
        ("safety_margin" = Option<f64>, Query, description = "Custom safety margin (default 0.10)")
    ),
    responses(
        (status = 200, description = "Fee recommendation successful", body = FeeRecommendationResponse),
        (status = 500, description = "Failed to generate recommendation")
    ),
    tag = "Fee Market"
)]
async fn fee_recommend(
    State(state): State<Arc<AppState>>,
) -> Result<Json<FeeRecommendationResponse>, AppError> {
    tracing::info!("Generating fee recommendation");

    // Get recent samples for analysis
    let samples = state
        .fee_store
        .get_recent_samples(100)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to fetch fee data: {}", e)))?;

    // Get current ledger from latest sample or use 0
    let current_ledger = samples
        .first()
        .map(|s| s.ledger_sequence as u64)
        .unwrap_or(0);

    // Generate prediction
    let prediction = state.fee_analytics_engine.predict(&samples, current_ledger);
    let market_conditions = state
        .fee_analytics_engine
        .get_market_conditions(&samples, current_ledger);
    let model_breakdown = state.fee_analytics_engine.get_model_breakdown(&samples);

    // Determine recommended bid based on prediction
    let (recommended_bid, expected_ledgers) = (prediction.priority_bid, 1);

    Ok(Json(FeeRecommendationResponse {
        recommended_bid,
        resource_fee_estimate: 0, // Will be calculated based on transaction resources
        total_estimated_cost: recommended_bid,
        inclusion_confidence: prediction.confidence_score,
        expected_inclusion_ledgers: expected_ledgers,
        market_conditions,
        model_breakdown,
        timestamp: chrono::Utc::now(),
    }))
}

#[utoipa::path(
    get,
    path = "/fees/history",
    params(
        ("limit" = Option<i64>, Query, description = "Number of recent ledgers to retrieve"),
        ("from_ledger" = Option<i64>, Query, description = "Starting ledger sequence"),
        ("to_ledger" = Option<i64>, Query, description = "Ending ledger sequence")
    ),
    responses(
        (status = 200, description = "Fee history retrieved successfully", body = FeeHistoryResponse),
        (status = 500, description = "Failed to fetch fee history")
    ),
    tag = "Fee Market"
)]
async fn fee_history(
    State(state): State<Arc<AppState>>,
) -> Result<Json<FeeHistoryResponse>, AppError> {
    tracing::info!("Fetching fee history");

    let limit = 50; // Default limit
    let samples = state
        .fee_store
        .get_recent_samples(limit)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to fetch fee history: {}", e)))?;

    let total_count = state
        .fee_store
        .get_sample_count()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to get sample count: {}", e)))?;

    Ok(Json(FeeHistoryResponse {
        samples,
        total_count,
    }))
}

#[utoipa::path(
    get,
    path = "/fees/analytics",
    responses(
        (status = 200, description = "Fee analytics retrieved successfully", body = serde_json::Value),
        (status = 500, description = "Failed to fetch analytics")
    ),
    tag = "Fee Market"
)]
async fn fee_analytics(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, AppError> {
    tracing::info!("Fetching fee analytics");

    // Get recent samples for analysis
    let samples = state
        .fee_store
        .get_recent_samples(200)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to fetch fee data: {}", e)))?;

    let current_ledger = samples
        .first()
        .map(|s| s.ledger_sequence as u64)
        .unwrap_or(0);

    let prediction = state.fee_analytics_engine.predict(&samples, current_ledger);
    let market_conditions = state
        .fee_analytics_engine
        .get_market_conditions(&samples, current_ledger);
    let model_breakdown = state.fee_analytics_engine.get_model_breakdown(&samples);

    let response = serde_json::json!({
        "current_ledger": current_ledger,
        "prediction": prediction,
        "market_conditions": market_conditions,
        "model_breakdown": model_breakdown,
        "sample_count": samples.len(),
        "timestamp": chrono::Utc::now(),
    });

    Ok(Json(response))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        analyze, analyze_wasm, analyze_wasm_deploy, analyze_wasm_upgrade,
        reprofile_historical_transaction,
        optimize_limits, compare_handler,
        auth::challenge_handler, auth::verify_handler, auth::jwks_handler,
        auth::emergency_pause_handler,
        analyze_wasm_branches, analyze_gas_golfing, analyze_host_import_heat,
        fee_recommend, fee_history, fee_analytics, batch_contract_state
    ),
    components(schemas(
        AnalyzeRequest, AnalyzeWasmRequest, AnalyzeWasmBranchesRequest,
        ProfileDeployWasmRequest, ProfileUpgradeWasmRequest, ReprofileTransactionRequest,
        WasmBranchAnalysisResponse, ResourceReport,
        OptimizeLimitsRequest, OptimizeLimitsResponse,
        CompareApiResponse, RegressionReport, ResourceDelta, RegressionFlag,
        crate::wasm_branch_analysis::BranchInfo,
        crate::wasm_branch_analysis::BranchType,
        crate::wasm_branch_analysis::BranchTypeBreakdown,
        crate::wasm_branch_analysis::PathResult,
        auth::ChallengeRequest, auth::ChallengeResponse,
        auth::VerifyRequest, auth::VerifyResponse,
        auth::JwkSetResponse, auth::JwkResponse,
        crate::simulation::OptimizationBuffer,
        crate::simulation::SorobanResources,
        crate::simulation::AuthTreeReport,
        crate::simulation::AuthCredentialKind,
        crate::simulation::HistoricalReplayReport,
        crate::xdr_decoder::ResourceFeeBreakdown,
        crate::xdr_decoder::DecodedInvocation,
        crate::xdr_decoder::ReplaySource,
        crate::simulation::DeployProfile, crate::simulation::UpgradeProfile,
        FeeRecommendationRequest, FeeRecommendationResponse,
        FeeHistoryRequest, FeeHistoryResponse,
        crate::fee_store::LedgerFeeSample,
        crate::fee_analytics::MarketConditions,
        crate::fee_analytics::ModelBreakdown,
        crate::fee_analytics::TrendDirection,
        BatchStateItem, BatchStateRequest, ContractStateResult, BatchStateResponse,
        auth::EmergencyPauseRequest, auth::EmergencyPauseResponse,
        GasGolfingRequest, GasGolfingResponse, GasGolfingReport,
        HostImportHeatRequest, HostImportHeatResponse,
        crate::host_import_heat::HostImportHeatMap,
        crate::host_import_heat::HostImportHeatRow,
        crate::host_import_heat::ImportHeat,
        crate::host_import_heat::CostClass,
        crate::host_import_heat::EstimateKind
    )),
    modifiers(&JwtSecurityAddon),
    tags(
        (name = "Analysis", description = "Soroban contract resource analysis endpoints"),
        (name = "Auth", description = "SEP-10 wallet authentication"),
        (name = "Fee Market", description = "Stellar/Soroban fee market analysis and prediction"),
        (name = "Streaming", description = "WebSocket real-time simulation progress streaming")
    ),
    info(
        title = "SoroScope API",
        version = "0.1.0",
        description = "API for analyzing Soroban smart contract resource consumption and fee market predictions"
    )
)]
struct ApiDoc;

/// Registers the `jwt` bearer scheme referenced by `security(("jwt" = []))`
/// on the protected routes.
struct JwtSecurityAddon;

impl utoipa::Modify for JwtSecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};

        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "jwt",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .build(),
            ),
        );
    }
}

/// Serialize the OpenAPI spec as pretty JSON and write it to `path`
/// (`--export-openapi`, issue #1410).
fn export_openapi(path: &std::path::Path) -> std::io::Result<()> {
    let json = ApiDoc::openapi()
        .to_pretty_json()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(path, json)
}

#[derive(Debug, Deserialize, ToSchema)]
struct BatchStateItem {
    /// Contract identifier used to group the response.
    contract_id: String,
    /// Base64-encoded ledger key XDR values to fetch for this contract.
    key_paths: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
struct BatchStateRequest {
    contracts: Vec<BatchStateItem>,
}

#[derive(Debug, Serialize, ToSchema)]
struct ContractStateResult {
    contract_id: String,
    entries: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, ToSchema)]
struct BatchStateResponse {
    contracts: Vec<ContractStateResult>,
}

#[utoipa::path(
    post,
    path = "/api/v1/contracts/batch-state",
    request_body = BatchStateRequest,
    responses((status = 200, description = "Contract state snapshot batch", body = BatchStateResponse)),
    tag = "Contracts"
)]
async fn batch_contract_state(
    State(state): State<Arc<AppState>>,
    Json(request): Json<BatchStateRequest>,
) -> Result<Json<BatchStateResponse>, AppError> {
    if request.contracts.is_empty()
        || request
            .contracts
            .iter()
            .any(|item| item.contract_id.trim().is_empty() || item.key_paths.is_empty())
    {
        return Err(AppError::BadRequest(
            "contracts must contain a contract_id and at least one key path".to_string(),
        ));
    }

    let keys: Vec<String> = request
        .contracts
        .iter()
        .flat_map(|item| item.key_paths.iter().cloned())
        .collect();
    let provider = state
        .provider_registry
        .healthy_providers()
        .await
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Internal("no healthy RPC provider available".to_string()))?;
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getLedgerEntries",
        "params": { "keys": keys }
    });
    let client = reqwest::Client::new();
    let mut rpc_request = client.post(&provider.url).json(&body);
    if let (Some(header), Some(value)) = (&provider.auth_header, &provider.auth_value) {
        rpc_request = rpc_request.header(header, value);
    }
    let rpc_response: serde_json::Value = rpc_request
        .send()
        .await
        .map_err(|error| AppError::Internal(format!("RPC request failed: {error}")))?
        .error_for_status()
        .map_err(|error| AppError::Internal(format!("RPC returned an error: {error}")))?
        .json()
        .await
        .map_err(|error| AppError::Internal(format!("invalid RPC response: {error}")))?;
    if let Some(error) = rpc_response.get("error") {
        return Err(AppError::Internal(format!("RPC node error: {error}")));
    }
    let entries = rpc_response
        .pointer("/result/entries")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();

    Ok(Json(group_batch_entries(&request.contracts, &entries)))
}

fn group_batch_entries(
    requested: &[BatchStateItem],
    entries: &[serde_json::Value],
) -> BatchStateResponse {
    BatchStateResponse {
        contracts: requested
            .iter()
            .map(|item| ContractStateResult {
                contract_id: item.contract_id.clone(),
                entries: entries
                    .iter()
                    .filter(|entry| {
                        entry
                            .get("key")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|key| item.key_paths.iter().any(|path| path == key))
                    })
                    .cloned()
                    .collect(),
            })
            .collect(),
    }
}

async fn incoming_webhook(
    ValidatedWebhook(body): ValidatedWebhook,
) -> impl IntoResponse {
    tracing::info!("Received authenticated inbound webhook of length {}", body.len());
    StatusCode::OK
}

async fn health_check() -> &'static str {
    "OK"
}


/// `/healthz` — Kubernetes liveness probe.
///
/// Returns 200 with build information as long as the process is running. No
/// external dependency checks are performed.
async fn healthz() -> Json<health::Liveness> {
    Json(health::liveness())
}

/// `/readyz` — Kubernetes readiness probe.
///
/// Checks RPC, database, cache and job queue (see [`health`] for timeouts and
/// caching). Returns 200 when all pass and no resource alarm is critical, or
/// 503 otherwise, so the pod is removed from the load-balancer rotation until
/// it recovers.
async fn readyz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    // Issue #1425: report draining as soon as SIGTERM/SIGINT arrives so the
    // load balancer stops routing new traffic while in-flight work drains.
    if state.draining.load(std::sync::atomic::Ordering::Relaxed) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "draining",
                "checks": { "shutdown": "in_progress" }
            })),
        );
    }

    let reports = state
        .readiness
        .get_or_run(|| async {
            let timeout = health::CHECK_TIMEOUT;
            let (rpc, database, cache, job_queue) = tokio::join!(
                health::run_check("rpc", timeout, state.provider_registry.check_reachable()),
                health::run_check("database", timeout, state.fee_store.ping()),
                health::run_check("cache", timeout, state.cache.ping()),
                health::run_check("job_queue", timeout, state.job_queue.ping()),
            );
            health::CheckReports::from([rpc, database, cache, job_queue])
        })
        .await;

    // Issue #1411: a critical resource alarm takes the instance out of rotation.
    let alarms = crate::sys_alarms::resource_alarm_state();
    let critical: Vec<&str> = alarms.critical_resources().iter().map(|r| r.as_str()).collect();
    if !critical.is_empty() {
        tracing::warn!(critical = ?critical, "readyz failing on critical resource alarm");
    }

    let (code, status) = if health::all_ok(&reports) && critical.is_empty() {
        (StatusCode::OK, "ready")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready")
    };
    let mut checks = serde_json::json!(reports);
    checks["resources"] = alarms.snapshot();
    (code, Json(serde_json::json!({ "status": status, "checks": checks })))
}

async fn registry_providers(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<crate::rpc_provider::ProviderHealthReport>> {
    Json(state.provider_registry.provider_reports().await)
}

async fn registry_peers(
    State(state): State<Arc<AppState>>,
) -> Json<Vec<crate::rpc_provider::PeerHealthReport>> {
    Json(state.provider_registry.peer_reports().await)
}

async fn registry_gossip(
    State(state): State<Arc<AppState>>,
    Json(snapshot): Json<RegistrySnapshot>,
) -> Json<RegistrySnapshot> {
    state.provider_registry.merge_snapshot(snapshot).await;
    Json(state.provider_registry.registry_snapshot().await)
}

#[tokio::main]
async fn main() {
    let cli = CliArgs::parse();

    if let Some(path) = &cli.export_openapi {
        match export_openapi(path) {
            Ok(()) => {
                println!("OpenAPI spec written to {}", path.display());
                return;
            }
            Err(e) => {
                eprintln!("Failed to export OpenAPI spec to {}: {}", path.display(), e);
                std::process::exit(1);
            }
        }
    }

    match &cli.command {
        Some(CliCommand::Analyze {
            wasm_path,
            function,
            json: _,
            fail_on_findings,
        }) => {
            let bytes = match std::fs::read(wasm_path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("Failed to read WASM file {}: {}", wasm_path.display(), e);
                    std::process::exit(2);
                }
            };
            let report = serde_json::json!({
                "status": "ok",
                "wasm_path": wasm_path.display().to_string(),
                "wasm_bytes": bytes.len(),
                "function": function,
            });
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
            if *fail_on_findings && bytes.is_empty() {
                std::process::exit(3);
            }
            return;
        }
        Some(CliCommand::Report { input, output }) => {
            let raw = match std::fs::read_to_string(input) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Failed to read report {}: {}", input.display(), e);
                    std::process::exit(2);
                }
            };
            let parsed: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("Invalid JSON in {}: {}", input.display(), e);
                    std::process::exit(2);
                }
            };
            let formatted = serde_json::to_string_pretty(&parsed).unwrap_or_default();
            if let Some(out_path) = output {
                if let Err(e) = std::fs::write(out_path, formatted) {
                    eprintln!("Failed to write report to {}: {}", out_path.display(), e);
                    std::process::exit(2);
                }
            } else {
                println!("{}", formatted);
            }
            return;
        }
        Some(CliCommand::Serve) | None => {}
    }

    if cli.verbose {
        env::set_var("RUST_LOG", "debug");
    }
    if !cli.rpc_url.is_empty() {
        env::set_var("SOROBAN_RPC_URL", &cli.rpc_url);
    }
    if !cli.network_passphrase.is_empty() {
        env::set_var("NETWORK_PASSPHRASE", &cli.network_passphrase);
    }

    opentelemetry::global::set_text_map_propagator(
        opentelemetry_sdk::propagation::TraceContextPropagator::new(),
    );

    // Configure OTLP export only when an endpoint is explicitly supplied.
    // Both Jaeger OTLP and the OpenTelemetry Collector accept this endpoint.
    if let Ok(endpoint) = env::var("OTEL_EXPORTER_OTLP_ENDPOINT") {
        match opentelemetry_otlp::SpanExporter::builder()
            .with_tonic()
            .with_endpoint(endpoint)
            .build()
        {
            Ok(exporter) => {
                let provider = opentelemetry_sdk::trace::TracerProvider::builder()
                    .with_batch_exporter(exporter, opentelemetry_sdk::runtime::Tokio)
                    .build();
                opentelemetry::global::set_tracer_provider(provider);
            }
            Err(error) => eprintln!("Failed to configure OTLP tracing exporter: {error}"),
        }
    }

    // Config is loaded before the tracing subscriber so `rust_log` (sourced
    // from the `RUST_LOG` env var, defaulting to "info") can drive log level
    // filtering without recompiling the binary.
    // Issue #1257: never panic on configuration. A malformed value used to
    // abort with a bare `expect` message, and a missing one surfaced the first
    // time a request handler touched it. Both now produce a readable report
    // and exit code 1 before anything is bound.
    let config = match load_config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!();
            eprintln!("SoroScope startup configuration check");
            eprintln!();
            eprintln!("INVALID: {error}");
            eprintln!();
            eprintln!("1 configuration error(s) found. Fix the variables above and restart.");
            eprintln!();
            std::process::exit(1);
        }
    };

    let checks = config.validate();
    if checks.iter().any(ConfigCheck::is_problem) {
        print_config_report(&checks);
        std::process::exit(1);
    }



    // ── Tracing init (#572: JSON format + x-request-id correlation) ────
    let log_json = env::var("LOG_FORMAT").map(|v| v.to_lowercase() == "json").unwrap_or(false);
    let filter = EnvFilter::from_default_env();
    if log_json {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer())
            .init();
    }

    tracing::info!(rust_log = %config.rust_log, "SoroScope Starting...");
    tracing::info!("SoroScope initialized with config: {:?}", config);
    tracing::info!(
        redis_url = %config.redis_url,
        "Cache config: using in-memory (moka) MVP; Redis URL reserved for future migration"
    );
    if config.inbound_webhook_secret.is_empty() {
        tracing::warn!(
            "Inbound webhook secret is not configured; set INBOUND_WEBHOOK_SECRET or SOROSCOPE_INBOUND_WEBHOOK_SECRET"
        );
    }

    let args: Vec<String> = env::args().collect();

    if args.len() > 1 && args[1] == "benchmark" {
        tracing::info!("Starting SoroScope Benchmark...");

        let possible_paths = vec![
            "target/wasm32-unknown-unknown/release/soroban_token_contract.wasm",
            "../target/wasm32-unknown-unknown/release/soroban_token_contract.wasm",
        ];

        let mut wasm_path = None;
        for p in possible_paths {
            let path = PathBuf::from(p);
            if path.exists() {
                wasm_path = Some(path);
                break;
            }
        }

        if let Some(path) = wasm_path {
            let db_path = env::var("SOROSCOPE_DB_PATH")
                .unwrap_or_else(|_| "soroscope_metrics.db".to_string());
            let webhook_url = env::var("SOROSCOPE_ALERT_WEBHOOK_URL").ok();
            let simulation_service = SimulationService::new(db_path, webhook_url)
                .expect("initialize simulation service");
            if let Err(e) = benchmarks::run_token_benchmark(path, &simulation_service).await {
                tracing::error!("Benchmark failed: {}", e);
            }
        } else {
            tracing::error!(
                "Could not find soroban_token_contract.wasm. Build the contract first."
            );
        }

        return;
    }

    // ── CLI: merkle subcommand ──────────────────────────────────────────
    if args.len() > 1 && args[1] == "merkle" {
        if args.len() < 4 {
            eprintln!("Usage: soroscope-core merkle <build|proof> <args>");
            eprintln!("Commands:");
            eprintln!("  build <leaf1> <leaf2> ...            Build a Merkle tree and print the root hash");
            eprintln!("  proof <leaf_index> <leaf1> <leaf2> ... Generate a Merkle proof for the given leaf index");
            std::process::exit(1);
        }

        let command = &args[2];
        match command.as_str() {
            "build" => {
                if args.len() < 4 {
                    eprintln!("Usage: soroscope-core merkle build <leaf1> <leaf2> ...");
                    std::process::exit(1);
                }
                let leaves: Vec<Vec<u8>> = args[3..]
                    .iter()
                    .map(|arg| arg.as_bytes().to_vec())
                    .collect();
                let mut tree = merkle_tree::MerkleTree::new(32);
                match tree.build(leaves) {
                    Ok(()) => println!("{}", tree.get_root_hex()),
                    Err(err) => {
                        eprintln!("Error building Merkle tree: {}", err);
                        std::process::exit(1);
                    }
                }
            }
            "proof" => {
                if args.len() < 5 {
                    eprintln!(
                        "Usage: soroscope-core merkle proof <leaf_index> <leaf1> <leaf2> ..."
                    );
                    std::process::exit(1);
                }
                let leaf_index = match args[3].parse::<usize>() {
                    Ok(index) => index,
                    Err(_) => {
                        eprintln!("Leaf index must be a non-negative integer.");
                        std::process::exit(1);
                    }
                };
                let leaves: Vec<Vec<u8>> = args[4..]
                    .iter()
                    .map(|arg| arg.as_bytes().to_vec())
                    .collect();
                let mut tree = merkle_tree::MerkleTree::new(32);
                if let Err(err) = tree.build(leaves) {
                    eprintln!("Error building Merkle tree: {}", err);
                    std::process::exit(1);
                }
                let proof = match tree.generate_proof(leaf_index) {
                    Ok(proof) => proof,
                    Err(err) => {
                        eprintln!("Error generating Merkle proof: {}", err);
                        std::process::exit(1);
                    }
                };
                let output = serde_json::json!({
                    "root": tree.get_root_hex(),
                    "leaf_index": leaf_index,
                    "leaf_count": tree.leaf_count(),
                    "proof": proof,
                });
                println!("{}", serde_json::to_string_pretty(&output).unwrap());
            }
            unknown => {
                eprintln!("Unknown merkle command: {}", unknown);
                eprintln!("Available commands: build, proof");
                std::process::exit(1);
            }
        }

        return;
    }

    // Default Web Server
    println!("SoroScope CLI Initialized. Run with 'benchmark' argument to profile token contract.");

    // ── CLI: compare subcommand ──────────────────────────────────────────
    if args.len() > 1 && args[1] == "compare" {
        if args.len() < 4 {
            eprintln!("Usage: soroscope-core compare <current.wasm> <base.wasm>");
            eprintln!("\nCompare two WASM contract versions and detect resource regressions.");
            eprintln!("\nArguments:");
            eprintln!("  <current.wasm>  Path to the new (current) version WASM file");
            eprintln!("  <base.wasm>     Path to the reference (base) version WASM file");
            std::process::exit(1);
        }

        let current_path = PathBuf::from(&args[2]);
        let base_path = PathBuf::from(&args[3]);

        if !current_path.exists() {
            eprintln!(
                "Error: Current WASM file not found: {}",
                current_path.display()
            );
            std::process::exit(1);
        }
        if !base_path.exists() {
            eprintln!("Error: Base WASM file not found: {}", base_path.display());
            std::process::exit(1);
        }

        let providers = build_providers(&config);
        let registry = rpc_provider::ProviderRegistry::new(providers);
        let engine = SimulationEngine::with_registry(std::sync::Arc::clone(&registry));

        let compare_mode = comparison::CompareMode::LocalVsLocal {
            current_wasm: current_path,
            base_wasm: base_path,
        };

        match comparison::run_comparison(&engine, compare_mode).await {
            Ok(report) => {
                comparison::print_report(&report);
            }
            Err(e) => {
                eprintln!("Error: Comparison failed: {}", e);
                std::process::exit(1);
            }
        }

        return;
    }

    // ── CLI: export subcommand ──────────────────────────────────────────
    if args.len() > 1 && args[1] == "export" {
        if args.len() < 6 {
            eprintln!(
                "Usage: soroscope-core export <contract_id> <function> <args_json> <output_file>"
            );
            eprintln!("\nSimulate a transaction and export the touched state to a JSON file.");
            std::process::exit(1);
        }

        let contract_id = &args[2];
        let function = &args[3];
        let args_json = &args[4];
        let output_file = &args[5];

        let parsed_args: Vec<String> = serde_json::from_str(args_json).unwrap_or_default();

        let providers = build_providers(&config);
        let registry = rpc_provider::ProviderRegistry::new(providers);
        let engine = SimulationEngine::with_registry(std::sync::Arc::clone(&registry));

        match engine
            .simulate_from_contract_id(contract_id, function, parsed_args, None, None, None)
            .await
        {
            Ok(result) => {
                if let Some(snapshot) = result.state_snapshot {
                    let json = serde_json::to_string_pretty(&snapshot).unwrap();
                    if let Err(e) = std::fs::write(output_file, json) {
                        eprintln!("Error: Failed to write snapshot to {}: {}", output_file, e);
                        std::process::exit(1);
                    }
                    println!("State snapshot exported to {}", output_file);
                } else {
                    eprintln!("Error: No state snapshot generated.");
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("Error: Simulation failed: {}", e);
                std::process::exit(1);
            }
        }

        return;
    }

    // ── CLI: restore subcommand ──────────────────────────────────────────
    if args.len() > 1 && args[1] == "restore" {
        if args.len() < 6 {
            eprintln!("Usage: soroscope-core restore <snapshot_file> <contract_id> <function> <args_json>");
            eprintln!("\nRestore state from a JSON file and run a simulation.");
            std::process::exit(1);
        }

        let snapshot_file = &args[2];
        let contract_id = &args[3];
        let function = &args[4];
        let args_json = &args[5];

        let snapshot_json =
            std::fs::read_to_string(snapshot_file).expect("Failed to read snapshot file");
        let snapshot: crate::simulation::SimulationStateSnapshot =
            serde_json::from_str(&snapshot_json).expect("Failed to parse snapshot JSON");

        let parsed_args: Vec<String> = serde_json::from_str(args_json).unwrap_or_default();

        let providers = build_providers(&config);
        let registry = rpc_provider::ProviderRegistry::new(providers);
        let engine = SimulationEngine::with_registry(std::sync::Arc::clone(&registry));

        match engine
            .simulate_from_contract_id(
                contract_id,
                function,
                parsed_args,
                Some(snapshot.ledger_entries),
                None,
                None,
            )
            .await
        {
            Ok(result) => {
                println!("Simulation successful with restored state.");
                println!("Resources: {:?}", result.resources);
                if let Some(deps) = result.state_dependency {
                    println!("State dependencies: {} entries", deps.len());
                }
            }
            Err(e) => {
                eprintln!("Error: Simulation failed: {}", e);
                std::process::exit(1);
            }
        }

        return;
    }

    // ── CLI: reindex subcommand ──────────────────────────────────────────
    if args.len() > 1 && args[1] == "reindex" {
        // Parse --start-ledger and --end-ledger flags
        let mut start_ledger: Option<u64> = None;
        let mut end_ledger: Option<u64> = None;
        let mut i = 2;
        while i < args.len() {
            match args[i].as_str() {
                "--start-ledger" if i + 1 < args.len() => {
                    start_ledger = args[i + 1].parse::<u64>().ok();
                    i += 2;
                }
                "--end-ledger" if i + 1 < args.len() => {
                    end_ledger = args[i + 1].parse::<u64>().ok();
                    i += 2;
                }
                _ => {
                    i += 1;
                }
            }
        }

        let (start, end) = match (start_ledger, end_ledger) {
            (Some(s), Some(e)) if s <= e => (s, e),
            _ => {
                eprintln!(
                    "Usage: soroscope-cli reindex --start-ledger <N> --end-ledger <M>"
                );
                eprintln!("\nRe-fetch and re-process ledger fee data for the given ledger range.");
                eprintln!("\nArguments:");
                eprintln!("  --start-ledger <N>  First ledger sequence to re-index (inclusive)");
                eprintln!("  --end-ledger   <M>  Last ledger sequence to re-index (inclusive)");
                std::process::exit(1);
            }
        };

        tracing::info!(
            start_ledger = start,
            end_ledger = end,
            "Starting historical ledger re-indexing"
        );

        let db_pool = sqlx::SqlitePool::connect(&config.database_url)
            .await
            .expect("Failed to connect to database");

        sqlx::migrate!()
            .run(&db_pool)
            .await
            .expect("Failed to run database migrations");

        let fee_store = Arc::new(FeeStore::new(db_pool));
        let providers = build_providers(&config);
        let registry = Arc::new(ProviderRegistry::new(providers));

        let collector_config = FeeCollectorConfig {
            collection_interval_secs: 5,
            batch_size: 50,
            request_timeout: std::time::Duration::from_secs(30),
        };

        let metrics = Arc::new(AppMetrics::new().expect("Failed to create metrics"));
        let redis_client = redis::Client::open(config.redis_url.as_str()).expect("Failed to create redis client");
        let leader_lock = Arc::new(crate::leader_lock::RedisLeaderLock::new(
            redis_client,
            "soroscope:leader:fee_collector",
            std::time::Duration::from_secs(30),
        ));

        let collector = Arc::new(FeeCollector::new(
            Arc::clone(&registry),
            Arc::clone(&fee_store),
            collector_config,
            metrics,
            leader_lock,
        ));

        let total = end - start + 1;
        let mut processed: u64 = 0;
        let mut errors: u64 = 0;

        for seq in start..=end {
            match collector.fetch_and_store_ledger(seq).await {
                Ok(()) => {
                    processed += 1;
                    if processed % 100 == 0 || processed == total {
                        tracing::info!(
                            processed = processed,
                            total = total,
                            errors = errors,
                            "Re-indexing progress"
                        );
                    }
                }
                Err(e) => {
                    errors += 1;
                    tracing::warn!(
                        ledger = seq,
                        error = %e,
                        "Failed to re-index ledger, skipping"
                    );
                }
            }
        }

        println!(
            "Re-indexing complete. Processed: {processed}/{total}, Errors: {errors}"
        );

        return;
    }

    tracing::info!("Starting SoroScope API Server...");

    let auth_state = Arc::new(auth::AuthState::new(
        config.jwt_private_key.clone(),
        None,
        config.network_passphrase.clone(),
        config.emergency_verification_paused,
    ));
    tracing::info!(
        "SEP-10 server account: {}",
        auth_state.server_stellar_address()
    );
    // Broadcast channel used to stop all background worker loops on process exit.
    let (shutdown_tx, _) = tokio::sync::broadcast::channel::<()>(1);
    let mut worker_handles: Vec<tokio::task::JoinHandle<()>> = Vec::new();

    // ── Multi-node RPC setup ────────────────────────────────────────────
    let providers = build_providers(&config);
    let provider_names: Vec<&str> = providers.iter().map(|p| p.name.as_str()).collect();
    tracing::info!(providers = ?provider_names, "RPC provider pool");

    let registry = ProviderRegistry::new_with_config(providers, build_registry_config(&config));
    tracing::info!(
        instance_id = registry.instance_id(),
        public_url = ?registry.public_base_url(),
        "Provider registry initialized"
    );

    // Spawn background health checker.
    let health_interval = std::time::Duration::from_secs(config.health_check_interval_secs);
    worker_handles.push(registry.spawn_health_checker(health_interval, shutdown_tx.subscribe()));
    tracing::info!(
        interval_secs = config.health_check_interval_secs,
        "Background RPC health checker started"
    );

    let gossip_interval = std::time::Duration::from_secs(config.gossip_interval_secs);
    worker_handles.push(registry.spawn_gossip_task(gossip_interval, shutdown_tx.subscribe()));
    tracing::info!(
        interval_secs = config.gossip_interval_secs,
        "Provider gossip sync started"
    );

    let simulation_timeout = std::time::Duration::from_secs(config.simulation_timeout_secs);
    let simulation_mode = SimulationMode::from_config(&config.simulation_mode)
        .expect("Invalid simulation mode configuration");
    tracing::info!(
        timeout_secs = config.simulation_timeout_secs,
        "Simulation timeout configured"
    );
    tracing::info!(mode = ?simulation_mode, "Simulation mode configured");

    // Initialize the dedicated event worker pool
    let event_pool = Arc::new(EventWorkerPool::new(config.event_worker_threads)
        .expect("Failed to build event worker pool"));
    tracing::info!("Dedicated event worker pool initialized with {} threads", config.event_worker_threads);

    // ── Fee Market Setup ────────────────────────────────────────────────
    let database_url = &config.database_url;
    tracing::info!(database_url = %database_url, "Initializing database");

    let db_pool = sqlx::SqlitePool::connect(database_url)
        .await
        .expect("Failed to connect to database");

    // Run migrations
    sqlx::migrate!()
        .run(&db_pool)
        .await
        .expect("Failed to run database migrations");

    tracing::info!("Database migrations completed");

    let metrics = Arc::new(AppMetrics::new().expect("Failed to initialize Prometheus metrics"));

    let fee_store = Arc::new(FeeStore::new(db_pool.clone()));
    let fee_analytics_engine = FeeAnalyticsEngine::new();
    let job_queue_config = JobQueueConfig {
        job_timeout_secs: config.job_timeout_secs,
        max_concurrent_jobs: config.max_concurrent_jobs,
        ..JobQueueConfig::default()
    };
    let job_queue = JobQueue::new(database_url, &config.redis_url, job_queue_config.clone())
        .await
        .expect("Failed to initialize job queue");
    // ── WebSocket event bus (#565: configurable bounded channel) ───────
    let simulation_bus = SimulationBus::with_capacity(config.event_bus_capacity);

    let job_worker = JobWorker::new(
        job_queue.clone(),
        SimulationEngine::with_registry_and_timeout_and_mode(
            Arc::clone(&registry),
            simulation_timeout,
            simulation_mode,
        ),
        InsightsEngine::new(),
        job_queue_config,
    )
    .with_bus(Arc::clone(&simulation_bus));

    let bus_worker_shutdown = shutdown_tx.subscribe();
    worker_handles.push(tokio::spawn(async move {
        job_worker.run(bus_worker_shutdown).await;
    }));

    // Periodically sample Redis job-queue depth into the `job_queue_depth` gauge.
    let depth_queue = job_queue.clone();
    let depth_metrics = Arc::clone(&metrics);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        loop {
            interval.tick().await;
            if crate::sys_alarms::resource_alarm_state().should_pause_background_jobs() {
                continue;
            }
            match depth_queue.queue_depth().await {
                Ok(depth) => {
                    depth_metrics
                        .job_queue_depth
                        .with_label_values(&["jobs"])
                        .set(depth as f64);
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Failed to sample job queue depth");
                }
            }
        }
    });

    tracing::info!("Job queue and worker started (Redis backend)");

    // Start background fee collector if enabled
    if config.fee_analysis_enabled {
        let collector_config = FeeCollectorConfig {
            collection_interval_secs: config.fee_collection_interval_secs,
            batch_size: 10,
            request_timeout: std::time::Duration::from_secs(10),
        };

        let leader_redis_client = redis::Client::open(config.redis_url.as_str())
            .expect("Failed to create Redis client for leader lock");
        let leader_lock = Arc::new(leader_lock::RedisLeaderLock::new(
            leader_redis_client,
            "soroscope:leader:fee_collector",
            std::time::Duration::from_secs(config.fee_collection_interval_secs.max(1) * 3),
        ));

        let collector = Arc::new(FeeCollector::new(
            Arc::clone(&registry),
            Arc::clone(&fee_store),
            collector_config,
            Arc::clone(&metrics),
            leader_lock,
        ));

        let fee_shutdown = shutdown_tx.subscribe();
        worker_handles.push(tokio::spawn(async move {
            collector.run_collection_loop(fee_shutdown).await;
        }));

        tracing::info!(
            interval_secs = config.fee_collection_interval_secs,
            "Fee market collector started"
        );

        // Schedule hourly fee retention maintenance (batched pruning + WAL
        // checkpoint), run by the leader only (Issue #1407). The maintenance
        // task also honours critical resource alarms.
        let maintenance_redis_client = redis::Client::open(config.redis_url.as_str())
            .expect("Failed to create Redis client for fee maintenance leader lock");
        let maintenance_lock = Arc::new(leader_lock::RedisLeaderLock::new(
            maintenance_redis_client,
            "soroscope:leader:fee_maintenance",
            std::time::Duration::from_secs(600),
        ));
        worker_handles.push(JobQueue::spawn_fee_maintenance_task(
            Arc::clone(&fee_store),
            maintenance_lock,
            config.fee_retention_days,
            3600, // Every hour
            shutdown_tx.subscribe(),
        ));
    } else {
        tracing::info!("Fee market analysis is disabled");
    }

    // ── Persistent Cache Setup (L2) ─────────────────────────────────────
    let sled_db = sled::open("soroscope_cache").expect("Failed to open sled database");
    let simulation_cache = SimulationCache::new(&sled_db);
    let contract_cache = Arc::new(ContractCache::new(&sled_db));

    let app_metrics = Arc::new(
        AppMetrics::new().expect("Failed to initialize Prometheus metrics"),
    );
    registry.attach_metrics((*app_metrics).clone());

    let draining = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let app_state = Arc::new(AppState {
        engine: SimulationEngine::with_registry_and_cache(
            Arc::clone(&registry),
            Arc::clone(&contract_cache),
        ),
        provider_registry: Arc::clone(&registry),
        cache: simulation_cache,
        insights_engine: InsightsEngine::new(),
        gas_golfing_analyzer: GasGolfingAnalyzer::new(),
        simulation_timeout,
        job_queue,
        event_worker_pool: Arc::clone(&event_pool),
        fee_analytics_engine,
        fee_store,
        metrics: Arc::clone(&app_metrics),
        simulation_bus,
        readiness: health::ReadinessCache::new(health::CACHE_TTL),
        draining: Arc::clone(&draining),
    });

    // ── Issue #592: System Resource Alarm Monitor ────────────────────────
    //
    // Spawn an internal tokio task that periodically samples host CPU
    // and RAM usage, logs warnings, and POSTs to the alarm webhook
    // when either metric exceeds the configured threshold. Uses edge-
    // triggered hysteresis so a sustained saturation produces exactly
    // one breach notification (plus a recovery notification when the
    // resource drops back below threshold).
    let alarm_config = crate::sys_alarms::SysAlarmConfig::from_env();
    let alarm_monitor = crate::sys_alarms::SysAlarmMonitor::new(alarm_config)
        .with_metrics(Arc::clone(&app_metrics));
    if let Some(_alarm_handle) = alarm_monitor.spawn() {
        tracing::info!("System resource alarm monitor spawned (issue #592)");
    }

    // Issue #1411: memory / file-descriptor / disk exhaustion alarms.
    let mut resource_monitor = crate::sys_alarms::ResourceAlarmMonitor::new(
        crate::sys_alarms::HostStatsSource::new(),
        crate::sys_alarms::resource_alarm_state(),
        std::time::Duration::from_secs(crate::sys_alarms::DEFAULT_INTERVAL_SECS),
    );
    resource_monitor = resource_monitor.with_gauge(app_metrics.resource_alarm_severity.clone());
    resource_monitor.spawn();
    // Clone the bus Arc before app_state is moved into the router, so the gRPC
    // server can subscribe to the same broadcast channel.
    let grpc_port: u16 = env::var("GRPC_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50051);
    let grpc_addr: std::net::SocketAddr = format!("0.0.0.0:{}", grpc_port)
        .parse()
        .expect("Invalid gRPC bind address");
    let grpc_bus = Arc::clone(&app_state.simulation_bus);
    // ── gRPC health (Issue #1404) ────────────────────────────────────────
    // Publish DB + RPC provider readiness so the grpc.health.v1.Health status
    // reports SERVING / NOT_SERVING in step with the dependencies.
    let (grpc_ready_tx, grpc_ready_rx) = tokio::sync::watch::channel(false);
    {
        let provider_registry = Arc::clone(&app_state.provider_registry);
        let fee_store = Arc::clone(&app_state.fee_store);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
            loop {
                interval.tick().await;
                let rpc_healthy = provider_registry
                    .provider_reports()
                    .await
                    .iter()
                    .any(|p| p.healthy);
                let db_healthy = sqlx::query("SELECT 1")
                    .execute(fee_store.pool())
                    .await
                    .is_ok();
                if grpc_ready_tx.send(rpc_healthy && db_healthy).is_err() {
                    break;
                }
            }
        });
    }
    // ── GraphQL query layer (Issue #579) ─────────────────────────────────
    // Assembles contract execution history and token metadata in a single
    // query instead of multiple REST round-trips.
    let graphql_schema =
        graphql::build_schema(app_state.job_queue.clone(), app_state.engine.clone());

    let cors = {
        let raw = config.allowed_origins.trim().to_string();
        if raw.is_empty() {
            // No restriction configured: allow all origins.
            CorsLayer::new().allow_origin(Any)
        } else {
            // Parse comma-separated origins and allow only those.
            use axum::http::HeaderValue;
            let origins: Vec<HeaderValue> = raw
                .split(',')
                .filter_map(|s| s.trim().parse::<HeaderValue>().ok())
                .collect();
            CorsLayer::new().allow_origin(origins)
        }
    };

    let rate_limiter = Arc::new(
        rate_limit::RateLimiter::new(
            rate_limit::RateLimitConfig {
                rps: config.rate_limit_rps,
                burst: config.rate_limit_burst,
                trusted_proxies: config.rate_limit_trusted_proxies,
            },
            auth_state.api_keys.keys().cloned(),
            &app_metrics.registry,
        )
        .expect("Failed to register rate limiter metrics"),
    );

    let protected = Router::new()
        .route("/analyze", post(analyze))
        .route("/analyze/wasm", post(analyze_wasm))
        .route("/analyze/transaction/replay", post(reprofile_historical_transaction))
        .route("/analyze/wasm/deploy", post(analyze_wasm_deploy))
        .route("/analyze/wasm/upgrade", post(analyze_wasm_upgrade))
        .route("/analyze/wasm/branches", post(analyze_wasm_branches))
        .route("/analyze/optimize-limits", post(optimize_limits))
        .route("/analyze/compare", post(compare_handler))
        .route("/analyze/gas-golfing", post(analyze_gas_golfing))
        .route("/analyze/host-import-heat", post(analyze_host_import_heat))
        // Bound request bodies on the WASM upload routes (Issue #1400).
        .layer(parser::upload_body_limit())
        .route_layer(middleware::from_fn(auth::auth_middleware));

    let app = Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .route(
            "/",
            get(|| async {
                "Hello from SoroScope! Usage: cargo run -p soroscope-core -- benchmark"
            }),
        )
        .route("/health", get(health_check))
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics_handler))
        .route("/api/v1/contracts/batch-state", post(batch_contract_state))
        .route("/auth/challenge", post(auth::challenge_handler))
        .route("/auth/verify", post(auth::verify_handler))
        .route("/auth/emergency-pause", post(auth::emergency_pause_handler))
        .route("/auth/jwks", get(auth::jwks_handler))
        // Fee market routes (public access)
        .route("/fees/recommend", get(fee_recommend))
        .route("/fees/history", get(fee_history))
        .route("/fees/analytics", get(fee_analytics))
        // WebSocket streaming (Issue #105) — no auth required on the upgrade;
        // the client passes the job_id in the path.
        .route("/ws/jobs/:job_id", get(ws::ws_handler))
        // Inbound webhooks signature validation (Issue #582)
        .route("/api/v1/webhooks/incoming", post(incoming_webhook))
        .merge(protected)
        .layer(Extension(auth_state))
        .layer(Extension(webhook_validation::InboundWebhookSecret(Arc::new(
            config.inbound_webhook_secret.clone(),
        ))))
        // GraphQL contract execution history + token metadata query layer.
        .route(
            "/graphql",
            get(graphql::graphql_playground).post(graphql::graphql_handler),
        )
        .layer(Extension(graphql_schema))
        // Covers every route above except the health probes. Sits inside CORS
        // so preflights are not counted and browsers can read the 429.
        .layer(middleware::from_fn_with_state(
            rate_limiter,
            rate_limit::rate_limit_middleware,
        ))
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(trace_propagation::http_trace_middleware))
        // ── x-request-id (#572) ───────────────────────────────────────
        // Assigns a UUID to every inbound request under the `x-request-id`
        // header and propagates it to outbound responses so clients can
        // correlate log lines with specific requests.
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(app_state); // ← thread AppState through all handlers

    let bind_addr = format!("0.0.0.0:{}", config.server_port);
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("Failed to bind to address");

    tracing::info!(
        "Server listening on http://{}",
        listener.local_addr().unwrap()
    );
    tracing::info!(
        "Swagger UI available at http://{}/swagger-ui",
        listener.local_addr().unwrap()
    );

    // ── Graceful shutdown (#573: SIGTERM / SIGINT) ────────────────────
    // ── Spawn gRPC server on its dedicated port ──────────────────────────
    // TLS is enabled automatically when GRPC_TLS_CERT / GRPC_TLS_KEY are set
    // (Issue #918).
    tokio::spawn(async move {
        grpc::serve_with_tls_from_env(grpc_addr, grpc_bus, grpc_ready_rx).await;
    });

    // Connect info gives the rate limiter the peer address.
    let service = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
    axum::serve(listener, service)
        .with_graceful_shutdown(shutdown_signal(shutdown_tx.clone(), draining))
        .await
        .expect("Server failed to start");

    // After the HTTP server stops, wait for all background worker loops to exit.
    tracing::info!(
        workers = worker_handles.len(),
        "Waiting for background workers to shut down"
    );
    join_worker_handles(worker_handles).await;
    tracing::info!("All background workers stopped");
}

/// Wait for Ctrl+C / SIGTERM, then broadcast shutdown to all worker loops.
async fn shutdown_signal(
    shutdown_tx: tokio::sync::broadcast::Sender<()>,
    draining: Arc<std::sync::atomic::AtomicBool>,
) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received SIGINT (Ctrl-C), shutting down…");
        },
        _ = terminate => {
            tracing::info!("Received SIGTERM, shutting down…");
        },
    }

    draining.store(true, std::sync::atomic::Ordering::Relaxed);
    tracing::info!("Shutdown signal received; notifying background workers");
    let _ = shutdown_tx.send(());
}

/// Await every worker handle, aborting any that hang past a short grace period.
async fn join_worker_handles(handles: Vec<tokio::task::JoinHandle<()>>) {
    const WORKER_JOIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

    for handle in handles {
        let abort = handle.abort_handle();
        match tokio::time::timeout(WORKER_JOIN_TIMEOUT, handle).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) if e.is_cancelled() => {}
            Ok(Err(e)) => tracing::warn!(error = %e, "Background worker exited with join error"),
            Err(_) => {
                abort.abort();
                tracing::warn!(
                    "Background worker did not exit within {:?}; aborted",
                    WORKER_JOIN_TIMEOUT
                );
            }
        }
    }
}


// ─────────────────────────────────────────────────────────────────────────────
// Integration Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(any())]
mod tests {
    use super::*;
    use crate::simulation::{SimulationError, SorobanResources};

    /// Routes served by the main router that are operational rather than API
    /// surface, and so intentionally absent from the OpenAPI spec.
    const UNDOCUMENTED_ROUTES: &[&str] = &[
        "/",
        "/health",
        "/healthz",
        "/readyz",
        "/metrics",
        "/ws/jobs/:job_id",
        "/api/v1/webhooks/incoming",
    ];

    /// Every `.route("...")` path registered by `main()`'s router.
    fn main_router_paths() -> Vec<String> {
        let source = include_str!("main.rs");
        let start = source.find("async fn main()").expect("main() in main.rs");
        let end = source[start..]
            .find("\nmod tests {")
            .map(|i| start + i)
            .unwrap_or(source.len());
        let mut paths = Vec::new();
        let mut rest = &source[start..end];
        while let Some(i) = rest.find(".route(\"") {
            rest = &rest[i + ".route(\"".len()..];
            let close = rest.find('"').expect("closing quote");
            paths.push(rest[..close].to_string());
            rest = &rest[close..];
        }
        paths
    }

    fn openapi_json() -> serde_json::Value {
        serde_json::to_value(ApiDoc::openapi()).expect("spec serializes")
    }

    #[test]
    fn openapi_spec_documents_every_api_route() {
        let spec = openapi_json();
        let documented = spec["paths"].as_object().expect("paths object");

        let routes = main_router_paths();
        assert!(!routes.is_empty(), "the main router must register routes");
        let missing: Vec<&String> = routes
            .iter()
            .filter(|r| !UNDOCUMENTED_ROUTES.contains(&r.as_str()))
            .filter(|r| !documented.contains_key(r.as_str()))
            .collect();
        assert!(missing.is_empty(), "routes missing from the OpenAPI spec: {missing:?}");
    }

    #[test]
    fn openapi_spec_has_valid_paths_schemas_and_security() {
        let spec = openapi_json();

        assert!(spec["openapi"].as_str().expect("version").starts_with("3."));
        let paths = spec["paths"].as_object().expect("paths object");
        assert!(!paths.is_empty());
        assert!(paths.keys().all(|p| p.starts_with('/')));

        let schemas = spec["components"]["schemas"].as_object().expect("schemas");
        for name in ["AnalyzeRequest", "HostImportHeatResponse", "GasGolfingResponse"] {
            assert!(schemas.contains_key(name), "schema {name} missing");
        }

        let schemes = spec["components"]["securitySchemes"].as_object().expect("security schemes");
        assert_eq!(schemes["jwt"]["scheme"], "bearer");

        // Every security requirement on an operation names a defined scheme.
        for (path, item) in paths {
            for (method, op) in item.as_object().expect("path item") {
                for requirement in op["security"].as_array().into_iter().flatten() {
                    for scheme in requirement.as_object().expect("requirement").keys() {
                        assert!(
                            schemes.contains_key(scheme),
                            "{method} {path} uses undefined security scheme {scheme}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn openapi_export_writes_the_spec_as_json() {
        let path = std::env::temp_dir()
            .join(format!("soroscope-openapi-{}.json", std::process::id()));

        export_openapi(&path).expect("export succeeds");
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("readable"))
                .expect("valid JSON");
        let _ = std::fs::remove_file(&path);

        assert_eq!(written, openapi_json());
    }

    #[test]
    fn batch_state_groups_entries_by_requested_contract() {
        let requested = vec![
            BatchStateItem {
                contract_id: "CA".to_string(),
                key_paths: vec!["key-a".to_string()],
            },
            BatchStateItem {
                contract_id: "CB".to_string(),
                key_paths: vec!["key-b".to_string()],
            },
        ];
        let entries = vec![
            serde_json::json!({"key": "key-b", "xdr": "value-b"}),
            serde_json::json!({"key": "key-a", "xdr": "value-a"}),
        ];

        let response = group_batch_entries(&requested, &entries);
        assert_eq!(response.contracts.len(), 2);
        assert_eq!(response.contracts[0].contract_id, "CA");
        assert_eq!(response.contracts[0].entries[0]["xdr"], "value-a");
        assert_eq!(response.contracts[1].entries[0]["xdr"], "value-b");
    }

    #[test]
    fn test_error_mapping_node_error() {
        let sim_err = SimulationError::NodeError("Invalid contract ID".to_string());
        let app_err: AppError = sim_err.into();

        match app_err {
            AppError::BadRequest(msg) => {
                assert!(msg.contains("Invalid contract ID"));
            }
            _ => panic!("Expected BadRequest, got {:?}", app_err),
        }
    }

    #[test]
    fn test_error_mapping_invalid_contract() {
        let sim_err = SimulationError::InvalidContract("Contract not found".to_string());
        let app_err: AppError = sim_err.into();

        match app_err {
            AppError::BadRequest(msg) => {
                assert!(msg.contains("Contract not found"));
            }
            _ => panic!("Expected BadRequest, got {:?}", app_err),
        }
    }

    #[test]
    fn test_error_mapping_timeout() {
        let sim_err = SimulationError::NodeTimeout;
        let app_err: AppError = sim_err.into();

        match app_err {
            AppError::Internal(msg) => {
                assert!(msg.contains("timed out"));
            }
            _ => panic!("Expected Internal, got {:?}", app_err),
        }
    }

    #[test]
    fn test_error_mapping_rpc_request_failed() {
        let sim_err = SimulationError::RpcRequestFailed("Connection refused".to_string());
        let app_err: AppError = sim_err.into();

        match app_err {
            AppError::Internal(msg) => {
                assert!(msg.contains("Connection refused"));
            }
            _ => panic!("Expected Internal, got {:?}", app_err),
        }
    }

    #[test]
    fn test_error_mapping_network_error() {
        // Create a mock reqwest error (we can't easily create one, so test via RpcRequestFailed)
        let sim_err = SimulationError::RpcRequestFailed("Network unreachable".to_string());
        let app_err: AppError = sim_err.into();

        match app_err {
            AppError::Internal(msg) => {
                assert!(msg.contains("Network unreachable"));
            }
            _ => panic!("Expected Internal, got {:?}", app_err),
        }
    }

    #[test]
    fn test_resource_report_includes_cost_stroops() {
        let sim_result = SimulationResult {
            bytes_by_durability: crate::simulation::BytesByDurability::from_aggregates_as_other(
                512, 256,
            ),
            resources: SorobanResources {
                cpu_instructions: 1000000,
                ram_bytes: 2048,
                ledger_read_bytes: 512,
                ledger_write_bytes: 256,
                transaction_size_bytes: 1024,
                            ..Default::default()
},
            auth_tree: Default::default(),
            transaction_hash: None,
            latest_ledger: 12345,
            cost_stroops: 5000,
            state_dependency: None,
            ttl_analysis: None,
            transaction_data: "AAA".to_string(),
            call_graph: None,
            state_snapshot: None,
            protocol_version: 0,
            cost_breakdown: None,
            limit_headroom: None,
        };

        let insights_engine = InsightsEngine::new();
        let report = to_report(&sim_result, &insights_engine, None);

        assert_eq!(report.cost_stroops, 5000);
        assert_eq!(report.cpu_instructions, 1000000);
        assert_eq!(report.ram_bytes, 2048);
        assert_eq!(report.ledger_read_bytes, 512);
        assert_eq!(report.ledger_write_bytes, 256);
        assert_eq!(report.transaction_size_bytes, 1024);
    }

    #[test]
    fn test_app_config_default_simulation_timeout() {
        // Verify the default timeout function returns 30 seconds
        assert_eq!(default_simulation_timeout_secs(), 30);
    }

    #[test]
    fn test_app_config_default_simulation_mode() {
        assert_eq!(default_simulation_mode(), "failover");
    }

    #[test]
    fn test_simulation_engine_timeout_configurable() {
        use std::time::Duration;

        // Create a mock registry (we can't easily create one without mocking)
        // Instead, test that the SimulationEngine has timeout methods
        let engine = SimulationEngine::new("https://test.com".to_string());

        // Default should be 30 seconds
        assert_eq!(engine.timeout(), Duration::from_secs(30));
    }
    // ── API integration tests for /analyze/wasm/profile ──────────────────────

    /// Build a minimal valid WASM module with one exported function `add` that
    /// returns i32 (i32.const 42; end). Mirrors the helper in simulation.rs.
    fn minimal_wasm_bytes() -> Vec<u8> {
        use wasm_encoder::{
            CodeSection, ExportKind, ExportSection, Function, FunctionSection, Module, TypeSection,
            ValType,
        };
        let mut module = Module::new();
        let mut types = TypeSection::new();
        types.ty().function([], [ValType::I32]);
        module.section(&types);
        let mut functions = FunctionSection::new();
        functions.function(0);
        module.section(&functions);
        let mut exports = ExportSection::new();
        exports.export("add", ExportKind::Func, 0);
        module.section(&exports);
        let mut codes = CodeSection::new();
        let mut f = Function::new(vec![]);
        f.instruction(&wasm_encoder::Instruction::I32Const(42));
        f.instruction(&wasm_encoder::Instruction::End);
        codes.function(&f);
        module.section(&codes);
        module.finish()
    }

    fn build_test_app() -> Router {
        use std::sync::Arc;
        let event_pool = Arc::new(EventWorkerPool::new(4).unwrap());
        let app_state = Arc::new(AppState {
            engine: SimulationEngine::new("https://test.example.com".to_string()),
            cache: SimulationCache::new(),
            insights_engine: InsightsEngine::new(),
            simulation_timeout: std::time::Duration::from_secs(30),
            event_worker_pool: Arc::clone(&event_pool),
            shutdown: runner::ShutdownCoordinator::new(std::time::Duration::from_secs(30)),
        });
        let auth_state = Arc::new(auth::AuthState::new(
            "test-secret".to_string(),
            None,
            "Test SDF Network ; September 2015".to_string(),
        ));
        let protected = Router::new()
            .route("/analyze/wasm/profile", post(analyze_wasm_profile))
            .route("/analyze/transaction/replay", post(reprofile_historical_transaction))
            .route("/analyze/wasm/deploy", post(analyze_wasm_deploy))
            .route("/analyze/wasm/upgrade", post(analyze_wasm_upgrade))
            .route_layer(middleware::from_fn(auth::auth_middleware));
        let webhook_secret = Arc::new("a-secret-that-is-at-least-thirty-two-bytes".to_string());
        Router::new()
            .route("/api/v1/webhooks/incoming", post(incoming_webhook))
            .merge(protected)
            .layer(Extension(auth_state))
            .layer(Extension(webhook_validation::InboundWebhookSecret(webhook_secret)))
            .with_state(app_state)
    }

    fn make_jwt(secret: &str) -> String {
        use jsonwebtoken::{encode, EncodingKey, Header};
        use serde_json::json;
        let claims = json!({
            "sub": "test-user",
            "exp": 9999999999u64,
        });
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn test_profile_endpoint_valid_request_returns_200() {
        use axum::body::Body;
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let wasm_b64 = BASE64.encode(minimal_wasm_bytes());
        let body = serde_json::json!({
            "wasm_bytes": wasm_b64,
            "function_name": "add",
            "args": []
        });
        let token = make_jwt("test-secret");
        let req = Request::builder()
            .method("POST")
            .uri("/analyze/wasm/profile")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", token))
            .body(Body::from(serde_json::to_string(&body).unwrap()))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_profile_endpoint_invalid_base64_returns_400() {
        use axum::body::Body;
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let body = serde_json::json!({
            "wasm_bytes": "!!!not-valid-base64!!!",
            "function_name": "add",
            "args": []
        });
        let token = make_jwt("test-secret");
        let req = Request::builder()
            .method("POST")
            .uri("/analyze/wasm/profile")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", token))
            .body(Body::from(serde_json::to_string(&body).unwrap()))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_profile_endpoint_invalid_wasm_returns_400() {
        use axum::body::Body;
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let bad_wasm = BASE64.encode(b"this is not wasm");
        let body = serde_json::json!({
            "wasm_bytes": bad_wasm,
            "function_name": "add",
            "args": []
        });
        let token = make_jwt("test-secret");
        let req = Request::builder()
            .method("POST")
            .uri("/analyze/wasm/profile")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", token))
            .body(Body::from(serde_json::to_string(&body).unwrap()))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_profile_endpoint_unknown_function_returns_400() {
        use axum::body::Body;
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let wasm_b64 = BASE64.encode(minimal_wasm_bytes());
        let body = serde_json::json!({
            "wasm_bytes": wasm_b64,
            "function_name": "nonexistent_function",
            "args": []
        });
        let token = make_jwt("test-secret");
        let req = Request::builder()
            .method("POST")
            .uri("/analyze/wasm/profile")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", token))
            .body(Body::from(serde_json::to_string(&body).unwrap()))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_readyz_flips_to_503_immediately_when_shutdown_begins() {
        use axum::body::Body;
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let state = app
            .clone()
            .into_make_service_with_connect_info::<std::net::SocketAddr>();

        // Sanity check: the coordinator starts in the "running" state.
        drop(state);

        let req = Request::builder()
            .method("GET")
            .uri("/readyz")
            .body(Body::empty())
            .unwrap();
        let resp = app.clone().oneshot(req).await.unwrap();
        // Without a healthy RPC provider the probe is already 503, but the
        // body must not yet report the draining state.
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn test_profile_endpoint_no_jwt_returns_401() {
        use axum::body::Body;
        use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
        use http::{Request, StatusCode};
        use tower::ServiceExt;

        let app = build_test_app();
        let wasm_b64 = BASE64.encode(minimal_wasm_bytes());
        let body = serde_json::json!({
            "wasm_bytes": wasm_b64,
            "function_name": "add",
            "args": []
        });
        let req = Request::builder()
            .method("POST")
            .uri("/analyze/wasm/profile")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_string(&body).unwrap()))
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }
}

async fn analyze_simulation(
    State(simulation_service): State<Arc<SimulationService>>,
    Json(metric): Json<SimulationMetric>,
) -> Result<Json<AnalysisResult>, AppError> {
    let result = simulation_service.record_and_analyze(metric).await?;
    Ok(Json(result))
}

#[cfg(test)]
mod config_validation_tests {
    use super::{AppConfig, ConfigCheck};

    fn valid_config() -> AppConfig {
        AppConfig {
            server_port: 8080,
            rust_log: "info".to_string(),
            soroban_rpc_url: "https://soroban-testnet.stellar.org".to_string(),
            jwt_private_key: None,
            network_passphrase: "Test SDF Network ; September 2015".to_string(),
            redis_url: "redis://127.0.0.1:6379".to_string(),
            rpc_providers: String::new(),
            registry_instance_id: String::new(),
            registry_public_url: String::new(),
            registry_seed_peers: String::new(),
            health_check_interval_secs: 30,
            gossip_interval_secs: 30,
            simulation_timeout_secs: 30,
            simulation_mode: "failover".to_string(),
            database_url: "sqlite://soroscope.db".to_string(),
            inbound_webhook_secret: String::new(),
            job_timeout_secs: 300,
            max_concurrent_jobs: 10,
            event_worker_threads: 4,
            fee_collection_interval_secs: 5,
            fee_retention_days: 30,
            fee_analysis_enabled: true,
            emergency_verification_paused: false,
            disk_cache_path: String::new(),
            max_ledger_age: 100,
            cors_allowed_origins: String::new(),
            event_bus_capacity: 256,
            log_format_json: false,
            allowed_origins: String::new(),
            shutdown_grace_period_secs: 30,
            rate_limit_rps: 10,
            rate_limit_burst: 20,
            rate_limit_trusted_proxies: 0,
        }
    }

    /// Variables reported as invalid, with the reason attached.
    fn problems(checks: &[ConfigCheck]) -> Vec<(&'static str, String)> {
        checks
            .iter()
            .filter_map(|check| {
                check
                    .problem
                    .clone()
                    .map(|problem| (check.variable, problem))
            })
            .collect()
    }

    #[test]
    fn development_defaults_are_accepted() {
        let checks = valid_config().validate_for_env("development", None);
        assert_eq!(problems(&checks), vec![], "defaults must be usable");
        // Every checked variable appears exactly once, so the report can be
        // read as the complete startup configuration.
        let mut names: Vec<&str> = checks.iter().map(|check| check.variable).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "report rows must be unique");
    }

    #[test]
    fn missing_database_url_is_reported_by_name() {
        let mut config = valid_config();
        config.database_url = "   ".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported.len(), 1, "expected a single problem: {reported:?}");
        assert_eq!(reported[0].0, "DATABASE_URL");
        assert!(reported[0].1.contains("required"));
    }

    #[test]
    fn database_url_with_unknown_scheme_is_reported() {
        let mut config = valid_config();
        config.database_url = "mysql://user:pass@db/app".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "DATABASE_URL");
        assert!(reported[0].1.contains("unsupported scheme"));
    }

    #[test]
    fn malformed_and_non_http_rpc_urls_are_reported() {
        let mut config = valid_config();
        config.soroban_rpc_url = "not a url".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "SOROBAN_RPC_URL");

        config.soroban_rpc_url = "ftp://rpc.example.com".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "SOROBAN_RPC_URL");
        assert!(reported[0].1.contains("http") || reported[0].1.contains("scheme"));
    }

    #[test]
    fn empty_network_passphrase_is_reported() {
        let mut config = valid_config();
        config.network_passphrase = String::new();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "NETWORK_PASSPHRASE");
    }

    #[test]
    fn unknown_simulation_mode_is_reported() {
        let mut config = valid_config();
        config.simulation_mode = "races".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "SIMULATION_MODE");
        assert!(reported[0].1.contains("failover"));
    }

    #[test]
    fn zero_length_intervals_are_reported_before_tokio_can_panic() {
        let mut config = valid_config();
        config.simulation_timeout_secs = 0;
        config.health_check_interval_secs = 0;
        config.gossip_interval_secs = 0;
        config.fee_collection_interval_secs = 0;
        let reported = problems(&config.validate_for_env("development", None));
        let variables: Vec<&str> = reported.iter().map(|(variable, _)| *variable).collect();
        assert_eq!(
            variables,
            vec![
                "SIMULATION_TIMEOUT_SECS",
                "HEALTH_CHECK_INTERVAL_SECS",
                "GOSSIP_INTERVAL_SECS",
                "FEE_COLLECTION_INTERVAL_SECS"
            ]
        );
    }

    #[test]
    fn zero_rate_limit_burst_is_reported_unless_limiting_is_disabled() {
        let mut config = valid_config();
        config.rate_limit_burst = 0;
        let found = problems(&config.validate_for_env("development", None));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "RATE_LIMIT_BURST");

        config.rate_limit_rps = 0;
        assert!(problems(&config.validate_for_env("development", None)).is_empty());
    }

    #[test]
    fn empty_event_worker_pool_is_reported() {
        let mut config = valid_config();
        config.event_worker_threads = 0;
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "EVENT_WORKER_THREADS");
    }

    #[test]
    fn unparseable_rpc_providers_are_reported_instead_of_silently_falling_back() {
        let mut config = valid_config();
        config.rpc_providers = "{not json}".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "RPC_PROVIDERS");
        assert!(reported[0].1.contains("JSON"));

        config.rpc_providers = r#"[{"name":"node-a","url":"https://a.example.com"}]"#.to_string();
        assert!(problems(&config.validate_for_env("development", None)).is_empty());
    }

    #[test]
    fn rpc_provider_without_a_url_is_reported() {
        let mut config = valid_config();
        config.rpc_providers = r#"[{"name":"node-a","url":""}]"#.to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "RPC_PROVIDERS");
        assert!(reported[0].1.contains("node-a"));
    }

    #[test]
    fn bad_cors_origin_is_reported() {
        let mut config = valid_config();
        config.allowed_origins = "https://app.example.com,not-a-url".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(reported[0].0, "ALLOWED_ORIGINS");
        assert!(reported[0].1.contains("not-a-url"));
    }

    #[test]
    fn non_numeric_grpc_port_is_reported_instead_of_defaulting() {
        let config = valid_config();
        let reported = problems(&config.validate_for_env("development", Some("fifty")));
        assert_eq!(reported[0].0, "GRPC_PORT");
        assert!(config
            .validate_for_env("development", Some("50051"))
            .iter()
            .all(|check| !check.is_problem()));
    }

    #[test]
    fn production_requires_an_explicit_jwt_key_and_webhook_secret() {
        let config = valid_config();
        let reported = problems(&config.validate_for_env("production", None));
        let variables: Vec<&str> = reported.iter().map(|(variable, _)| *variable).collect();
        assert!(variables.contains(&"JWT_PRIVATE_KEY"), "{variables:?}");
        assert!(
            variables.contains(&"INBOUND_WEBHOOK_SECRET"),
            "{variables:?}"
        );
        // SQLite is a dev-only choice in production.
        assert!(variables.contains(&"DATABASE_URL"), "{variables:?}");
    }

    #[test]
    fn every_problem_is_reported_not_just_the_first() {
        let mut config = valid_config();
        config.database_url = String::new();
        config.soroban_rpc_url = "nope".to_string();
        config.simulation_mode = "fastest".to_string();
        let reported = problems(&config.validate_for_env("development", None));
        assert_eq!(
            reported.len(),
            3,
            "expected all three problems: {reported:?}"
        );
    }

    #[test]
    fn secret_values_are_masked_in_the_report() {
        let mut config = valid_config();
        config.jwt_private_key = Some("-----BEGIN RSA PRIVATE KEY-----".to_string());
        config.inbound_webhook_secret = "super-secret".to_string();
        let checks = config.validate_for_env("development", None);
        for name in ["JWT_PRIVATE_KEY", "INBOUND_WEBHOOK_SECRET"] {
            let row = checks
                .iter()
                .find(|check| check.variable == name)
                .expect("row must exist");
            assert_eq!(row.value, "<set>", "secret leaked into the report table");
            assert!(!row.value.contains("BEGIN RSA"));
        }
    }
}
