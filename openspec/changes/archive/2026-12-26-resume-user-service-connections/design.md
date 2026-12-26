# Design

## Context

`packages/adapters/src/connections.rs` exposes revocable leases. `packages/application/src/identity.rs` maps verified surface identities. Existing approvals and resumable operations provide checkpoints. This change connects missing user grants to those checkpoints under change 5's immutable subject and per-path pins.

## Goals / Non-Goals

**Goals** — Complete an original verified request with minimum additional authorization, private feedback and one resumable continuation.

**Non-goals** — No per-node user account selection, live integration rollout, implicit identity linking or automatic retry of uncertain delivery.

## Decisions

### Resolve before every protected operation

Preflight unconditional dependencies and defer optional prompts until a path is reached. Read the pinned credential source for each operation, server and downstream app independently. For personal access use the user's scoped user_connection_configs and user_connections mapping, request only missing scopes and handle ambiguity in verified root account setup. Reauthorization must prove the same established account. Never present a personal account selector to a child.

For an approved shared operation, recheck the exact system connection, reviewed designation and initiating user's current resource permissions. Do not offer personal Connect for a broken shared setup. Return an authorized operator repair reason instead. A missing personal grant may prompt Connect only if policy permits it. A policy denial remains denied. No failure changes the pinned source.

### Return privately to the origin

Persist a connection wait with application, project, tenant, environment, initiating principal, origin and thread, root run and checkpoint, binding path, manifest, resource, scopes, expiry and nonce digest. Deliver a short-lived opaque action through a deduplicated private Slack interactive response or authenticated web session. Verify [Slack request signatures](https://docs.slack.dev/authentication/verifying-requests-from-slack/) and principal binding at redemption. A bearer link alone cannot authorize. If private delivery fails, retain a scoped retry or cancellation path.

### Authorize through trusted adapters

Use the configured trusted adapter's verified authorization and callback mechanism. Bind the pending action to the user config revision, account if already known, minimum scopes, audience and original checkpoint. A supported OAuth authorization-code adapter should use PKCE S256, server-bound state, a fixed redirect and issuer validation under [OAuth security guidance](https://www.rfc-editor.org/rfc/rfc9700.html). Other methods require equivalent integrity guarantees. This plan does not require adding a new protocol. Keep secrets in protected storage, persist only scoped references and redact callbacks including URLs. Reject replay and rotate expired challenges only for a verified pending request.

### Commit one continuation

Atomically claim a callback, verify the grant, recheck cancellation and policy, and mark the matching wait satisfied. Use a unique durable resume event per checkpoint generation when all dependencies are ready. Deduplicate at worker claim and consult prior receipts before effects. Recover abandoned claims without replaying an exchanged code. Reauthorize on ambiguous exchange and reconcile uncertain external effects instead of resending. Update only the matching user connection and recheck all pending personal and shared dependencies against the pinned policy and current config validity before releasing work.

## Risks / Trade-offs

- A shared channel may reveal a private request → private delivery only with no credentials in action data.
- Cancellation can race callbacks → conditional transitions and root status checks before enqueue and execution.

## Migration Plan

Add wait, challenge and continuation records with expiry and cleanup. Enable only for validated user routes. On rollback disable new challenges, terminate or drain existing waits safely, revoke orphaned handles and preserve audit outcomes.
