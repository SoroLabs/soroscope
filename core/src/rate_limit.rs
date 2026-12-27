//! Token-bucket rate limiting for the public HTTP API.
//!
//! Every client gets a bucket holding up to `RATE_LIMIT_BURST` tokens that
//! refills at `RATE_LIMIT_RPS` tokens per second. A request costs one token;
//! with none left it is answered with `429 Too Many Requests`, the standard
//! error envelope and a `Retry-After` header.
//!
//! This runs before authentication and covers every route except the health
//! probes. The per-minute tier quotas in [`crate::auth`] apply on top of it.

use axum::{
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{header, HeaderMap, HeaderValue},
    middleware::Next,
    response::{IntoResponse, Response},
};
use prometheus::{IntCounterVec, Opts, Registry};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::errors::AppError;

/// Probe endpoints that are never limited, so a busy instance is not mistaken
/// for a dead one by the orchestrator.
const EXEMPT_PATHS: &[&str] = &["/health", "/healthz", "/readyz"];

/// Limits applied to each client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitConfig {
    /// Sustained requests per second. `0` disables rate limiting.
    pub rps: u32,
    /// Requests a client may send at once before `rps` applies (at least 1).
    pub burst: u32,
    /// Number of reverse proxies in front of the server that append to
    /// `X-Forwarded-For`. `0` ignores the header, since clients can forge it.
    pub trusted_proxies: usize,
}

/// Identity a bucket belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ClientKey {
    Ip(IpAddr),
    /// SHA-256 of a recognised API key.
    ApiKey([u8; 32]),
}

impl ClientKey {
    fn label(&self) -> &'static str {
        match self {
            Self::Ip(_) => "ip",
            Self::ApiKey(_) => "api_key",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Bucket {
    tokens: f64,
    updated: Instant,
}

struct Buckets {
    by_client: HashMap<ClientKey, Bucket>,
    last_sweep: Instant,
}

/// Shared rate limiter state; install it with [`rate_limit_middleware`].
pub struct RateLimiter {
    config: RateLimitConfig,
    /// Accepted API keys, in the form `AuthState::api_keys` stores them.
    api_keys: HashSet<String>,
    buckets: Mutex<Buckets>,
    rejected_total: IntCounterVec,
}

impl RateLimiter {
    /// Create a limiter and register its rejection counter with `registry`.
    ///
    /// Only keys in `api_keys` get a bucket of their own. Requests with an
    /// unknown key are limited by IP, otherwise a client could send a new
    /// random key each time and never be limited.
    pub fn new(
        config: RateLimitConfig,
        api_keys: impl IntoIterator<Item = String>,
        registry: &Registry,
    ) -> Result<Self, prometheus::Error> {
        let rejected_total = IntCounterVec::new(
            Opts::new(
                "rate_limited_requests_total",
                "Total number of requests rejected by the rate limiter",
            ),
            &["endpoint", "key_type"],
        )?;
        registry.register(Box::new(rejected_total.clone()))?;

        Ok(Self {
            config: RateLimitConfig {
                burst: config.burst.max(1),
                ..config
            },
            api_keys: api_keys.into_iter().collect(),
            buckets: Mutex::new(Buckets {
                by_client: HashMap::new(),
                last_sweep: Instant::now(),
            }),
            rejected_total,
        })
    }

    /// Take one token for `key`, or return how long until one is available.
    fn try_acquire(&self, key: ClientKey, now: Instant) -> Result<(), Duration> {
        let rps = f64::from(self.config.rps);
        let burst = f64::from(self.config.burst);
        let refilled = |bucket: &Bucket| {
            let elapsed = now.saturating_duration_since(bucket.updated);
            (bucket.tokens + elapsed.as_secs_f64() * rps).min(burst)
        };

        let mut buckets = self.buckets.lock().unwrap_or_else(|e| e.into_inner());

        // A full bucket is the same as no bucket. Dropping them once per
        // refill period bounds memory without scanning on every request.
        let sweep_every = Duration::from_secs_f64((burst / rps).max(1.0));
        if now.saturating_duration_since(buckets.last_sweep) >= sweep_every {
            buckets.by_client.retain(|_, b| refilled(b) < burst);
            buckets.last_sweep = now;
        }

        let bucket = buckets.by_client.entry(key).or_insert(Bucket {
            tokens: burst,
            updated: now,
        });
        bucket.tokens = refilled(bucket);
        bucket.updated = now;

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else {
            Err(Duration::from_secs_f64((1.0 - bucket.tokens) / rps))
        }
    }

    fn client_key(&self, req: &Request) -> ClientKey {
        self.known_api_key(req.headers())
            .map(ClientKey::ApiKey)
            .unwrap_or_else(|| ClientKey::Ip(self.client_ip(req)))
    }

    /// Digest of the presented API key, if it is one the server accepts.
    fn known_api_key(&self, headers: &HeaderMap) -> Option<[u8; 32]> {
        let presented = headers.get("x-api-key")?.to_str().ok()?;
        let digest: [u8; 32] = Sha256::digest(presented.as_bytes()).into();
        // `auth_middleware` accepts both the hashed and the verbatim form.
        (self.api_keys.contains(&hex::encode(digest)) || self.api_keys.contains(presented))
            .then_some(digest)
    }

    fn client_ip(&self, req: &Request) -> IpAddr {
        let ip = forwarded_ip(req.headers(), self.config.trusted_proxies)
            .or_else(|| {
                req.extensions()
                    .get::<ConnectInfo<SocketAddr>>()
                    .map(|info| info.0.ip())
            })
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
        normalize_ip(ip)
    }
}

/// Client address from `X-Forwarded-For`, given how many trusted proxies
/// append to it. Counted from the right: anything further left was supplied by
/// the client and cannot be believed.
fn forwarded_ip(headers: &HeaderMap, trusted_proxies: usize) -> Option<IpAddr> {
    let hops: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .collect();
    let hop = *hops.iter().rev().nth(trusted_proxies.checked_sub(1)?)?;
    hop.parse::<IpAddr>()
        .or_else(|_| hop.parse::<SocketAddr>().map(|addr| addr.ip()))
        .ok()
}

/// Group IPv6 clients by /64, the smallest block normally given to one
/// subscriber, so rotating addresses inside it does not reset the limit.
fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & (!0u128 << 64))),
        v4 => v4,
    }
}

