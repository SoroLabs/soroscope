//! Building blocks for the `/healthz` and `/readyz` probes.
//!
//! `/healthz` (liveness) only reports build information: it must stay cheap
//! and must never depend on anything outside the process.
//!
//! `/readyz` (readiness) runs its dependency checks concurrently, each bounded
//! by [`CHECK_TIMEOUT`], so the probe answers in about that long at worst. Set
//! the Kubernetes `timeoutSeconds` above it (e.g. 3), as the default is 1s.
//!
//! The endpoint is unauthenticated and every run reaches upstream services, so
//! results are reused for [`CACHE_TTL`] and concurrent probes share one run.

use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::future::Future;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Upper bound for a single dependency check.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a set of check results is reused.
pub const CACHE_TTL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize)]
pub struct Liveness {
    pub status: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    /// Commit the binary was built from, when `GIT_SHA` was set at build time.
    pub git_sha: Option<&'static str>,
    pub profile: &'static str,
}

/// Body of `/healthz`. Everything is resolved at compile time.
pub fn liveness() -> Liveness {
    Liveness {
        status: "ok",
        name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        git_sha: option_env!("GIT_SHA"),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Ok,
    Unhealthy,
    Timeout,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckReport {
    pub status: CheckStatus,
    pub latency_ms: u64,
}

/// Results keyed by dependency name.
pub type CheckReports = BTreeMap<&'static str, CheckReport>;

/// Run one dependency check, giving up after `timeout`.
///
/// Error details are only logged: they can contain internal URLs and the
/// endpoint is public.
pub async fn run_check<E: Display>(
    name: &'static str,
    timeout: Duration,
    check: impl Future<Output = Result<(), E>>,
) -> (&'static str, CheckReport) {
    let start = Instant::now();
    let status = match tokio::time::timeout(timeout, check).await {
        Ok(Ok(())) => CheckStatus::Ok,
        Ok(Err(error)) => {
            tracing::warn!(check = name, %error, "Readiness check failed");
            CheckStatus::Unhealthy
        }
        Err(_) => {
            tracing::warn!(check = name, ?timeout, "Readiness check timed out");
            CheckStatus::Timeout
        }
    };
    let latency_ms = start.elapsed().as_millis() as u64;
    (name, CheckReport { status, latency_ms })
}

/// True when every check passed.
pub fn all_ok(reports: &CheckReports) -> bool {
    reports.values().all(|r| r.status == CheckStatus::Ok)
}

/// Short-lived cache of the last check results.
pub struct ReadinessCache {
    ttl: Duration,
    last: Mutex<Option<(Instant, CheckReports)>>,
}

impl ReadinessCache {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            last: Mutex::new(None),
        }
    }

    /// Return the cached results, or run `checks` when they have expired.
    /// The lock is held during the run so concurrent callers wait for its
    /// result instead of starting their own; `checks` must be time-bounded.
    pub async fn get_or_run<F, Fut>(&self, checks: F) -> CheckReports
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = CheckReports>,
    {
        let mut last = self.last.lock().await;
        if let Some((at, reports)) = last.as_ref() {
            if at.elapsed() < self.ttl {
                return reports.clone();
            }
        }
        let reports = checks().await;
        *last = Some((Instant::now(), reports.clone()));
        reports
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn liveness_reports_build_info() {
        let body = serde_json::to_value(liveness()).unwrap();
        assert_eq!(body["status"], "ok");
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
        assert!(body.get("git_sha").is_some());
    }

    #[tokio::test]
    async fn check_reports_success_and_failure() {
        let ok = run_check("a", CHECK_TIMEOUT, async { Ok::<_, String>(()) }).await;
        let failed = run_check("b", CHECK_TIMEOUT, async { Err("http://secret") }).await;
        assert_eq!(ok.1.status, CheckStatus::Ok);
        assert_eq!(failed.1.status, CheckStatus::Unhealthy);
        assert!(!serde_json::to_string(&failed.1).unwrap().contains("secret"));

        assert!(all_ok(&BTreeMap::from([ok.clone()])));
        assert!(!all_ok(&BTreeMap::from([ok, failed])));
    }

    #[tokio::test(start_paused = true)]
    async fn hung_check_times_out() {
        let hung = std::future::pending::<Result<(), String>>();
        let (_, report) = run_check("hung", CHECK_TIMEOUT, hung).await;
        assert_eq!(report.status, CheckStatus::Timeout);
        assert!(!all_ok(&BTreeMap::from([("hung", report)])));
    }

    #[tokio::test]
    async fn concurrent_probes_share_one_run_until_expiry() {
        let runs = AtomicUsize::new(0);
        let checks = || async {
            runs.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            CheckReports::new()
        };

        let cache = ReadinessCache::new(Duration::from_secs(60));
        tokio::join!(cache.get_or_run(checks), cache.get_or_run(checks));
        assert_eq!(runs.load(Ordering::SeqCst), 1);

        let expired = ReadinessCache::new(Duration::ZERO);
        expired.get_or_run(checks).await;
        expired.get_or_run(checks).await;
        assert_eq!(runs.load(Ordering::SeqCst), 3);
    }
}
