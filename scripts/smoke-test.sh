#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${SOROSCOPE_BASE_URL:-http://localhost:8080}"
TIMEOUT_SECS="${SOROSCOPE_SMOKE_TIMEOUT:-10}"

check_endpoint() {
  local path="$1"
  local expected_status="$2"
  local url="${BASE_URL%/}${path}"

  local status
  status=$(curl -sS -o /dev/null -w "%{http_code}" --max-time "$TIMEOUT_SECS" "$url" || true)

  if [ "$status" != "$expected_status" ]; then
    echo "FAIL: ${url} returned HTTP ${status} (expected ${expected_status})" >&2
    return 1
  fi

  echo "PASS: ${url} -> HTTP ${status}"
}

check_endpoint "/healthz" "200"
check_endpoint "/readyz" "200"
check_endpoint "/api/v1/fees/quote" "200"

echo "All staging smoke checks passed."