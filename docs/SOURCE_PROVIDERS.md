# Author a Git provider

Build a trusted connector against `agent360_sdk::sources`. The independent [example crate](../packages/sdk/examples/custom-source/src/lib.rs) has only the SDK as a dependency. Never load an implementation, credentials or grants from a checkout. Use an isolated, platform-approved connector process for a customer's implementation.

1. Implement `Provider`. Choose a stable key and label, return `VERSION` (1), and register the implementation per instance with `Registry::register`. Reuse a key only for the same implementation and description. A distinct installation needs a unique instance handle. Add optional capabilities without changing existing meanings. A breaking contract needs a new version.
2. Resolve credentials privately, bind the installation to the current principal and tenant, and check expiration, cancellation and revocation before and after I/O. Scope repository access to exact approved ID and locator pairs. Reject replacements. Use bounded timeouts, page sizes and response sizes. Return only typed failures. No response body, URL, credential or exception text belongs in an error.
3. Supply full lowercase SHA-1 or SHA-256 commit IDs and bounded branch lists. List only regular files, retain object identity, and read immutable objects at the pinned commit. Never follow links, redirects or server-provided URLs. The registry pages results against the authorized inventory and grant. Never cache an authorization decision across requests.
4. Use `conformance::exercise` with a fixture containing two branches, a known file and an absent reference. Test revocation during reads and credential filtering separately. Run `cargo test -p agent360-sdk --test sources`.
5. Read is the default. Implement `ReviewExtension` only for operations the adapter can prove. A grant and an implementation must both authorize review. Review operations require a separately enabled, verified binding.

## Tested variants

