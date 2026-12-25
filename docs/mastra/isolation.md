# Isolated resources

Use [agent360_sdk::isolation](../../packages/adapters/src/isolation/mod.rs) from a trusted host.
Derive an independent lease from live host policy for each resource. Bind the scope to a
tenant-qualified run or workspace ID, or the exact approved skill digest. Do not accept
a grant, scope, approval result, image ID or transport callback from a model.
Revoking a grant invalidates its clones. Always close sessions when their owner ends.
These opt-in adapters do not change ordinary tasks, developer source access, SDK
authoring or model message types.

| API | Enforced boundary | Host responsibility |
| --- | --- | --- |
| Skill::activate | SHA-256 over version, instructions, sorted resources and declared capabilities. Both declaration and grant are required for a capability. | Approve a new digest after edits. Treat instructions as data and recheck permissions at every effect. |
| Workspace::mount and open | In-memory, regular UTF-8 files only. Reject links, traversal, absolute paths and aliases. At most 256 files, 4 MiB total. | Provide trusted entries and one grant per mount scope. Never dereference host paths during import. |
| Workspace::propose and apply | Review exact changes against one mount instance and revision. Recheck write permission and swap all files together. A receipt records the digest and new revision. | Review with the existing effect policy, request a new review after conflicts and export audit history before dropping the mount. No host filesystem changes. |
| Sandbox::spawn | Docker with a pinned local Linux image, read-only root, no volumes, no outbound network, unprivileged UID, no capabilities, 0.25 CPU, 64 MiB, 32 processes, 1–60 s. No application credentials, output or mounts. | Supply a trusted local daemon and approved image containing GNU timeout and /bin/sh. Run wait immediately on a blocking worker to enforce revocation. Dropping the handle requests removal. No fallback to local shell. |
| BrowserSession::perform | Fresh approval on **every** action, one run, HTTPS origin and isolated cookie state. | Bind approval to the exact action including method and payload. Provide a separate redirect-disabled transport per session. Pass only sanitized observations back to the agent. |
| VoiceSession::send | Audio lease plus separate record, synthesize and play rights. Each queue holds 16 frames of up to 16 KiB. Interrupt clears all three. | Own the device, stop capture on revocation and call revoke to flush immediately. External grant revocation is observed on the next queue access. |

Browser and voice tests use fake transports and frames. No remote service, microphone
or system browser is opened. Docker jobs are for approved local development images.
Treat scripts as public to the daemon. Container isolation depends on the host kernel
and daemon. Verify cleanup after daemon failure. Use a dedicated worker for untrusted tenants.

Run the [fixtures](../../packages/adapters/tests/isolation.rs) with a cached Linux image
and cgroup v2. Inspect and approve its immutable ID first.

```sh
AGENT360_TEST_IMAGE="$(docker image inspect node:24-slim --format '{{.Id}}')" \
  cargo test --locked -p agent360-adapters --test isolation -- --include-ignored
```
