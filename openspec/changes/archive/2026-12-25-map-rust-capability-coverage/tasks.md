## 1. Adapter conformance

- [x] 1.1 Define operation descriptors and versioned evidence records. Test that a chat-only adapter declines unsupported operations before execution.
- [x] 1.2 Add role-specific fixtures for storage and retrieval. Verify that passing one suite confers no other role and a version change invalidates prior evidence.
- [x] 1.3 Document discovery through the SDK and test the example against a restricted principal.

## 2. Execution event cursors

- [x] 2.1 Define scoped cursors and retention gaps. Test ordered reconnect, expiry and access revocation.
- [x] 2.2 Expose observation through SDK and HTTP. Disconnect during generation and verify zero additional model or tool calls, no cancellation and correct event kinds.
- [x] 2.3 Document replay limits and verify a client can refresh from an authorized snapshot after a gap.

## 3. Durable agent turns

- [x] 3.1 Implement explicit admission and versioned checkpoint storage. Reject volatile backends and verify existing graph-only records remain readable.
- [x] 3.2 Pin execution state and fence worker commits. Kill workers at transition boundaries and race two owners against the same persisted turn.
- [x] 3.3 Persist receipts and delivery intents. Verify committed calls survive recovery and ambiguous external writes wait for reconciliation.
- [x] 3.4 Separate resume, recover and fork. Test late approvals after cancellation, scope changes and independent lineage.
- [x] 3.5 Document opt-in migration, drain and rollback. Rehearse restart and restore with synthetic fixtures and check that diagnostics omit sensitive state.
