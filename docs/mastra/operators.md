# Run commands and tool assignments

Authenticate with the existing host identity at POST `/v1/operator`.
Send JSON with integer version 1, a run ID and command, for example
`{"version":1,"run":"example","command":{"kind":"observe","after":null}}`.
Commands are inspect, observe and cancel. Observe returns a committed page
or history_gap as described in [execution](execution.md). Cancel requires
a unique key (up to 128 bytes). Repeating the same key returns the saved
acknowledgement. Changing the run returns conflict. An interrupted mutation
stays unavailable pending operator inspection. Check current state with inspect.
Permissions are checked again on retry.

The Rust operator_client accepts loopback HTTP or HTTPS. Studio's
operator.server.ts accepts a trusted authenticated sender. Neither retries
automatically. Typed errors are denied, version, conflict, invalid and
unavailable. Existing discovery and server-side Studio calls remain supported.

From the GTM CLI use `start-cli agents list --json`, `start-cli runs inspect ID
--json` or `start-cli runs cancel ID --json`. Success exits 0 with JSON.
An unavailable or unauthorized run exits 1 with `{"error":"denied"}`. Invalid
syntax retains the existing usage help. Use operator::present for text or
interactive notices. The server keeps the action, checks the exact audience
and expiry and calls the normal authorization and decision path.

In Studio open Agents, select an agent, then choose Tools. Review a change
and explicitly publish it. Eligibility comes from registered agent-tool pairs.
Scoped operators need the agent, tool and assignment grants. The application
can impose stricter runtime policies. A stale draft conflicts and the
current generation remains authoritative. Refresh and review again. New runs
use the published configuration. Pending work retains its pinned generation.
