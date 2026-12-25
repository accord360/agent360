# Tasks

## 1. Bind one development checkout

- [ ] 1.1 Define linked and unlinked project contracts, scoped repository bindings and capability discovery. Test duplicate bindings, invalid roots and existing unlinked clients. Require Git binding for new Studio-managed projects. Standardize SDK scaffolding and validation on `src/agent360_src/` with an explicit migration or mapping for existing layouts.
- [ ] 1.2 Add scoped draft bases, review state and content-free audit records. Test upgrades against populated PostgreSQL and verify no history or active generation changes.
- [ ] 1.3 Document source, review and deployment grants in docs/STUDIO.md. Test the grant matrix with prompt editors, code authors, reviewers, operators and a second tenant.
- [ ] 1.4 Expose linked status, scope, source revision, build identity, deployed release and writer capabilities through authenticated discovery. Exercise existing read-only Compose, unlinked publication and local development without a persistent catalog. Keep repository, project path, source branch, target, base commit, selected file and deployed version visible in the tree, editors and review. Test same-named agents across projects, detached HEAD and missing source identity. Use supplied project identities for this fixture. Workspace selection ships separately.

## 2. Review and apply a local change

- [ ] 2.1 Validate approved paths, owners and content before capture. Use sentinel tests for environment files, credentials, links, submodules and runtime payloads across previews, logs, persisted data and audit.
- [ ] 2.2 Add Studio draft, comparison, conflict and explicit local apply states. Verify saving alone changes no files and that a stale plan retains the draft. Compare visual and Source edits file by file, including mapped files outside the component root. Separate staged, unstaged and untracked work from proposed changes. Reject stale confirmation after a project or branch switch.
- [ ] 2.3 Protect local writes with base, index and file checks plus recovery for interrupted multi-file updates. Test staged changes, untracked files, concurrent edits and unchanged HEAD.
- [ ] 2.4 Provide an opt-in local Compose writer isolated from the production bundle and public endpoints. Verify explicit project selection, loopback authentication, default denial and continued read-only discovery without that writer.

## 3. Prove the first round trip

- [ ] 3.1 Document the local Git review and manual commit workflow. Exercise the guide in a disposable checkout and verify production bundles exclude the development writer.
- [ ] 3.2 Prove the first milestone in the GTM checkout. Edit the mapped prompt in Studio, inspect the exact unstaged Git diff, rebuild and refresh. Then edit from Git and verify Studio refreshes, detects stale drafts and preserves unrelated work.
