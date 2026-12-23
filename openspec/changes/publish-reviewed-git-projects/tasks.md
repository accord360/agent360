# Tasks

## 1. Establish project ownership

- [ ] 1.1 Define linked and unlinked project contracts, scoped repository bindings and capability discovery. Test duplicate bindings, invalid roots and existing unlinked clients.
- [ ] 1.2 Add scoped draft bases, review state and content-free audit records. Test upgrades against populated PostgreSQL and verify no history or active generation changes.
- [ ] 1.3 Document source, review and deployment grants in docs/STUDIO.md. Test the grant matrix with prompt editors, code authors, reviewers, operators and a second tenant.

## 2. Plan and apply local edits

- [ ] 2.1 Extend project mappings for shared files and typed changes. Verify deterministic diffs for GTM Markdown, JSON, Rust handlers and workflow definitions against a clean checkout.
- [ ] 2.2 Validate approved paths, owners and content before capture. Use sentinel tests for environment files, credentials, links, submodules and runtime payloads across previews, logs, persisted data and audit.
- [ ] 2.3 Add Studio draft, comparison, conflict and explicit local apply states. Verify saving alone changes no files and that a stale plan retains the draft.
- [ ] 2.4 Protect local writes with base, index and file checks plus recovery for interrupted multi-file updates. Test staged changes, untracked files, concurrent edits and unchanged HEAD.
- [ ] 2.5 Document the local Git review and manual commit workflow. Exercise the guide in a disposable checkout and verify production bundles exclude the development writer.

## 3. Submit remote reviews

- [ ] 3.1 Add server-side repository operations with scoped credentials and a provider contract suite. Exercise isolated self-hosted and managed bindings using the same project data.
- [ ] 3.2 Write confirmed changes to authorized review branches and open or update reviews. Verify expected-head conflicts, protected-branch denial, grant revocation and retries after a lost response.
- [ ] 3.3 Reconcile authenticated provider events against authoritative review state. Test replay, reordered events, changed review heads and tenant mismatches.
- [ ] 3.4 Show proposed, merged and deployed revisions separately in Studio. Document review and ordinary Git pull in docs/STUDIO.md and test remote changes and developer-originated updates in both modes.

## 4. Build and activate reviewed releases

- [ ] 4.1 Add immutable release, configuration and activation records. Verify full object IDs, scoped uniqueness, backward-compatible reads and absence of resolved secrets.
- [ ] 4.2 Verify independent review and checks against integrated commits. Test squash, merge, rebase, withdrawn approval and unreviewed additions.
- [ ] 4.3 Build and test reviewed commits in isolated workers. Verify clean locked builds, manifest trust, exact artifact and configuration digests and rejection of substituted outputs, including prompt-only builds.
- [ ] 4.4 Add readiness checks and guarded activation with audit. Test competing publishers, failed starts, rollback of incomplete activation and drift across replicas.
- [ ] 4.5 Document migration and implement comparison of source, overrides and outstanding drafts. Test export, explicit discard, generation changes and aborted cutover without losing history.
- [ ] 4.6 Enforce Git authority across publication, restore and startup after cutover. Test old clients, provider outages and restarts alongside unchanged unlinked publication and optional sync.

## 5. Pin execution and support rollback

- [ ] 5.1 Record local build evidence and effective configuration. Verify clean, staged, unstaged, untracked, missing Git and moved-checkout cases and block dirty or unknown promotion.
- [ ] 5.2 Pin release identity at root admission for API, CLI, chat, webhook, schedule and queued work. Assert each record matches the serving artifact and configuration.
- [ ] 5.3 Propagate identity through nested calls, fan-out, retries, approval and recovery. Restart under a newer release and test retained-worker routing, missing versions and revoked access.
- [ ] 5.4 Expose scoped release details in CLI, API, Studio and trace inspection. Test legacy unknowns, cross-tenant denial and redaction. Document how to find a run's source and distinguish pending changes from runtime drift.
- [ ] 5.5 Add audited reactivation and retention safeguards. Test rollback with pending executions and unavailable, incompatible, revoked or foreign artifacts. Exercise the documented rollback procedure without changing Git refs.

## 6. Prove the GTM roundtrip

- [ ] 6.1 Use disposable repositories and offline GTM fixtures to compare local, self-hosted and managed edits from the same base. Verify identical prompt, bounded setting, executable step and workflow diffs and unchanged unrelated files.
- [ ] 6.2 Review and merge, pull into a second clean checkout, build and activate. Assert all four behavior changes, exact run provenance and matching Git files without database export. Merge a developer edit and verify Studio refreshes.
- [ ] 6.3 Resume an earlier approval, roll back and run again. Compare recorded release tuples and fixture outputs before, during and after rollout. Verify no external delivery, sensitive values or cross-tenant data appear in the evidence.
