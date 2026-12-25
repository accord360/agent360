# Tasks

## 1. Pin the execution tree

- [ ] 1.1 Record local build evidence and effective configuration. Verify clean, staged, unstaged, untracked, missing Git and moved-checkout cases and block dirty or unknown promotion.
- [ ] 1.2 Pin release identity at root admission for API, CLI, chat, webhook, schedule and queued work. Assert each record matches the serving artifact and configuration.
- [ ] 1.3 Propagate identity through nested calls, fan-out, retries, approval and recovery. Restart under a newer release and test retained-worker routing, missing versions and revoked access.

## 2. Inspect and reactivate releases

- [ ] 2.1 Expose scoped release details in CLI, API, Studio and trace inspection. Test legacy unknowns, cross-tenant denial and redaction. Document how to find a run's source and distinguish pending changes from runtime drift.
- [ ] 2.2 Integrate the existing release routing and run pins with verified catalog membership. Atomically select a complete snapshot, artifact and audit event. Test concurrent promotion across environments, different secret bindings and failure before activation. Use verified release fixtures and test a mismatched worker without requiring live Git.
- [ ] 2.3 Add audited reactivation and retention safeguards. Test rollback with pending executions and unavailable, incompatible, revoked or foreign artifacts. Exercise the documented rollback procedure without changing Git refs.
- [ ] 2.4 Using fixture releases, resume an earlier approval, roll back and run again. Compare recorded release tuples and fixture outputs before, during and after rollout. Verify no external delivery, sensitive values or cross-tenant data appear in the evidence.

## 3. Inspect the original project graph

- [ ] 3.1 Pin the manifest digest, component revision and placement identity. Verify CLI, API and Studio trace inspection before and after a move, retirement, access revocation, approval resume and rollback using the shared GTM and HR step.
- [ ] 3.2 Resume a GTM report across schema and policy changes. Verify pinned versions, live revocation, expired workspaces, receipt reuse and no duplicate rows or report delivery.
