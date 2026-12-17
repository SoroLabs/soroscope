# API Usage Examples

This guide provides runnable examples for the most common API calls: **simulate**, **fees**, and **registry**. Every example targets the local server at `http://localhost:8080` and is kept in sync with the OpenAPI schema defined in `core/src/openapi.rs`.

## Quickstart

1. **Start the local server** (from the repository root):

   ```bash
   cargo run --bin server
   ```

   The server listens on `http://localhost:8080` by default.

2. **Verify it is up** with a health check:

   ```bash
   curl -s http://localhost:8080/health
   ```

   Expected response:

   ```json
   { "status": "ok" }
   ```

3. **Make your first call** — simulate a transaction:

   ```bash
   curl -s -X POST http://localhost:8080/simulate \
     -H "Content-Type: application/json" \
     -d '{
       "source": "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7",
       "destination": "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
       "amount": "1000000",
       "asset": "native"
     }'
   ```

4. **Explore the full schema** at `http://localhost:8080/openapi.json` (or the Swagger UI, if enabled).

---

## Conventions

- All request and response bodies are JSON (`Content-Type: application/json`).
- Amounts are integer strings in the smallest unit (stroops for `native`).
- Error responses use the standard error envelope:

  ```json
  {
    "error": {
      "code": "invalid_request",
      "message": "Human-readable description"
    }
  }
  ```

- HTTP status codes follow the OpenAPI spec: `200` on success, `400` for validation errors, `404` for unknown resources, `500` for internal errors.

---

## Simulate

Simulates a transaction against current ledger state without submitting it.

### Endpoint

```
POST /simulate
```

### Request body

| Field         | Type   | Required | Description                                   |
|---------------|--------|----------|-----------------------------------------------|
| `source`      | string | yes      | Source account public key (G...)             |
| `destination` | string | yes      | Destination account public key (G...)        |
| `amount`      | string | yes      | Amount in smallest unit, as an integer string |
| `asset`       | string | yes      | `"native"` or `"CODE:ISSUER"`                 |

### curl

```bash
curl -s -X POST http://localhost:8080/simulate \
  -H "Content-Type: application/json" \
  -d '{
    "source": "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7",
    "destination": "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
    "amount": "1000000",
    "asset": "native"
  }'
```

### Response (`200 OK`)

```json
{
  "success": true,
  "fee": "100",
  "result": {
    "source": "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7",
    "destination": "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
    "amount": "1000000",
    "asset": "native"
  }
}
```

### TypeScript

```ts
const BASE_URL = "http://localhost:8080";

interface SimulateRequest {
  source: string;
  destination: string;
  amount: string;
  asset: string;
}

interface SimulateResponse {
  success: boolean;
  fee: string;
  result: {
    source: string;
    destination: string;
    amount: string;
    asset: string;
  };
}

async function simulate(req: SimulateRequest): Promise<SimulateResponse> {
  const res = await fetch(`${BASE_URL}/simulate`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(req),
  });

  if (!res.ok) {
    const err = await res.json();
    throw new Error(`simulate failed (${res.status}): ${err.error?.message ?? res.statusText}`);
  }

  return (await res.json()) as SimulateResponse;
}

const result = await simulate({
  source: "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7",
  destination: "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
  amount: "1000000",
  asset: "native",
});

console.log(result.fee);
```

### JavaScript (Node 18+)

```js
const res = await fetch("http://localhost:8080/simulate", {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify({
    source: "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7",
    destination: "GBRPYHIL2CI3FNQ4BXLFMNDLFJUNPU2HY3ZMFSHONUCEOASW7QC7OX2H",
    amount: "1000000",
    asset: "native",
  }),
});

const data = await res.json();
console.log(data.success, data.fee);
```

---

## Fees

Returns the current fee schedule and estimated fee for a given operation.

### Endpoint

```
GET /fees
```

### Query parameters

| Parameter | Type   | Required | Description                          |
|-----------|--------|----------|--------------------------------------|
| `asset`   | string | no       | Asset to quote fees in (default `native`) |

### curl

```bash
curl -s "http://localhost:8080/fees?asset=native"
```

### Response (`200 OK`)

```json
{
  "base_fee": "100",
  "asset": "native",
  "min_fee": "100",
  "max_fee": "10000"
}
```

### TypeScript

```ts
interface FeesResponse {
  base_fee: string;
  asset: string;
  min_fee: string;
  max_fee: string;
}

async function getFees(asset = "native"): Promise<FeesResponse> {
  const res = await fetch(`${BASE_URL}/fees?asset=${encodeURIComponent(asset)}`);
  if (!res.ok) {
    const err = await res.json();
    throw new Error(`fees failed (${res.status}): ${err.error?.message ?? res.statusText}`);
  }
  return (await res.json()) as FeesResponse;
}

const fees = await getFees();
console.log(`base fee: ${fees.base_fee}`);
```

### JavaScript

```js
const res = await fetch("http://localhost:8080/fees?asset=native");
const fees = await res.json();
console.log(fees.base_fee, fees.min_fee, fees.max_fee);
```

---

## Registry

