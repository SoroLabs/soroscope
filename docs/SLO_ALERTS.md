# SLOs, Dashboards, and Alerting

Metrics are exposed on /metrics in Prometheus format.

## Service Level Objectives (SLOs)
- **Availability**: 99.9% of non-4xx HTTP requests succeed over a rolling 30-day window.
- **Latency**: p95 request duration < 500ms for /analyze/* and < 100ms for /health.
- **Error budget**: 0.1% monthly error budget for 5xx responses.

## Prometheus Queries & Alert Examples
- **5xx Error Rate**: sum(rate(http_requests_total{status=~"5.."}[5m])) / sum(rate(http_requests_total[5m])) > 0.01
- **p95 Latency**: histogram_quantile(0.95, sum(rate(http_request_duration_seconds_bucket[5m])) by (le)) > 0.5

## Runbooks
1. Check /health and /metrics for upstream Soroban RPC or Redis degradation.
2. Inspect structured logs (RUST_LOG=info) for failing endpoints or panic traces.