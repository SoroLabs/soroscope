# Production Readiness Checklist & Runbook

This document is the go-to checklist for shipping this project to production and operating it safely. It covers configuration, secrets, monitoring, backups, SLOs, on-call basics, and step-by-step deploy and rollback procedures.

> Keep this document aligned with the actual code and CI workflows. If you change build commands, environment variables, or workflows (e.g. `.github/workflows/ci.yml`), update this file in the same PR.

---

## 1. Pre-Deploy Readiness Checklist

Use this checklist before the first production deploy and before any significant release.

### Build & CI
- [ ] CI is green on the target commit (`.github/workflows/ci.yml`): build, lint, and tests pass for both the core (Rust) and web (Node) components.
- [ ] Core builds cleanly: `cargo build --release`
- [ ] Core tests pass: `cargo test`
- [ ] Web dependencies install and build cleanly: `npm ci && npm run build`
- [ ] Web tests pass (if configured): `npm test`
- [ ] Release artifact/version is tagged and traceable to a commit SHA.

### Configuration
- [ ] All required environment variables are documented and set for the target environment (see §2).
- [ ] No secrets are committed to the repo or baked into build artifacts.
- [ ] Environment-specific config (URLs, ports, feature flags) is verified for the target environment.
- [ ] Default/example config values are not accidentally used in production.

### Secrets
- [ ] Secrets are stored in the platform's secret manager / CI secret store, not in `.env` files committed to git.
- [ ] Secret access is scoped to the minimum required principals.
- [ ] Rotation procedure and owner are known (see §3).

### Monitoring & Alerting
- [ ] Health/readiness endpoint is reachable and monitored.
- [ ] Key metrics are being collected (see §4).
- [ ] Alerts are configured and routed to the on-call channel.
- [ ] Dashboards exist and are linked in the runbook.

### Backups
- [ ] Backup job is scheduled and has run successfully at least once.
- [ ] Restore procedure has been tested (see §5).

### Rollback
- [ ] Previous known-good version/artifact is identified and available.
- [ ] Rollback steps have been reviewed (see §7).

### Ownership
- [ ] A release owner and an on-call responder are assigned for the deploy window.
- [ ] Stakeholders are notified of the deploy window.

---

## 2. Configuration

Document every environment variable the app reads. Keep this table in sync with the code.

| Variable | Component | Required | Description | Example |
|----------|-----------|----------|-------------|---------|
| `RUST_LOG` | core | no | Log verbosity for the Rust core | `info` |
| `PORT` | core / web | yes | Port the service listens on | `8080` |
| `DATABASE_URL` | core | yes | Connection string for persistent storage | `postgres://...` |
| `NODE_ENV` | web | yes | Node environment | `production` |
| `API_BASE_URL` | web | yes | Base URL the web app calls for the core API | `https://api.example.com` |

Guidelines:
- Provide a `.env.example` with placeholder values (never real secrets).
- Fail fast on missing required config at startup.
- Validate config types/ranges at boot rather than at first use.

---

## 3. Secrets Management

- **Storage:** Use the platform secret manager or CI/CD secret store. Never commit secrets to git.
- **Injection:** Inject secrets as environment variables at runtime, not at build time.
- **Least privilege:** Grant each service/principal only the secrets it needs.
- **Rotation:** Rotate credentials on a defined schedule and immediately on suspected compromise. Record the rotation owner.
- **Audit:** Enable access logging on the secret store where available.
- **Leak response:** If a secret is exposed, rotate it first, then investigate and remove it from history.

---

## 4. Monitoring & Alerting

### Health checks
- Expose a liveness/readiness endpoint and wire it to the platform health check.
- Alert if the service is unhealthy for more than a short threshold (e.g. 2 minutes).

### Key metrics to collect
- Request rate, error rate (4xx/5xx), and latency (p50/p95/p99).
- Process/resource usage (CPU, memory).
- Dependency health (database, external APIs).
- Build/deploy events (version deployed, timestamp).

