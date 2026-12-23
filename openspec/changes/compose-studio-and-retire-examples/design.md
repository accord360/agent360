## Context
The Studio gateway restricts HTTP to loopback. The API shares an edge network with the tunnel.
## Goals / Non-Goals
Serve Studio locally without changing the API, tunnel or database.
## Decisions
Use a fixed loopback TCP forwarder inside Studio to preserve gateway URL validation. Package Nitro output only and exclude credentials. Remove retired crates and update smoke checks.
## Risks / Trade-offs
Private UI dependencies require local build access. Keep tokens outside image layers.

## Developer authentication
Use a dedicated Unix listener for the admin router with separate identity state. The public TCP router never receives Studio credentials. Share only the socket volume read-only with the web gateway. Keep generated credentials in a separate private persistent volume per project. Compose resolves exported overrides before .env. Do not change direct listener policy.
