# Workspace project selection and storage

A standalone application needs no workspace file. The existing GTM Compose services use their original catalog, database volume and state keys. Adding a project ID creates a separate namespace. **Do not point a newly scoped project at old standalone state expecting automatic migration.**

## Local projects

In a disposable checkout with two SDK projects, create `agent360.workspace.toml` at the repository root. Coding Agents is a test project in this example. The distribution includes GTM.

```toml
version = 1

[[projects]]
id = "gtm"
root = "apps/gtm-agents"
application = "gtm-agents-demo"

[[projects]]
id = "coding"
root = "apps/coding-agents"
application = "coding-demo"
```

Each directory needs a typed `src/agent360_src/project.rs` and matching generated `studio.bindings.json`. IDs are stable and unique. The standalone namespace reserves `default`. Use disjoint real directories inside the checkout. The SDK reads only the approved projects. It does not execute checkout code for discovery.

Configure the trusted host independently. For example, to grant GTM only, run these commands from the checkout with the SDK CLI installed by the host.

```sh
export AGENT360_WORKSPACE_ROOT="$(pwd -P)"
export AGENT360_PROJECT_BINDINGS='[{"id":"gtm","root":"apps/gtm-agents","application":"gtm-agents-demo"}]'
agent360 projects list
agent360 projects show --project gtm
gtm-agents --project gtm inspect-sources
```

For a workspace launch, supply a durable binding for the selected project. Pass `--project gtm` before `start-cli` or `start-api` on the built application. Multi-project manifests require explicit selection even with one grant. The application checks the compiled source index and entry point. Regenerate the reviewed source map and rebuild after registration changes. The source generator verifies that the selected directory matches the compiled project root. Each application process gets only its own deployment settings, credentials and storage bindings. Configure a dedicated Studio token and enable linked mode on each workspace harness. The default single-project Compose socket remains standalone.

For a local Studio server, provide the same root and grants, a trusted absolute `AGENT360_WORKSPACE_CLI` binary path outside the checkout and `AGENT360_STUDIO_CONNECTIONS` such as `{"gtm":"http://127.0.0.1:3600"}`. Each authorized project needs its own loopback endpoint. Restart the gateway after changing trusted bindings. These grants are shared by a local gateway's users. Use separate gateways for separate access groups. A manifest cannot supply endpoints or credentials. Switching projects requires a new sign-in. Changing the manifest, mapping or running build invalidates the previous selection.

The optional private writer accepts `SOURCE_BINDINGS` as a JSON list of the same grants, each with a `role` field. For example `[{"id":"gtm","root":"apps/gtm-agents","application":"gtm-agents-demo","role":"prompt"}]`. Use the existing trusted repository, branch, private socket and checkout mount. Only an authorized `author` can propose Rust storage policy edits. The writer checks the manifest revision and project directory before accessing a draft or accepting a ticket. Git review changes files only. It cannot provision databases or remove business data.

## GTM storage

The factory in [storage/primary.rs](../apps/examples/gtm-agents/src/agent360_src/storage/primary.rs) registers permitted adapter kinds, logical role bindings, durability and artifact retention. The SDK publishes the policy and component references. Resolved endpoints, secret values, conversation contents and rows stay out of this manifest. Only a trusted launcher should supply physical bindings.

| Selector | Result |
| --- | --- |
| Standalone local fixture with no database selectors | Volatile in-process store |
| `AGENT360_EXAMPLE_DB` | SQLite file |
| `AGENT360_EXAMPLE_POSTGRES_HOST` | PostgreSQL, with optional `_DB` and `_USER` suffixes replacing `_HOST` and required `AGENT360_EXAMPLE_POSTGRES_PASSWORD` from the private environment |
| SDK `with_storage` | Reuse a validated host-owned primary handle |
| SDK `with_role_store` | Supply a separate logical binding named by the registered plan |

GTM defaults to one shared handle for runs, conversation history, memory and Slack. GTM and HR retain eight messages each. The caller owns a thread transcript. Each agent receives only its own context and GTM also checks the originating thread. Neither policy enables automatic fact writes or semantic recall. The SDK validates working memory schemas, expiry and embedding dimensions when enabled.

Conflicting selectors, incomplete role bindings and failed opens stop startup. Slack HTTP, Socket Mode and identity linking require durable storage. Physical adapters are created only after settings preflight. PostgreSQL supports the persistent component catalog. SQLite retains runtime records without providing that catalog.

