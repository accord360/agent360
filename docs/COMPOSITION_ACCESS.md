# Service access for composed projects

Declare every service in project.rs. An app adapter implements the operation
contract. An MCP definition describes a server, its tools and each downstream
app. Selecting either starts no service and connects no account. For the
Scheduling example select Calendar first, then Scheduling. A Company Search
server supplied by the project uses the same `agent360_sdk::authoring::McpServer` builder.
Choose individual operations and non-wildcard resources with `Access::new`.
Bind a reviewed skill with its digest and an operation such as
`mcp-server/scheduling:availability`. Resource text and model arguments cannot
install a new operation. Inspect `project.service_manifest("lookup")?` before
granting anything. Run `definitions '{"needs":"lookup"}'` from the application
CLI for scoped reasons. Compare two manifests with `before.diff(&after)`.

## Provisioning and upgrades

```mermaid
erDiagram
    connected_apps ||--o{ mcp_server_app_requirements : supplies
    mcp_servers ||--o{ mcp_server_app_requirements : requires
    connected_apps |o--o{ user_connection_configs : targets
    mcp_servers |o--o{ user_connection_configs : targets
    connected_apps |o--o{ system_connection_configs : targets
    mcp_servers |o--o{ system_connection_configs : targets
    user_connection_configs ||--o{ user_connections : authorizes
    system_connection_configs ||--o| system_connections : provisions
```

Back up storage and pause old workers before enabling protected routes.
Opening SQLite or PostgreSQL installs additive service tables transactionally.
Scoped state changes and all seven projections share one commit. Project the
reviewed services with `Directory::project` for the same tenant, project,
environment and application. Previous revisions remain addressable. Import
only verified grants with opaque vault references. Legacy transient service
names provide no proof of access. Require reconnection for these accounts.

Use a trusted provisioning host to create each Setup and call authorize with
its expected revision. Authorization and credential ownership are independent.
The same user setup can serve multiple people. Give each selectable system
account a distinct configuration, rotate with the next grant version and
preserve the logical connection ID. A scope expansion requires a fresh grant.
Revocation keeps the row. An incompatible issuer, method or client change
requires reauthorization. Keep actual credentials outside Agent360.

Install an environment Driver that checks assignment authority, authorized
subjects, service audiences, schema digests, minimum scopes, resource filters
and revocation. Decline operations the adapter cannot constrain. Bind reviewed
slots with `Deployment::bind` and the trigger's `route`. System uses a designated
principal. Parent inherits the nearest selection, Root returns to the trigger's
account and Slot overrides one service only. Recipient and payload fields
never choose accounts. In User mode each dependency uses that user's personal
grant except an explicitly approved `Policy::share` for one exact Need.
A company index lookup still requires that user's document permissions.
A separate personal Calendar grant is required even after server login.
Roll back by disabling protected routes before restoring older workers.
Retain tables and pinned deployments until pending work is resolved.

## Private authorization and recovery

The host installs a ConnectAdapter with an authenticated private web channel
or a verified Slack DM. Slack actions use the existing signed interaction
endpoint and the initiating installation and user mapping. Web uses
`POST /v1/chat/connections` under the initiating authenticated session.
The adapter verifies its issuer, redirect, state and PKCE where applicable,
stores credentials externally, and returns a verified grant. Keep codes,
URLs and responses out of logs. No provider-specific OAuth server ships here.

When a user lacks personal access, the pending checkpoint emits
`waiting_for_connection`. Complete each private request as that same user.
Expired or undelivered actions can be reissued by an authorized retry on the
original checkpoint. Cancel the root to invalidate pending actions. Run
`resume_pending` after restart. Recheck shared assignments separately and
contact a project owner for a missing or revoked shared connection. Never
replace a personal grant or replay an uncertain external effect. Review the
operation receipt and reconcile it before retrying.

Offline exercises in `packages/sdk/tests/services.rs` cover duplicate callbacks,
reopened SQLite and PostgreSQL stores, private Slack and web conversations
and independent downstream grants. No external messaging is required.

## Check one placement end to end

Start with the offline `skill_in_agent_is_pinned_and_replayed_only_after_private_connect`
example in [services.rs](../packages/sdk/tests/services.rs). On lookup the expert
agent can choose its echo tool, whose reviewed help skill permits only
`mcp-server/search:find`. Pin the skill digest. Select its notes resource
explicitly. Editing the resource changes the digest and requires review again.
The separate direct workflow has no access to that file.

The manifest lists three conditional needs for the expert path. Search needs
server authentication, Drive read applies to the whole server and Calendar read
applies only to find. A reviewer can assign a shared search account and company
index to these exact operations. Effective access still intersects the initiating
user’s team scope. Calendar requires that user's personal connection. If it is
absent, stop at the saved proposal. A driver that cannot enforce the restriction
is ineligible, even with a valid server login.

To add availability, select `builtins::calendar("calendar")?` with its typed
adapter and `builtins::scheduling("scheduling")?` with a trusted endpoint
reference in project.rs. Use `Callable::<String, Vec<String>>::mcp("scheduling",
"availability")` and explicitly bind the resource and permissions at that step.
Scheduling requires independent server access and calendar.read. The integration
test `opt_in_preset_after_company_lookup_never_borrows_a_shared_grant` exercises
both custom and packaged operations with the same checks and receipts.

Select Reply, Notify Group, model agents, recall and workspace actions individually.
Reply uses the authorized origin. Notifications require the selected sink, approved
destinations and effect policy. Model agents need the configured model and budget.
Supply a subject-scoped memory reader and an explicit workspace grant with patch
review. Installing a preset grants none of these. To remove a selection, inspect
Where used, remove its callers and associated access rules, then remove the
declaration and rebuild. Verify that no remaining manifest requires it. Keep
older releases for pinned work or cancel it before retiring access.