### Alerts to configure
- Service down / health check failing.
- Elevated error rate above threshold.
- Latency p95 above SLO target.
- Disk/memory nearing capacity.
- Backup job failed or missed.

Route alerts to the on-call channel and ensure they include a link to this runbook.

---

## 5. Backups

- **What:** Persistent data stores and any stateful configuration.
- **Frequency:** Define an RPO (e.g. daily full + frequent incremental) and schedule accordingly.
- **Retention:** Define retention per policy (e.g. 7 daily, 4 weekly, 12 monthly).
- **Verification:** Periodically test a restore into a non-production environment.
- **Monitoring:** Alert on backup job failure or missed schedule.

### Restore procedure (outline)
1. Identify the target backup and timestamp.
2. Provision/point to a restore target (never overwrite production without approval).
3. Restore the backup using the platform's restore tooling.
4. Validate data integrity and application health against the restored data.
5. Record the restore in the incident/change log.

---

## 6. SLOs

Define Service Level Objectives and track them against the metrics in §4.

| SLI | SLO target | Measurement |
|-----|-----------|-------------|
| Availability | 99.9% monthly | Successful health checks / total checks |
| Request success rate | 99.5% | Non-5xx responses / total responses |
| Latency (p95) | < 500 ms | p95 request latency |
| Backup success | 100% of scheduled runs | Backup job success rate |

- Review SLOs monthly and after incidents.
- Define an error budget policy: when the budget is exhausted, prioritize reliability work over new features.

---

## 7. Deploy & Rollback Runbook

### Deploy procedure
1. **Confirm readiness:** Complete the §1 checklist for the target commit.
2. **Build artifacts:**
   - Core: `cargo build --release`
   - Web: `npm ci && npm run build`
3. **Verify CI:** Ensure `.github/workflows/ci.yml` passed on the release commit/tag.
4. **Announce deploy:** Notify stakeholders and the on-call channel.
5. **Deploy:** Roll out the new artifacts using the platform's deploy mechanism (or the release workflow). Prefer a staged/canary rollout where supported.
6. **Smoke test:** Hit the health endpoint and exercise a critical path.
7. **Watch metrics:** Monitor error rate, latency, and logs for a defined soak period (e.g. 15–30 minutes).
8. **Confirm success:** If metrics are healthy, mark the deploy complete and update the change log.

### Rollback procedure
Trigger a rollback if error rate, latency, or health checks breach thresholds after deploy.

1. **Decide:** Release owner or on-call confirms rollback is warranted.
2. **Redeploy previous version:** Deploy the last known-good artifact/tag identified in §1.
3. **Verify:** Confirm health endpoint is green and metrics return to baseline.
4. **Communicate:** Notify stakeholders and the on-call channel of the rollback and current status.
5. **Preserve evidence:** Capture logs/metrics from the failed deploy for post-incident review.
6. **Follow up:** Open an incident/post-mortem and file a fix before re-attempting the deploy.

---

## 8. On-Call Basics

- **Rotation:** Maintain an on-call schedule with a primary and secondary responder.
- **Escalation:** Define escalation paths and response-time expectations.
- **Access:** On-call responders have access to dashboards, logs, deploy tooling, and the secret manager (with audit logging).
- **Runbook location:** This document is the entry point; link to component-specific runbooks as they are added.
- **Incident response:**
  1. Acknowledge the alert.
  2. Assess impact and severity.
  3. Mitigate first (rollback, failover, feature flag off) — investigate after.
  4. Communicate status to stakeholders.
  5. Write a post-mortem with action items for significant incidents.
- **Handoff:** At shift change, summarize open incidents, recent deploys, and any degraded systems.

---

## 9. Post-Deploy Verification

- [ ] Health/readiness endpoint returns healthy.
- [ ] Error rate and latency within SLO targets.
- [ ] Logs show no unexpected errors.
- [ ] Critical user paths verified.
- [ ] Deploy recorded in the change log with version and timestamp.
- [ ] On-call notified of the completed deploy.