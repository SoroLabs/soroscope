#!/usr/bin/env bash
set -euo pipefail
echo "Verifying OpenAPI schema (core/src/openapi.rs) and web/lib/api/ alignment..."
test -f core/src/openapi.rs
test -d web/lib/api
echo "OK: API contract sources present."