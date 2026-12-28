# Tasks

## 1. Resolve GitHub project locations

- [x] 1.1 Verify the connector exposes a stable GitHub.com identity to Studio and carry it through the installation contract where needed.
- [x] 1.2 Add a bounded tree URL parser and unit tests for the GTM Agents example, malformed paths, credentials and unsupported hosts.
- [x] 1.3 Resolve authorized repositories, full branch names and exact project roots with explicit choices for ambiguity. Test overlapping refs, sibling roots and denied access.

## 2. Connect and verify

- [x] 2.1 Add the labeled field, lookup action, guidance and project preview to Hosted Git while preserving local and manual flows.
- [x] 2.2 Confirm through the pinned open command. Test stale responses, edits, expired grants and moved branches.
- [x] 2.3 Exercise the example link end to end with an offline GitHub fixture and compare the opened inventory to manual selection. Verify no direct URL fetch or source mutation.
- [x] 2.4 Update the Studio and source provider guides with prerequisites and the example. Run Studio type checking, Bun tests, applicable Rust checks and strict OpenSpec validation.

## 3. Keep Git details visible across Studio

- [x] 3.1 Bind authorized source metadata to the active Studio project, covering local checkouts without remotes and hosted sources. Clear stale state on session or project changes.
- [x] 3.2 Add the shared repository, branch and short commit display with accessible full hash copying, project directory, detached state and separate deployment evidence.
- [x] 3.3 Test Dashboard and Runs navigation, mobile and keyboard access, refresh, identity mismatch, expiry, runtime-only sessions and disconnect. Update the guide and rerun Studio tests, type checking and strict validation.

## 4. Connect without a source access token

- [x] 4.1 Replace the initial Studio token form with **Open local repository** and **Connect with GitHub**. Cover unavailable integrations, switching, cancellation and retry without manual credential entry. Preserve the separate runtime login and existing authorized provider pickers.
- [x] 4.2 Add server-managed source sessions with scoped authorization, origin checks, rotation, expiry, revocation and disconnect. Keep connector secrets off the browser and preserve CLI compatibility.
- [x] 4.3 Wire trusted local authorization and private Compose connector access. Select approved checkout identities and project roots without arbitrary paths, a Git remote, runtime login or implicit writer access.
- [x] 4.4 Implement GitHub App authorization, session-bound single-use callbacks and server-side credential handling. Restrict discovery to the intersection of user, installation and host grants.
- [x] 4.5 Integrate both flows with project switching, the existing folder-link preview, manual selection and shared Git header. Revalidate pinned revisions and discard stale requests on session changes.
- [x] 4.6 Exercise both entry points in browser and connector tests. Cover no remote, disabled hosts, missing installations, cancellation, forged or replayed callbacks, account changes, expired grants, late replies and credential redaction. Verify neither flow prompts for a token.
- [x] 4.7 Update onboarding and operator guides, including local Compose and GitHub App prerequisites. Rerun Studio, SDK and strict OpenSpec checks.
