## Context
Existing operation signals bridge structured tracing, Prometheus and optional OTLP. Live Compose has no local retention. An enqueue is currently counted as a failure.
## Goals / Non-Goals
Make partial successes and genuine failures visible while preserving payload privacy, authorization, transport behavior and independent dispatch roots. Do not replay messages.
## Decisions
Use closed reason codes and bounded dimensions. Restore trace context across async and queue boundaries. Enrich authorized run metadata from checkpoint timing and safe codes, plus bounded recent signals. Show partial data explicitly in Studio. Keep the private gateway distinct from public ingress.
## Risks / Trade-offs
GTM uses private VictoriaLogs, VictoriaTraces and VictoriaMetrics with direct asynchronous OTLP/HTTP, separate persistent volumes and configured retention. Query only after server-side run authorization. Bound parallel queries, response sizes and timeouts. PostgreSQL remains authoritative. Other hosts retain in memory unless configured. Historical attempts remain distinct from spans. Remove the playground panel from run triage. Historical errors permit only conservative classification. Avoid recording arbitrary error strings, identifiers as labels or message content. Exercise failures offline and verify local services with read-only requests.
