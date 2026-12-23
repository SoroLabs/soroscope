# Analysis report export schema

The web dashboard exports the current analysis in three machine-readable formats, for CI pipelines and documentation. All three are generated from one normalized report object, so they always agree.

| Format | Extension | MIME type | Use |
| --- | --- | --- | --- |
| JSON | `.json` | `application/json` | The report object itself; the stable format for tooling |
| Markdown | `.md` | `text/markdown` | Human-readable summary for docs, PR comments and issues |
| SARIF 2.1.0 | `.sarif` | `application/sarif+json` | Gas findings for code-scanning tools (GitHub code scanning and others) |

Export from the explorer: run a simulation or upload a WASM, pick a format next to **Export Report**, and click it. In code, call `exportAnalysisReport(result, format, metadata, findings)` from `web/lib/exportReport`, or use `buildAnalysisReport` and `renderReport` from `web/lib/reportFormats` to get the content without downloading.

## File names

```
soroscope-report-<contract>-<function>-<YYYYMMDD-HHMMSS>.<ext>
```

- `<contract>`: the first 8 characters of the contract ID, lower-cased, or `wasm` for an uploaded WASM file.
- `<function>`: the simulated function name, lower-cased, non-alphanumerics replaced with `-`.
- The timestamp is the report's `generatedAt`, in UTC.

Example: `soroscope-report-caezjvj4-transfer-20260101-120000.sarif`

## Report object (schema version 1.0.0)

Every key is always present, in this order. Values that are not known are `null`; they are never omitted.

```jsonc
{
  "schema": "soroscope.analysis-report",   // constant
  "schemaVersion": "1.0.0",                // semver, see "Versioning"
  "generatedAt": "2026-01-01T12:00:00.000Z",
  "tool": { "name": "SoroScope", "version": "1.4.0" },
  "contract": {
    "id": "CAEZ…" | null,                  // null for an uploaded WASM
    "network": "testnet" | null,
    "wasmHash": "…" | null,
    "protocolVersion": 22 | null
  },
  "simulation": {
    "functionName": "transfer" | null,
    "inputs": { "amount": "5000000" },     // as submitted; bigints become strings
    "success": true,
    "timestamp": "2026-01-01T11:59:58.000Z" | null,
    "simulationId": "…" | null,            // set when the backend persisted the run
    "error": "…" | null,
    "errorType": "BAD_REQUEST" | null,
    "signature": "…" | null
  },
  "costs": {                               // numbers or null
    "cpuInstructions": 14500000,
    "ramBytes": 2097152,
    "ledgerReadBytes": 4096,
    "ledgerWriteBytes": 1024,
    "transactionSizeBytes": 640,
    "costStroops": 50000
  },
  "findings": [
    {
      "id": "storage-1",
      "ruleId": "redundant-storage-read",  // pattern type, or a slug of the title
      "category": "gas",
      "severity": "high" | "medium" | "low" | "info",
      "title": "Redundant storage read",
      "description": "…" | null,
      "recommendation": "…" | null,
      "location": "transfer" | null,
      "gasSavedEstimate": 1200 | null
    }
  ]
}
```

Findings come from the gas golfing analysis. Severities other than the four above are normalized: `critical` and `error` become `high`, `warning` and `moderate` become `medium`, anything else becomes `info`.

## Markdown

Sections, in order: header (schema, generation time, tool), Contract, Simulation (with the inputs as a JSON block), Resource costs, and Findings (a table, then one subsection per finding that has a description or recommendation). Missing values are shown as `—`.

## SARIF mapping

The SARIF log follows the [SARIF 2.1.0 schema](https://json.schemastore.org/sarif-2.1.0.json) and has exactly one run:

| SARIF | From |
| --- | --- |
| `runs[0].tool.driver.name` / `version` | `tool.name` / `tool.version` |
| `runs[0].tool.driver.rules[]` | one rule per distinct `ruleId`: `id`, `name` and `shortDescription` from the title, `fullDescription` from the description, `help` from the recommendation |
| `results[].ruleId` / `ruleIndex` | the finding's rule |
| `results[].level` | `high` → `error`, `medium` → `warning`, `low` and `info` → `note` |
| `results[].message.text` | `title: description` |
| `results[].locations[0]` | `physicalLocation.artifactLocation.uri` is `contract/<id>` (or `contract.wasm`); `logicalLocations[0].fullyQualifiedName` is the finding's location when known |
| `results[].properties` | `severity`, `gasSavedEstimate` |
| `runs[0].properties` | report schema id and version, contract, network, function and the `costs` object |

A report without findings produces a valid log with an empty `results` array.

## Versioning

`schemaVersion` follows semver:

- **Patch**: documentation or generator fixes that do not change the output shape.
- **Minor**: new keys added. Existing keys keep their meaning, so consumers that ignore unknown keys keep working.
- **Major**: a key is removed, renamed or changes meaning.

Consumers should check `schema` and the major part of `schemaVersion` before reading a report.
