# Tasks

## 1. Verify the integrated tree

- [ ] 1.1 Verify independent review and checks against integrated commits. Test squash, merge, rebase, withdrawn approval and unreviewed additions.
- [ ] 1.2 Build and test reviewed commits in isolated workers. Verify clean locked builds, manifest trust, exact artifact and configuration digests and rejection of substituted outputs, including prompt-only builds.

## 2. Cut over a linked project

- [ ] 2.1 Document migration and implement comparison of source, overrides and outstanding drafts. Test export, explicit discard, generation changes and aborted cutover without losing history.
- [ ] 2.2 Enforce Git authority across publication, restore and startup after cutover. Test old clients, provider outages and restarts alongside unchanged unlinked publication and optional sync. Inject a conflicting catalog record during a Git outage. Verify that only matching retained releases can run, drift is visible and re-indexing recovers the reviewed specifications.
- [ ] 2.3 Add readiness checks and guarded activation with audit. Test competing publishers, failed starts, rollback of incomplete activation and drift across replicas.

## 3. Prove the full deployment lifecycle

- [ ] 3.1 Use disposable repositories and offline GTM fixtures to compare local, self-hosted and managed edits from the same base. Verify identical prompt, bounded setting, executable step and workflow diffs and unchanged unrelated files. Compare the pre-migration and migrated GTM fixture catalogs and behavior, preserving existing IDs and ensuring startup wiring supplies no hidden portable definitions.
- [ ] 3.2 Review and merge, pull into a second clean checkout, build and activate. Assert all four behavior changes, exact run provenance and matching Git files without database export. Merge a developer edit and verify Studio refreshes. Repeat the four-to-eight model-call limit case through actual admission, including a queued run, continued authorization, rollback and active snapshot inspection.
- [ ] 3.3 Run an offline deployment matrix with an empty catalog, a populated installation and a second tenant. Check component parity after clean rebuild, searchable historical snapshots after retirement, and guarded recovery after Git or management-service downtime. Include a pending approval and a release rollback across environments. Verify a clean checkout plus the build manifest reproduces every portable setting without a database export.

## 4. Verify the canonical GTM project

- [ ] 4.1 Compare clean default and reporting builds across deployment modes. Reject stale generated metadata or a hidden host registration. Verify component counts and ownership, least-privilege views, stable keys and isolation of the two agents.
- [ ] 4.2 Rehearse table readiness, resource denial, an interrupted offline report, safe re-indexing and compatible rollback. Verify business rows and prior receipts survive, unapproved migrations never run, and incompatible rollback leaves the serving release unchanged.
