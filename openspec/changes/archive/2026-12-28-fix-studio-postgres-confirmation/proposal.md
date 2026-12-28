## Why
A live Studio confirmation reads the catalog on a Tokio worker. The synchronous PostgreSQL client can panic there and poison the lock needed by background readers.

## What Changes
Offload snapshot reads for both proof issuance and verification while retaining one-use checks.

## Capabilities
### Modified Capabilities
- `studio-agent-playground` keeps the harness available during live confirmation.

## Impact
Studio HTTP handlers and regression tests. No storage migration or API changes.
