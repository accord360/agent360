# Offline evaluations and usage

Construct `agent360_sdk::evaluation::Experiments` with a verified tenant,
application and live run permission check. Access to dataset publishing
and accounting is an operator capability. Store opaque fixture IDs, numeric
receipt counts and expected statuses. Keep raw prompts, responses,
provider errors and secrets out of IDs. Use a persistent StateStore for
multi-process runs. Up to 1024 cases belong to one immutable dataset.

Publish a dataset revision and start an experiment with a release ID.
Each experiment pins the cases and scorer revision. Compare only identical
dataset and scorer snapshots. Record authorized facts with stage, elapsed
milliseconds, reviewed reason code, fallback and trace availability.
A successful fallback with no exporter is still a fallback. Missing evidence
has its own count. The host supplies these facts independently of OTLP.

Exact compares receipt count and status. A host can install a model judge
using Scorer with a dedicated revision and timeout policy. Return skipped,
unscorable, timeout or error explicitly. Only numeric scores contribute
to totals. Results use one immutable key per experiment, case and scorer.
Serialize paid judge requests at the worker boundary. Concurrent score
requests deduplicate committed results but may both invoke a scorer.

Record usage with stable operation IDs and integer micro-units. Prices
are immutable per model and version. Unpriced operations add to unknown,
and known amounts stay grouped by currency. No vendor price defaults apply.

Run `cargo test --locked -p agent360-sdk --test evaluation` for the synthetic
GTM qualification, follow-up, malformed response, scorer and price fixtures.
