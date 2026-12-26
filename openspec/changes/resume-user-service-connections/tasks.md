# Tasks

## 1. Resolution and waiting

- [ ] 1.1 Resolve scoped personal and explicitly shared dependencies independently from change 5. Test nested account injection, ambiguity, config drift, expiry, missing personal grants and exclusion of System runs.
- [ ] 1.2 Persist connection waits, expiry, cancellation and recovery. Test multiple services and worker restart in both supported durable stores.

## 2. Private authorization

- [ ] 2.1 Implement authenticated web and signed private Slack Connect actions and safe delivery failure. Test forwarded links, stale signatures, foreign origins and blocked private delivery.
- [ ] 2.2 Integrate the trusted adapter and scoped credential references with offline fixtures. Verify authorization binding, account, audience, scope, stale config and replay defenses, including state and PKCE where supported. Check redaction.

## 3. Continuation proof

- [ ] 3.1 Integrate conditional callback completion and deduplicated resume. Race duplicate callbacks, cancellation, revocation, crash recovery and prior effects.
- [ ] 3.2 Demonstrate Slack and web Calendar requests with a separately authenticated MCP server and two downstream apps. Verify original run, one protected call, one reply and zero live sends. Document reconnect and recovery.
- [ ] 3.3 Race a personal Calendar callback against shared lookup revocation and user permission changes. Verify only the intended user row is updated, one continuation at most, no shared repair prompt and no fallback.