/// Reject requests from clients that have exhausted their token bucket.
pub async fn rate_limit_middleware(
    State(limiter): State<Arc<RateLimiter>>,
    req: Request,
    next: Next,
) -> Response {
    if limiter.config.rps == 0 || EXEMPT_PATHS.contains(&req.uri().path()) {
        return next.run(req).await;
    }

    let key = limiter.client_key(&req);
    let Err(wait) = limiter.try_acquire(key, Instant::now()) else {
        return next.run(req).await;
    };

    // The route pattern, never the raw path, keeps label cardinality bounded.
    let endpoint = req
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str);
    limiter
        .rejected_total
        .with_label_values(&[endpoint, key.label()])
        .inc();
    tracing::debug!(endpoint, key_type = key.label(), "request rate limited");

    let retry_after = (wait.as_secs_f64().ceil() as u64).max(1);
    let mut response = AppError::TooManyRequests(format!(
        "rate limit exceeded, retry in {retry_after} second(s)"
    ))
    .into_response();
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(retry_after));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::StatusCode,
        middleware::from_fn_with_state,
        routing::get,
        Router,
    };
    use tower::ServiceExt;

    fn limiter(rps: u32, burst: u32, trusted_proxies: usize) -> (Arc<RateLimiter>, Registry) {
        let registry = Registry::new();
        let config = RateLimitConfig {
            rps,
            burst,
            trusted_proxies,
        };
        let keys = [hex::encode(Sha256::digest(b"valid-key"))];
        let limiter = RateLimiter::new(config, keys, &registry).unwrap();
        (Arc::new(limiter), registry)
    }

    fn app(limiter: &Arc<RateLimiter>) -> Router {
        Router::new()
            .route("/jobs/:id", get(|| async { "ok" }))
            .route("/health", get(|| async { "ok" }))
            .route("/healthz", get(|| async { "ok" }))
            .route("/readyz", get(|| async { "ok" }))
            .layer(from_fn_with_state(
                Arc::clone(limiter),
                rate_limit_middleware,
            ))
    }

    async fn send(app: &Router, path: &str, peer: &str, headers: &[(&str, &str)]) -> Response {
        let mut req = Request::builder().uri(path);
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let mut req = req.body(Body::empty()).unwrap();
        let peer = SocketAddr::new(peer.parse().unwrap(), 1234);
        req.extensions_mut().insert(ConnectInfo(peer));
        app.clone().oneshot(req).await.unwrap()
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn bucket_allows_burst_then_refills_at_rps() {
        let (limiter, _) = limiter(2, 3, 0);
        let key = ClientKey::Ip(ip("10.0.0.1"));
        let t0 = Instant::now();

        for _ in 0..3 {
            assert!(limiter.try_acquire(key, t0).is_ok());
        }
        assert_eq!(
            limiter.try_acquire(key, t0),
            Err(Duration::from_millis(500))
        );

        let t1 = t0 + Duration::from_millis(500);
        assert!(limiter.try_acquire(key, t1).is_ok());
        assert!(limiter.try_acquire(key, t1).is_err());

        // A long idle period never accumulates more than the burst.
        let t2 = t1 + Duration::from_secs(3600);
        for _ in 0..3 {
            assert!(limiter.try_acquire(key, t2).is_ok());
        }
        assert!(limiter.try_acquire(key, t2).is_err());
    }

    #[test]
    fn idle_buckets_are_evicted() {
        let (limiter, _) = limiter(10, 10, 0);
        let t0 = Instant::now();
        for i in 0..100u8 {
            let key = ClientKey::Ip(IpAddr::from([10, 0, 0, i]));
            limiter.try_acquire(key, t0).unwrap();
        }
        let later = t0 + Duration::from_secs(5);
        limiter
            .try_acquire(ClientKey::Ip(ip("10.1.0.0")), later)
            .unwrap();
        assert_eq!(limiter.buckets.lock().unwrap().by_client.len(), 1);
    }

    #[tokio::test]
    async fn rejects_with_envelope_retry_after_and_metric() {
        let (limiter, registry) = limiter(1, 1, 0);
        let app = app(&limiter);
        let ok = send(&app, "/jobs/1", "10.0.0.1", &[]).await;
        assert_eq!(ok.status(), StatusCode::OK);

        let limited = send(&app, "/jobs/2", "10.0.0.1", &[]).await;
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(limited.headers()[header::RETRY_AFTER], "1");
        assert_eq!(
            limited.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let body = to_bytes(limited.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["status"], 429);
        assert_eq!(body["title"], "Too Many Requests");

        let families = registry.gather();
        assert_eq!(families[0].name(), "rate_limited_requests_total");
        let count = limiter
            .rejected_total
            .with_label_values(&["/jobs/:id", "ip"]);
        assert_eq!(count.get(), 1);

        // Other clients are unaffected.
        let other = send(&app, "/jobs/1", "10.0.0.2", &[]).await;
        assert_eq!(other.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn probes_are_exempt_and_zero_rps_disables_limiting() {
        let (strict, _) = limiter(1, 1, 0);
        let strict = app(&strict);
        for path in ["/health", "/healthz", "/readyz"] {
            for _ in 0..5 {
                let res = send(&strict, path, "10.0.0.1", &[]).await;
                assert_eq!(res.status(), StatusCode::OK);
            }
        }

        let (disabled, _) = limiter(0, 1, 0);
        let disabled = app(&disabled);
        for _ in 0..5 {
            let res = send(&disabled, "/jobs/1", "10.0.0.1", &[]).await;
            assert_eq!(res.status(), StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn only_recognised_api_keys_get_their_own_bucket() {
        let (limiter, _) = limiter(1, 1, 0);
        let app = app(&limiter);
        let status = |key: &'static str, peer: &'static str| {
            let app = app.clone();
            async move {
                send(&app, "/jobs/1", peer, &[("x-api-key", key)])
                    .await
                    .status()
            }
        };

        assert_eq!(status("bogus-1", "10.0.0.1").await, StatusCode::OK);
        assert_eq!(
            status("bogus-2", "10.0.0.1").await,
            StatusCode::TOO_MANY_REQUESTS
        );
        // A real key is independent of its IP, and shared across IPs.
        assert_eq!(status("valid-key", "10.0.0.1").await, StatusCode::OK);
        assert_eq!(
            status("valid-key", "10.0.0.2").await,
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[tokio::test]
    async fn forged_forwarded_for_does_not_bypass_the_limit() {
        for trusted_proxies in [0, 1] {
            let (limiter, _) = limiter(1, 1, trusted_proxies);
            let app = app(&limiter);
            let first = [("x-forwarded-for", "1.1.1.1, 203.0.113.7")];
            let second = [("x-forwarded-for", "2.2.2.2, 203.0.113.7")];
            let res = send(&app, "/jobs/1", "10.0.0.1", &first).await;
            assert_eq!(res.status(), StatusCode::OK);
            let res = send(&app, "/jobs/1", "10.0.0.1", &second).await;
            assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        }
    }

    #[test]
    fn forwarded_ip_counts_trusted_hops_from_the_right() {
        let mut headers = HeaderMap::new();
        headers.append("x-forwarded-for", "9.9.9.9, 1.2.3.4".parse().unwrap());
        headers.append("x-forwarded-for", "10.0.0.5:443".parse().unwrap());
        assert_eq!(forwarded_ip(&headers, 0), None);
        assert_eq!(forwarded_ip(&headers, 1), Some(ip("10.0.0.5")));
        assert_eq!(forwarded_ip(&headers, 2), Some(ip("1.2.3.4")));
        assert_eq!(forwarded_ip(&headers, 4), None);
    }

    #[test]
    fn ipv6_is_grouped_by_64_and_mapped_ipv4_is_unwrapped() {
        assert_eq!(normalize_ip(ip("2001:db8:1:2:3::4")), ip("2001:db8:1:2::"));
        assert_eq!(normalize_ip(ip("::ffff:1.2.3.4")), ip("1.2.3.4"));
    }
}