| Adapter | Host authorization and locator | Evidence |
| --- | --- | --- |
| Local Git | Approved absolute checkout on the connector host. One checkout identity per host instance. Only HEAD is selectable, including a detached commit. | Disposable Git repo, no remote |
| GitHub.com REST 2026-03-10 | [Installation token](https://docs.github.com/en/rest/apps/installations), numeric repository ID, `owner/repo` | Offline installation, branches, immutable trees and blobs |
| Bitbucket Cloud REST 2.0 | Workspace slug as installation, OAuth bearer token, UUID without braces, `workspace/slug` | Offline [branches and source](https://developer.atlassian.com/cloud/bitbucket/rest/api-group-source/) with numeric pages |
| Azure DevOps Services Git 7.1 | Organization as installation, Entra bearer token, repository GUID, `organization/project-guid/repository` | Offline [refs](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/refs/list?view=azure-devops-rest-7.1), trees and items |
| Private Git | SDK-only example with an in-memory installation | Offline contract |

No live account is required. Live cloud variants remain unverified. For an opt-in live check, use a dedicated read-only grant and run the listing and connection commands below for each installation. Record the variant, test date, safe status, immutable read comparison and revocation result separately. Do not record tokens or file contents.

The cloud clients use fixed origins, no redirects and no retry. Host grants are explicit allowlists. Use short ASCII slugs, branch names and project paths. V1 bounds listings to 20 pages of 100 entries, tree results to 8192 entries, file reads to 256 KiB and REST metadata responses to 4 MiB. Bitbucket trees use a maximum traversal depth of 12. Unsupported names, links, submodules and unverified objects never become authorized writable files. Local discovery requires a trusted full checkout with a real .git directory, no alternate object stores and an installed Git client. Never expose arbitrary user-selected server paths.

## Connect a project

Open **Connect project** on the sign-in page or in the sidebar at `/connect-project`. Choose **Open local repository** or **Connect with GitHub**. Studio shows which integrations the operator has enabled. Neither asks you for a token. Harness sign-in stays separate. After authorization, choose an installation, approved repository, branch and project. A detached local checkout shows its exact commit. Studio shows the project directory, entry point, Git commit, file inventory and any matching build and deployment evidence. Refresh resolves a new head and invalidates the previous confirmation. Switch project to select another root. Disconnect releases the source session. None of these actions updates a checkout or deployment.

Source access is off by default. The existing Compose writer and runtime token do not grant access to this connector. The stock Studio image needs a separate trusted connector executable before the picker can be enabled. One way to deploy it is to include a compatible Linux build of `agent360` and Git in a private Studio image. For a managed installation, use a platform-approved executable that forwards the same requests to your isolated connector service. Never install a customer binary in shared Studio or bind a developer's home directory into it.

### Connect with a GitHub folder link

Choose **Connect with GitHub**, authorize the GitHub App and return to Studio. If you cancel, start again from Connect project. The host must have a GitHub.com installation with read access to the repository and an approved project mapping. The bundled local Compose connector only handles local checkouts.

1. Paste a folder link such as `https://github.com/accord360/agent360/tree/main/apps/examples/gtm-agents` into **Agent360 project location**. Use the project directory itself. Omit credentials, query strings and fragments.
2. Choose the installation if prompted, then select **Find project**. For overlapping branch names such as `feature` and `feature/demo`, choose the intended branch.
3. Check the application, project ID, repository, branch, directory and commit. Choose **Open project** to inspect the inventory. If the branch moved, repeat the lookup and check the new commit.

Studio parses the link locally. It uses the same connector requests and grants as the manual picker. Pasting a link cannot add a repository or grant access. If a project is missing, check the installation and the exact project directory, or use manual selection. For other providers use the manual picker.

### Local GTM connector in Compose

For read-only discovery, set `AGENT360_LOCAL_REPOSITORY=accord360/agent360` (or your checkout label) and `AGENT360_STUDIO_SOURCE=full`, leave `AGENT360_STUDIO_LINKED` unset and run `docker compose --profile full up -d --build --wait`. Use `gtm-agents` in both places for the smaller profile. Keep the same project name. The root file includes both connectors. [Linked mode](STUDIO.md#git-backed-studio-in-local-compose) enables discovery and a separately authorized writer.

1. Visit [Connect project](http://127.0.0.1:3000/connect-project) and choose **Open local repository**.
2. Run the displayed approval command on your workstation for your own request only. Use the same Compose project and files as above. Choose **Continue** within five minutes. Cancel or start again if the request expires.
3. Select the workstation, checkout label, branch and **default · apps/examples/gtm-agents**. Check the pinned commit. An unverified source is expected until the connector has independent build evidence.

The connector reads committed objects through the read-only Git directory. It needs no remote, network or published port. Its private state volume holds the checkout identity, connector secret and session database. Studio communicates over a private Unix socket. Approval grants no writer permissions.

The source session lasts up to 15 minutes. The development grant lasts seven days from connector startup. Restart just `example-gtm-agents-source` using the same Compose files to renew it for the same checkout. If the Git directory is replaced or its label changes, the connector fails closed. Verify the new repository and provision fresh connector state before rebinding. Keep the original volume if its history is needed.

### GitHub App setup

1. Install a GitHub App on the selected repositories with read access to metadata and contents. Register the exact callback `<STUDIO_ORIGIN>/auth/github/callback`. Use HTTPS outside loopback and omit the trailing slash from `STUDIO_ORIGIN`. Keep callback queries out of proxy logs. Studio uses the [GitHub App web flow with PKCE](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app).
2. Configure Studio server variables `AGENT360_GITHUB_CLIENT_ID`, `AGENT360_GITHUB_CLIENT_SECRET`, `AGENT360_GITHUB_TENANT`, `AGENT360_GITHUB_HOST` (absolute path to the trusted SDK executable) and `AGENT360_GITHUB_CONFIG_DIR` (absolute private operator-controlled directory). In a container, provision a Linux executable, read-only grants and separate writable state. The local Compose connector alone cannot provide GitHub access.
3. Create one configuration per numeric GitHub user ID. For example, for user 17 save the following as `17.json`. Replace the example tenant, user, installation and repository IDs, locator, project, private state path and deliberately expired Unix millisecond deadline. Use separate state per tenant and user.

```json
{
  "tenant": "team", "principal": "github-17",
  "state": "/private/connector/team-17.sqlite",
  "installations": [{
    "adapter": {"provider":"hosted","cloud":"github","token_env":"AGENT360_SOURCE_PROVIDER_GITHUB"},
    "grant": {
      "tenant":"team", "principal":"github-17", "instance":"gh",
      "installation":"123", "expires_ms":1,
      "repositories":[{"id":"42","locator":"accord360/agent360"}]
    },
    "projects":[{"repository":"42","project":{
      "id":"default","root":"apps/examples/gtm-agents","application":"gtm-agents-demo"
    }}]
  }]
}
```

The adapter schema includes `token_env`. Studio GitHub sessions use only the signed-in user's server-held credential. No installation secret is needed in that variable. The connector checks the [user's installation repositories](https://docs.github.com/en/rest/apps/installations) against the grant by ID and locator. For missing repositories, check the signed-in account, App installation, host grant and expiry. Disconnect before changing accounts. Authorization attempts last five minutes and sessions last at most 15 minutes. Keep requests on one Studio process because attempts and sessions are in memory.

### Trusted development setup

Build the Agent360 CLI from trusted Agent360 code with `cargo build --locked -p agent360-cli --bin agent360`. Keep connector configuration and SQLite state in a private directory outside all project checkouts. Use a dedicated account with read-only access to approved repositories. In containers, use container-visible paths. A host binary built for macOS will not run inside a Linux Studio container.

1. Set `AGENT360_LOCAL_CHECKOUT` on the connector host to a canonical absolute path. Run `target/debug/agent360 sources identify`. This prints a checkout identity based on that host's Git directory. A checkout moved or replaced on disk needs new approval. Use that identity for both repository fields below. A remote is optional.
2. Set `AGENT360_SOURCE_CONFIG` to the absolute path of an operator-managed JSON file. Replace the example ID, paths and expiration with your own values. `expires_ms` is an absolute Unix time in milliseconds. The example deliberately starts expired. This development connector serves a single trusted tenant and principal. Use separate grants, secrets and private state for different principals. The browser cannot select the principal or extend a grant.
3. Set `AGENT360_SOURCE_SECRET` on the trusted host from a private secret store. Use an independent random token of at least 32 characters. Keep this on the server. CLI clients can still use `AGENT360_SOURCE_ACCESS`. Keep provider tokens separate. Never put either credential in the repository or on the command line.
4. Set `AGENT360_SOURCE_HOST` on the Studio server to the absolute connector executable. This is also how the stock CLI invokes an external provider host. For the built-in connector the CLI may omit the variable and resolve its own trusted host configuration. Studio passes only PATH, the connector secret and config location, and variables named `AGENT360_SOURCE_PROVIDER_*`. Set `STUDIO_ORIGIN` to the exact loopback browser origin and `AGENT360_SOURCE_APPROVAL_DIR` to an absolute private directory owned by the Studio user (mode 0700). Run the displayed approval command from the repository root as that user with the same directory variable. Studio sessions use an HTTP-only cookie and server memory for at most 15 minutes. Restarting Studio requires fresh source login.

```json
{
  "tenant": "local",
  "principal": "developer",
  "state": "/private/connector/state.sqlite",
  "installations": [{
    "adapter": {"provider": "local", "root": "/approved/agent360"},
    "grant": {
      "tenant": "local", "principal": "developer",
      "instance": "desktop", "installation": "workstation",
      "expires_ms": 1,
      "repositories": [{"id": "CHECKOUT_ID", "locator": "agent360"}]
    },
    "projects": [{
      "repository": "CHECKOUT_ID",
      "project": {"id": "default", "root": "apps/examples/gtm-agents", "application": "gtm-agents-demo"}
    }]
  }]
}
```

For CLI hosted Git, replace the adapter with `{"provider":"hosted","cloud":"github","token_env":"AGENT360_SOURCE_PROVIDER_GITHUB"}` and configure a scoped installation token on the connector host. The other cloud keys are `bitbucket` and `azure`. Use separate credential variables, instance names, installation IDs and repository identities per registration. Restrict GitHub grants to repositories present in the installation inventory. Follow the locator formats in the table above. Use the stable ID rather than treating the URL as identity. An unavailable provider cannot switch to a different connector to complete a request.

For a monorepo, list one project grant for each permitted entry in [agent360.workspace.toml](WORKSPACE_STORAGE.md). Only exact matches are available. Without the manifest, allow exactly one project, with `.` for the repository root or an explicit subdirectory. An optional `paths` list in a project grant restricts files relative to the project. Include `src/agent360_src/project.rs`. The resolver reads workspace and index metadata internally. It returns file paths and declaration labels, never raw file bodies. The project list and inventory are independent of runtime workspaces, table data and report jobs.

### CLI and lifecycle

```sh
agent360 sources list
agent360 sources repositories desktop
agent360 sources refs desktop agent360
agent360 sources projects desktop agent360 main "$COMMIT"
agent360 sources open desktop agent360 main "$COMMIT" default
agent360 sources status
agent360 sources refresh
agent360 sources disconnect
```

Use the exact branch and full object ID returned by `refs` for `main` and `COMMIT` respectively. Use `HEAD` for a detached checkout. Set `AGENT360_SOURCE_SESSION` when separate terminal sessions should maintain independent selections. The connector stores only a scoped selection, digests, expiry and an opaque confirmation. Access checks repeat on every read. A changed branch requires refresh. Changed installation, repository or project identity requires reselection. The source connector does not change the independent checkout writer, review drafts, runtime database or release pointer.

### Evidence and integration

Only the trusted host may supply `Allow.evidence` from a verified build. Match `identity` (tenant, provider, instance, installation, repository ID and project), `commit`, `entry_digest` and `index_digest` to independently validated build records. The last two are lowercase SHA-256 digests over exact UTF-8 bytes. Do not promote a checkout's own hashes into trusted evidence. Unverified labels remain claims. Set an optional top-level `runtime` from an authenticated deployment record containing the same identity and the deployed commit. A different identity blocks combined operations. The picker does not infer runtime identity from names or the current Studio session.

A separate planner must call `SourceHost::recheck` with the original session and ticket, require a verified view and matching capability and reauthorize the actual operation. Tickets alone grant no privileges. The review RPC accepts only the selected ticket and typed review operations. Direct apply, publish, arbitrary commit, build and deploy commands remain unavailable.

The [standalone example](../packages/sdk/examples/custom-source/src/main.rs) calls `serve_one` with its own registry. Build with `cargo build --manifest-path packages/sdk/examples/custom-source/Cargo.toml --locked`. Configure `AGENT360_SOURCE_HOST` to the resulting `private-git` binary and `AGENT360_SOURCE_PROVIDER_STATE` to a private absolute SQLite path. Use the same access secret flow as above. The example serves only synthetic repository objects. The CLI and Studio invoke the trusted host with `sources rpc`, send one bounded JSON request via stdin and consume one JSON response. Treat stdout as a private protocol. Never print provider errors, environment variables or request bodies.

### Reproduce the offline checks

```sh
cargo test --locked -p agent360-sdk --test sources
cargo build --locked -p agent360-cli --bin agent360
cargo build --locked -p agent360-sdk --example source_fixture
export AGENT360_TEST_CLI="$PWD/target/debug/agent360"
export AGENT360_TEST_SOURCE_FIXTURE="$PWD/target/debug/examples/source_fixture"
(cd apps/studio-web && bun test tests/sources.test.tsx)
```

The test connector is only for disposable fixtures. The tests exercise both project roots, hosted clients against in-memory responses, a no-remote Git checkout, the independent provider, the Studio server gateway and rendered inventory. They test missing, stale and forged evidence separately from matching evidence, and verify that discovery leaves Git unchanged. No cloud account, Slack connection or provider write is exercised.

## Optional Git review service

Discovery is read-only by default. The review host must be isolated from untrusted code, have a private temporary directory, a trusted Git executable and a private SQLite state file per deployment. Keep the production browser and local writer separate. Use the SDK source host in a private process or an isolated service account. The development Compose connector remains local and read-only.

For one hosted installation, set `grant.review` to true. Add a sibling `review` object alongside `grant`, `projects` and `adapter`. This example grants one prompt. Replace the sample IDs and the expiry with actual trusted values.

```json
{
  "token_env": "AGENT360_SOURCE_PROVIDER_REVIEW",
  "expires_ms": 0,
  "policy": {
    "hosting": "self_hosted",
    "scope": {
      "tenant": "org",
      "principal": "dev",
      "instance": "git",
      "installation": "engineering",
      "repository": { "id": "42", "locator": "engineering/mono" },
      "project": "gtm",
      "root": "apps/gtm",
      "target": "main"
    },
    "owners": ["prompt/gtm"]
  }
}
```

Use `managed` for a managed installation. Match the grant, verified evidence, project root and full repository identity exactly. Use a separate installation-scoped write token with at most one hour remaining. Rotate it and its absolute millisecond expiry through the trusted host. Restrict pushes to the dedicated `agent360/` namespace at the provider and protect the destination. The connector uses Git over HTTPS for bare object transfers and the provider pull request endpoints for lookup and creation. See [GitHub](https://docs.github.com/en/rest/pulls/pulls), [Bitbucket Cloud](https://developer.atlassian.com/cloud/bitbucket/rest/api-group-pullrequests/) and [Azure Repos](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/pull-requests/create?view=azure-devops-rest-7.1). Offline fixtures cover these protocols. Live credentials and provider-specific branch rules require installation testing.

For an independent connector, wrap the discovery implementation with `WithReviews(provider, extension)`. Implement `ReviewExtension` with a deterministic, expected-head write, an authoritative branch and destination lookup including closed reviews, and idempotent open. Validate the context before each effect. Call `SourceHost::enable_reviews` with a trusted policy. Run `conformance::review_access` plus the failure cases in `packages/sdk/tests/reviews.rs`. A local SDK host can enable comparison with `Hosting::Local` and explicit local and review grants. For the bundled local adapter, set policy hosting to `local`, grant both `local_apply` and `review`, and omit the review token and expiry. A local comparison cannot invoke remote submission.

The connector verifies server-supplied file grants and every owner. Review operations accept a mapped file and its complete proposed text. Direct index edits are refused. For registration, table, workspace and sandbox edits an isolated trusted builder must independently check the proposed source and supply a `policy.checks` entry with the full base commit (`base`), project-relative `path`, lowercase SHA-256 over the exact proposed bytes (`after_digest`), regenerated index text (`index`) and affected component keys (`affected`). Include every impacted consumer and any additional index grant. The host must supply these checks outside Git. No builder runs in the writer. An unsupported transformation or missing check blocks submission. No migration or report action runs during review.

New SDK modules use a separate additive review operation (`kind: "create"`). Enable this only for trusted Rust authors. It requires verified project evidence, an unrestricted project source subtree, all existing component owners and the explicit `studio/create` entry in `policy.owners`. This grants permission to propose executable code in new agent, prompt, workflow and trigger modules together with SDK registration insertions. Existing module replacements and raw edits to the index are excluded. Preview returns the proposed files and a confirmation for the exact change. Resubmit with that confirmation to open a review. Never run unreviewed code in the connector. The reviewer must [regenerate and check the index](STUDIO.md#create-rust-source-in-studio) in a trusted checkout before merging. Existing mapped-file edits keep their independent builder checks.

A trusted webhook ingress must validate the provider's native signature and installation before calling `SourceHost::review_event`. Pass a separate installation relay key of at least 32 bytes, the exact JSON bytes of a `ReviewEvent` and their binary HMAC-SHA256. The normalized envelope contains identity, hosting, delivery ID, source branch and millisecond timestamp. It expires after five minutes. The connector ignores approval payloads, deduplicates deliveries, checks grants and fetches the current review independently. Manual inspection works without a webhook receiver. The SDK supplies the receiver boundary, not an internet-facing webhook endpoint.

The local journal records intent fingerprints, affected owner IDs, revisions, delivery IDs and review state. It never stores source text or credentials. Back it up with the connector state and use a single shared journal for retries. Pending entries survive process restarts. The journal is separate from the application database and requires operator retention management.
