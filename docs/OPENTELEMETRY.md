# OpenTelemetry Tracing Export

SoroScope Core supports exporting distributed traces to an OTLP collector when OTEL_EXPORTER_OTLP_ENDPOINT is configured.

- **Disabled by default**: When OTEL_EXPORTER_OTLP_ENDPOINT is unset or empty, no OTLP exporter is initialized and there is zero runtime overhead.
- **Resource attributes**: service.name=soroscope-core, service.version, and deployment environment are attached to exported spans.
- **Smoke test**: Start an OTLP collector on http://127.0.0.1:4317, set OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4317, and send a request to /health to verify span export.