Before switching an existing binding, back it up and verify a disposable copy. Check application, project and environment identity, compare run IDs, pending approval step, transcript and Slack receipt revisions before and after two restarts. Do not deliver or replay messages. Retain the original volume, binding, previous binary and release metadata. If verification fails, stop the candidate and reopen the original binding with that binary. Restoring a Git revision alone cannot roll back state. Resolve intervening writes before restoring a backup.

## Offline verification

```sh
cargo test --locked -p agent360-sdk --test workspace
cargo test --locked -p agent360-adapters --test project_storage
cargo test --locked -p agent360-gtm-agents storage_upgrade_sqlite
cargo test --locked -p agent360-gtm-agents review_compiled_sources_in_studio -- --ignored
cargo build --locked -p agent360-sdk --bin agent360
(cd apps/studio-web && AGENT360_TEST_CLI="$(cd ../.. && pwd)/target/debug/agent360" bun test)
```

Run the ignored `shared_postgres_scopes_roles_and_catalog_across_restarts` and `storage_upgrade_postgres` tests only with disposable PostgreSQL databases. Set `AGENT360_TEST_PG_HOST` (loopback address and port), `AGENT360_TEST_PG_PASSWORD` privately, and `AGENT360_TEST_PG_DATABASE` to a fresh database for the GTM fixture. The adapter test uses the disposable `agent360` database. Both use the `agent360` database user.

## Promotion, rollback and recovery

See [Git-derived settings](GIT_SETTINGS.md) for the separate component index,
release evidence and recovery checks.

Use `agent360_sdk::workspace::deployment::StorageTarget` in the trusted release
host. This API reuses the existing release environment and its run pins. The
GTM development CLI opens its selected binding directly and does not run a
deployment controller.

1. Resolve the selected application and verify the compiled map and entry point.
   Pass a separate metadata store, the verified workspace and a live grant check.
2. Stage the compiled plan against the selected environment's physical bindings.
   Give every logical binding an opaque generation number and change it whenever
   the underlying store changes. Staging checks the actual handles and requires
   durable, fenced revisions. It does not switch traffic.
3. Verify the immutable artifact, policy receipt and logical binding generations.
   For promotion or rollback across different receipts, use a
   `TransitionReview` identifying both receipts and host-verified migration and
   recovery evidence. Reject missing compatibility or uncertain recovery. Keep
   prior stores available for pending runs. Concurrent updates use the metadata
   store's expected revision.
4. Resolve each admitted run using its authorized stored pin. If a matching
   binding is missing or authorization has changed, block recovery. Never bind a
   pending run to the newest store by default.

The SDK's `ProjectData` implements paired typed rows on the selected state
adapter. It scopes an operation by application, caller and verified user inside
the project namespace. The host separately grants read, insert, rendering,
artifact retrieval and migration access. A failed insert leaves no partial
parent row. A concurrent duplicate can compute the same pure result twice, but
only one atomic record and one accepted artifact are retained. Do not use this
pattern for an irreversible external action.

Schema receipts include a structural revision, actor digest, timestamp and
migration and recovery references. The reviewed compatibility callback must
confirm the new reader and any pinned readers can handle the transition.
Previously approved compatible versions stay readable. Destructive schema
changes need a separate operator migration. Expired artifact receipts block
access and rerendering. The adapter does not purge physical database pages.

## Additional checks

- `cargo test --locked -p agent360-sdk --test storage_release` tests pinned
  releases, revoked access and rollback.
- `cargo test --locked -p agent360-sdk --lib scoped_atomic_rows` tests grants,
  same-scope references, duplicate operations, failed transactions and expiry.
- `cargo test --locked -p agent360-gtm-agents monorepo_cli` checks explicit
  project selection and reused run IDs across fresh CLI processes.
- For the Docker checks, set `AGENT360_TEST_IMAGE` and
  `AGENT360_TEST_RENDER_IMAGE` to a trusted local Linux Python 3 image ID with
  GNU timeout and no declared volumes. Run
  `cargo test --locked -p agent360-adapters --test isolation -- --include-ignored`.
  See the [GTM example](../apps/examples/gtm-agents/README.md#optional-qualification-report)
  for the report restart and lost acknowledgement test.