Looks up an asset or account in the registry.

### Endpoint

```
GET /registry/{id}
```

### Path parameters

| Parameter | Type   | Required | Description                          |
|-----------|--------|----------|--------------------------------------|
| `id`      | string | yes      | Registry identifier (asset code or account key) |

### curl

```bash
curl -s http://localhost:8080/registry/native
```

### Response (`200 OK`)

```json
{
  "id": "native",
  "asset": "native",
  "issuer": null,
  "status": "active"
}
```

### TypeScript

```ts
interface RegistryEntry {
  id: string;
  asset: string;
  issuer: string | null;
  status: "active" | "inactive";
}

async function getRegistryEntry(id: string): Promise<RegistryEntry> {
  const res = await fetch(`${BASE_URL}/registry/${encodeURIComponent(id)}`);
  if (!res.ok) {
    const err = await res.json();
    throw new Error(`registry failed (${res.status}): ${err.error?.message ?? res.statusText}`);
  }
  return (await res.json()) as RegistryEntry;
}

const entry = await getRegistryEntry("native");
console.log(entry.status);
```

### JavaScript

```js
const res = await fetch("http://localhost:8080/registry/native");
const entry = await res.json();
console.log(entry.id, entry.status);
```

---

## Comparison response

Some endpoints (e.g. `POST /compare`) return a comparison result whose `status` is either `"ok"` or `"incomparable"`. When the status is `"incomparable"`, a `reason` field explains why.

### Response (`200 OK` — comparable)

```json
{
  "status": "ok",
  "differences": []
}
```

### Response (`200 OK` — incomparable)

```json
{
  "status": "incomparable",
  "reason": "ledger state differs between sources"
}
```

### TypeScript

```ts
type ComparisonStatus = "ok" | "incomparable";

interface ComparisonResponse {
  status: ComparisonStatus;
  differences?: unknown[];
  reason?: string;
}

async function compare(payload: unknown): Promise<ComparisonResponse> {
  const res = await fetch(`${BASE_URL}/compare`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  if (!res.ok) {
    const err = await res.json();
    throw new Error(`compare failed (${res.status}): ${err.error?.message ?? res.statusText}`);
  }
  return (await res.json()) as ComparisonResponse;
}

const cmp = await compare({ /* ... */ });
if (cmp.status === "incomparable") {
  console.warn(`incomparable: ${cmp.reason}`);
} else {
  console.log("ok", cmp.differences);
}
```

---

## Error handling

### Validation error (`400 Bad Request`)

Triggered when a required field is missing or malformed.

```bash
curl -s -X POST http://localhost:8080/simulate \
  -H "Content-Type: application/json" \
  -d '{ "source": "not-a-key" }'
```

Response:

```json
{
  "error": {
    "code": "invalid_request",
    "message": "missing required field: destination"
  }
}
```

### Not found (`404 Not Found`)

```bash
curl -s http://localhost:8080/registry/does-not-exist
```

Response:

```json
{
  "error": {
    "code": "not_found",
    "message": "registry entry not found: does-not-exist"
  }
}
```

### TypeScript error handling

```ts
interface ApiError {
  error: {
    code: string;
    message: string;
  };
}

async function apiFetch<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, {
    ...init,
    headers: { "Content-Type": "application/json", ...(init?.headers ?? {}) },
  });

  if (!res.ok) {
    let body: ApiError | undefined;
    try {
      body = (await res.json()) as ApiError;
    } catch {
      // non-JSON error body
    }
    const code = body?.error?.code ?? "unknown";
    const message = body?.error?.message ?? res.statusText;
    throw new Error(`[${res.status}] ${code}: ${message}`);
  }

  return (await res.json()) as T;
}

try {
  await apiFetch("/registry/does-not-exist");
} catch (e) {
  console.error((e as Error).message);
}
```

### JavaScript error handling

```js
async function apiFetch(path, init = {}) {
  const res = await fetch(`http://localhost:8080${path}`, {
    ...init,
    headers: { "Content-Type": "application/json", ...(init.headers ?? {}) },
  });
  if (!res.ok) {
    const body = await res.json().catch(() => undefined);
    const code = body?.error?.code ?? "unknown";
    const message = body?.error?.message ?? res.statusText;
    throw new Error(`[${res.status}] ${code}: ${message}`);
  }
  return res.json();
}

try {
  await apiFetch("/registry/does-not-exist");
} catch (err) {
  console.error(err.message);
}
```

---

## Keeping examples in sync

The request/response shapes above mirror the schemas in `core/src/openapi.rs`. When you change a schema there, update the corresponding examples in this document. In particular:

- `SimulateResponse` fields (`success`, `fee`, `result`) must match the OpenAPI schema.
- `FeesResponse` fields (`base_fee`, `asset`, `min_fee`, `max_fee`) must match.
- `RegistryEntry` fields (`id`, `asset`, `issuer`, `status`) must match.
- Comparison responses must use `status: "ok" | "incomparable"` and include `reason` when `status` is `"incomparable"`.
- Error responses must use the `{ "error": { "code", "message" } }` envelope.