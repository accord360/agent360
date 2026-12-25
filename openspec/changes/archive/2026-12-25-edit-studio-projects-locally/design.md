# Design

## Context

The [development writer](../../../../apps/studio-web/src/api/source-sync.server.ts) already supports selected mappings. [Source sync tests](../../../../apps/studio-web/tests/source-sync.test.ts) cover local editing. Compose currently mounts only the read-only source map.

## Goals / Non-Goals

Edit a GTM prompt, inspect the unstaged diff, rebuild, then observe a developer edit in Studio without losing a concurrent draft.

The first acceptance fixture uses the existing GTM Markdown mapping. Start on an explicitly opted-in development checkout. Keep unlinked publication working. A linked preview must never fall back to database publication. Use supplied project identities for multi-project tests until workspace discovery is available.

## Decisions

### Make the project and checkout visible

Use `<repository>/<project directory>/src/agent360_src/` for every new SDK project. Provide the same convention through SDK templates, project validation, source bindings and Studio. Group definitions under `agents/`, `workflows/`, `steps/`, `tools/` and `surfaces/`, with prompts under `agents/prompts/`. Only registered resources appear as executable. An existing nonstandard layout requires an explicit reviewed mapping or migration before enabling writes. Preserve existing unlinked behavior.

Keep a persistent repository header on the component tree, visual forms, Source editor, review and confirmation. Show the authorized repository name and owner, project directory relative to its root, current branch or detached state, base commit, target branch, environment and deployed revision. Use repository-relative breadcrumbs for the selected file. Resolve all fields from the trusted binding and actual checkout or remote tree. Never guess a branch or expose credential-bearing remotes or server filesystem paths. Missing or stale identity disables writing. Switching projects or branches invalidates prior confirmation and keeps drafts scoped to their original base.

Show the tree rooted at the selected project's component directory. List every additional mapped file affected by a change, including `studio.bindings.json`, `src/agent360_src.rs`, `src/application.rs` and legacy `src/studio.json` during migration. Mark added, modified, renamed and removed files. Separate the existing Git changes (staged, unstaged and untracked) from Studio's proposed patch and from the deployed version. Render the exact before and after diff for each authorized affected file, including new files absent from ordinary Git diff. Block incomplete reviews. Visual controls and the developer Source editor share one review and confirmation path.

### Share one change planner

Resolve a server-owned binding from tenant, project and application to provider instance, immutable repository ID, subdirectory, protected ref, allowed paths and policy revision. Scope deployment permissions independently by environment. Browser requests carry logical component IDs, expected base and edits. Never accept an arbitrary filesystem root, repository URL or credentials from a draft.

Extend the existing binding format with typed ownership and edit permissions. Use Markdown for prompts, deterministic JSON for portable settings and Rust for topology and executable handlers. Preserve unrelated formatting, prior edits and line endings. Require developer rights for Rust or policy changes. For shared files enumerate every owner before showing content. Unmapped or ambiguous changes remain drafts with an actionable explanation. Explicitly map new files and show them in review. Never silently save a runtime-only substitute.

Use a common planner for both writers. Bind an expiring plan to actor, scope, base object ID, draft version, mapping revision, affected file hashes and destination. Recheck all inputs at confirmation. Compare base, current and proposed versions, preserve unrelated changes and require new confirmation for a changed plan. Return a conflict with safe metadata and retain the draft. No silent overwrite or automatic merge of competing edits.

- Local development uses an opted-in, loopback-only checkout. Validate real paths, worktree identity, HEAD, index and target contents. Stage replacements in temporary files, journal recovery and restore only unchanged writer-owned outputs after interruption. Leave the Git index untouched. Show new untracked files in Studio's diff. Developers commit, push and pull through Git.

### Enforce trust at each boundary

Check grants on preview, confirmation, branch updates, review, publish, inspection and rollback. Partition temporary workspaces, caches, audit and request keys by tenant and binding. Recheck provider grants on every mutation. Use short-lived server credentials scoped to the authorized installation. A missing capability disables the operation. Validate webhook authenticity, deduplicate deliveries and fetch authoritative provider state independently.

Allow only declared public fields and vetted source paths. Resolve secret references at execution. Exclude environment files, credential-bearing URLs, generated artifacts, runtime data, symlinks and submodule escapes. Inspect content before persistence, remote submission or rendering. Block suspected secrets and unsupported content without recording values. Suppress request bodies, raw Git errors, patches and build logs in telemetry. Audit actor, action, scope, object IDs, policy decision, timestamp and outcome. Content scanning cannot prove arbitrary text is safe, so require trusted source authors and review alongside path and type restrictions.

## Risks / Trade-offs

Write conflicts or interrupted file replacement can lose work. Test recovery with unrelated staged, unstaged and untracked changes.

## Migration Plan

Disable the local writer to return to read-only discovery. Preserve the draft and leave Git operations to the developer.
