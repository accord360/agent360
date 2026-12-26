# Publishing a reviewed Git project

Use this procedure when moving an installation from mutable Studio publication to reviewed releases. The switch applies to one tenant, project, environment and application. Local checkout edits, PR creation, merge and candidate indexing leave traffic on the current generation.

## Operator responsibilities

The SDK implements verification and the atomic switch. Operators supply authenticated repository and build services, storage, worker routing and resource checks. A customer-operated installation can provide all of them locally. Platform deployments need separate credentials, artifact access, authorization, audit and state for each tenant. A commit hash grants no access. The development Compose stack has no deployment controller configured.

1. Configure a trusted [ReleaseHost](../packages/application/src/releases/reviewed.rs) and implement its `publisher()` using the [Publisher contract](../packages/application/src/releases/reviewed/publication/migration.rs). Bind the current authenticated principal to opaque operator, reviewer and author IDs. Use a stable installation and logical repository ID, protected branch, application, project root, required check names and trusted builder ID. The SDK pins this policy to the installation at cutover. Replacing that policy needs a separately reviewed migration.
2. Obtain the protected integration commit and complete tree from the repository service. Resolve the independently approved head and its tree, the author set, current approval and each successful required check. Full Git object IDs must use the same object format. Squash, rebase and merge can change the commit ID. A different tree requires fresh review, even when a change seems unrelated. Required checks must pass on the integrated commit. A webhook can trigger reconciliation only.
3. Start a clean, disposable worker on that exact commit, without credentials, runtime state or network access. Supply pinned dependencies and a recorded toolchain. Compile and test with `cargo build --offline --locked` and `cargo test --offline --locked`. For GTM run `gtm-agents check-sources` and compare `inspect-sources` to the reviewed declaration. Generate corrections in a source review. Fail the build on stale ownership, hidden registrations, unreviewed changes or test failure. Apply the same process to prompt-only changes.
4. Hash the final executable externally with SHA-256. Obtain the compiled `git_candidate`, check source membership against the reviewed files and retain the exact `Reference`, including manifest and settings digests. Authenticate the [BuildReceipt](../packages/application/src/releases/reviewed/publication.rs) through your builder's trusted channel. Retain it with the artifact and catalog. A browser, editable database record or candidate process cannot vouch for a successful build. The adapter is responsible for authenticating this channel. The SDK rehashes the bytes it receives.
5. Stage eligible workers without admitting traffic. Call `Application::prepare_release` in the worker. Resolve a separate non-secret binding revision for each destination. `Publisher::ready` must observe all required replicas, current resource permissions, schema compatibility, pending work, retention and isolation. Report each measured fingerprint with `Readiness::fingerprint` and the eligible resource revisions corresponding to `Readiness::required`. Never copy expected values into the response without performing those checks. Run schema transitions separately under migration authorization. Preserve compatible old schema versions, rows, operation receipts and artifacts.
6. Use a shared state store for the controller and workers. Verify a backup and rehearse restoration. Upgrade every replica before cutover, drain legacy work and prevent old workers from serving traffic. Pre-existing unpinned executions need explicit reconciliation. Retain prior release workers for pinned continuations.

## Reconcile and publish

Open `Environment::project` for the exact scope and call `compare_migration(&reference)` on the first publication, including an empty catalog. Supply legacy source owners from the installation. The comparison covers active values, workflow and table contracts, ownership and unpublished drafts including their original bases. Restrict whole-value access with `Publisher::inspect`. Any hidden difference blocks cutover.

For Studio, set `RuntimeSettings.studio_controller` to a [StudioController](../packages/application/src/releases/reviewed/publication/studio.rs). Resolve a single staged destination for the caller, using `Prepared::destination` or authenticated worker observations. Operators need full catalog and publish permission plus live release grants. Open **Dashboard → Reviewed Git deployment → Review candidate**. Check the repository, branch, root, environment, candidate commit and fingerprints. Review each difference.

- To keep a value, use `Comparison::export` or copy the existing value into the appropriate source review. Update the project file, merge, rebuild and refresh the comparison. Rebase private drafts explicitly. An export alone never resolves a difference.
- To select Git over an override or draft, mark its discard checkbox. Original drafts, bases, generations, runs and history remain stored. The decision records which differences were discarded.
- To abort, leave without activating. The previous publication policy remains in effect.
- Choose **Activate** only after reviewing the final selection. The admin GET and POST at `/v1/admin/deployment` bind confirmation to the actor, destination, current generation, comparison and measured configuration. The browser submits only the ticket and explicit discard IDs. Refresh after a conflict or lost response and inspect the active generation before retrying.

The equivalent SDK call is `publish(expected_generation, &prepared, Some(resolution))` for cutover and `publish(Some(current_generation), &prepared, None)` thereafter. Use the exact comparison revision and discard set. The SDK rechecks integration, replicas, configuration, catalog and grants. PostgreSQL locks the legacy scope and compares the snapshot and drafts again before committing the authority fence, audit and release pointer together. Old catalog writes fail. The lower-level `activate` path is unavailable to publication hosts and fenced deployments. Unlinked installations retain existing publication, restore and optional development sync.

## Recover and verify

Check `active()`, `history()`, `decisions()` and the [run inspection procedure](RUN_RELEASES.md). A failed check leaves the current release selected. Review the failed stage and operator ID. A provider outage blocks new publication. Retained workers can serve while local authorization, artifact, configuration and catalog evidence remain valid. Route by the original root for approvals and queued work. Use `rollback(expected, &retained)` for an emergency switch after compatibility checks. Make permanent corrections through Git.

If Studio reports catalog drift, compare the frozen legacy snapshot and derived index against retained evidence. A trusted operator can call `CatalogStore::reindex_git` with an independently verified candidate to reconstruct one derived snapshot. Recheck its reference, search historical components and confirm the active release. Investigate conflicting legacy writes separately. Reindexing grants no activation authority.

## Offline rehearsal

Run `python3 scripts/check-reviewed-publication.py` on macOS with Python 3.11+, Command Line Tools, Rust and a populated offline Cargo registry. This local acceptance script uses trusted synthetic inputs, a restricted build profile, temporary Git repositories and SQLite. It runs the compiled GTM test worker and separately checks and hashes the CLI. It exercises a four-to-eight call budget, prompt, executable step, routing, approval, rollback, developer refresh and reporting variant. It uses simulated review and builder identities. Use dedicated isolated infrastructure for untrusted builds.

Run the PostgreSQL checks only against a disposable `AGENT360_TEST_POSTGRES` database.

```sh
cargo test --locked -p agent360-gtm-agents publication_cutover -- --ignored
cargo test --locked -p agent360-storage --test git_catalog --test catalog -- --ignored
cargo test --locked -p agent360-sdk --test project git_settings_selection_recovery_and_drift -- --ignored
```

This first implementation retains deployment history, decisions and root reservations in versioned state. Monitor record size and contention. Artifact retention, service provisioning, identity integration and worker orchestration remain operator responsibilities.
