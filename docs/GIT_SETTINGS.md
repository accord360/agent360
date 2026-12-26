# Git-derived settings and release history

A Git-linked project builds its portable settings from the checked-out SDK declaration and its mapped files. A draft, a merged commit, a catalog import or a restart does not select a new production release. Unlinked applications retain their existing database publication path.

## What Studio shows

- **Agents → Settings** shows the compiled source, the candidate selected for comparison and the running version. A host can enforce a lower model-call ceiling. Studio shows that limit separately.
- In an authorized, writable checkout, open **Components → configuration/defaults** to compare your pending or saved draft and checkout values with the candidate and active configuration. An omitted override uses the declared SDK default. Use the existing source review to apply a local edit.
- **Agent versions → Restore version through Git** prepares a settings and prompt proposal in a linked checkout. Review the diff before applying. Changes that no longer fit current registrations need review in the repository.
- **Runs & traces** shows the selected run's generation and, on a verified deployment, the retained commit, settings digest and reviewed agent limits. These describe the configuration pinned for that run. They do not establish which agents ran or how many calls were made.

The host must supply an authorized release selection to show verified commits. Plain linked development uses compiled values, reports differing stored overrides and records local build evidence with each new run and has no verified candidate by default. Local stores without a persistent catalog support discovery only. The example Compose setup does not provision a production deployment controller.

## Build and import

Use the same SDK application for local, self-hosted and managed builds. The trusted builder checks out the approved repository and project path, verifies a clean tree at the full commit, compiles the project and checks the source map. Use a stable repository ID, never a remote URL containing credentials. Pass the full lowercase commit ID and SHA-256 of the built artifact.

```rust
use agent360_sdk::{CatalogStore, Project, Result, Workspace, git};
use std::path::Path;

fn import(
    project: &Project, root: &Path, db: &dyn CatalogStore,
    workspace: &Workspace, trusted: &git::Reference,
) -> Result<()> {
    let files = project.check_sources(root)?;
    let candidate = project.git_candidate(trusted.build.clone(), files)?;
    let verified = candidate.verify(trusted)?;
    db.index_git(&workspace.scope(project.id())?, &verified)
}
```

The builder can serialize the candidate and obtain its reference with `candidate.reference()?`. Retain the reference and artifact in independently authenticated storage. The caller must verify the repository, commit, artifact and reference **outside** the catalog. Hashing a submitted document alone cannot establish review or authorship. The SDK performs consistency checks. It does not fetch Git, approve changes, verify signatures or promote builds.

The compiled `configuration/defaults` settings resource owns mapped overrides. Each overridden component must provide its complete typed configuration. Missing keys, duplicate owners, invalid values and mismatched build evidence fail closed. Removing a component override restores its declared default without consulting previously published rows. Use `ProjectResource::secret_reference` with an `EnvField<SecretString>` to register only a logical field name. Resolve the value from current environment credentials at use. Keep prompts, contracts and read-only reasons free of credentials or user data. Treat the manifest as private because it can contain prompt text.

## Storage and authority

PostgreSQL stores versioned descriptors and ordered dependencies in the existing component tables. A separate namespace binds tenant, project, application, environment, repository and project path. Each build has a membership record in `agent360_git_builds` linked to a configuration snapshot. Component revisions include typed settings, contracts, logical owners and workflow placements. Paths and file digests belong to release membership. Moving a file alone preserves the portable revision. Shared implementations count once. Generated records, relationships and placements have separate classifications.

An import takes a transaction lock, inserts the complete graph and verifies its membership and edges before commit. Reimporting identical evidence reuses the existing result. Reusing an artifact identity with conflicting evidence fails. Missing entries remain available through the original release. Table schemas, retention and sandbox policies are indexed independently of operational rows and report files.

Only trusted hosts may access raw `CatalogStore` and `git::Verified` data. Use `git::search` for scoped reads. Check the requested workspace and reference first, then apply current component, field and source grants to each query. Studio requires full catalog access for release comparisons and authorized run inspection for pinned values. A missing candidate never substitutes the active value.

## Selection and recovery

Set `config.runtime.project_sources` to the checked source index, then provide a trusted `GitReleases` in `config.runtime.git_releases` before constructing the application. Its active record includes the workspace, verified release, generation, predecessor and audit reference. Its optional candidate and prior activation map are for inspection. Preserve every referenced activation, including repeated selections of the same release during rollback. Use `call_ceilings` for stricter operational limits. The selected executable must reproduce the active manifest and its stored snapshot. An incompatible historical generation cannot execute on this worker. The host owns deployment selection and routing to retained executables. Use the [reviewed activation and routing API](RUN_RELEASES.md) to select retained generations and enforce worker readiness.

1. If evidence is missing or inconsistent, stop admission for the affected release. Leave a healthy deployment selected. Never substitute the newest database generation or fetch an unreviewed Git head.
2. Restore the retained artifacts, independently verified references and toolchain. Verify each retained candidate before import. Build a clean derived index for the same scope on a recovery database. Reimport every release needed by active and pending runs. Compare both digests, membership, ownership, placements and visible counts with the trusted artifacts. Test that an interrupted import leaves no partial graph.
3. Restore operational backups separately. Preserve the original tenant and application namespaces, run and approval records, conversation and business data, deployment history, run pins, source drafts, review receipts and audit events. Reauthorize current users and adapters through the identity service. Restore credentials from the secret manager. Git cannot recreate these records or restore revoked permissions.
4. Verify the intended activation, read a known historical run and confirm live grants before the host switches to recovered infrastructure. If verification fails, retain the prior verified instance. Indexing alone never switches traffic.

## Verification

Run the ordinary workspace tests and Studio tests. For integration checks set `AGENT360_TEST_POSTGRES` privately to an isolated, disposable PostgreSQL database. The storage test injects a failed write and removes only its own temporary index records to exercise recovery. Do not use an application database.

```sh
cargo test --locked -p agent360-storage --test git_catalog -- --ignored
cargo test --locked -p agent360-sdk --test project git_settings_selection_recovery_and_drift -- --ignored
cargo test --locked -p agent360-gtm-agents git_gtm -- --include-ignored
cargo test --locked -p agent360-gtm-agents git_report_index
cargo test --locked -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored
```

These use synthetic data, offline builds, a controlled selection fixture and a disposable writer checkout. They perform no provider calls or Slack delivery.
