# Design

## Context

ConnectProject already lists installations, repositories, revisions and projects. The open command takes a pinned target and project ID. The current picker first posts a manually entered source token to the Studio gateway. The standard Compose stack has no hosted connector and its local override only exposes the demo checkout.

## Goals / Non-Goals

**Goals**

Offer local and GitHub entry points before source sign-in. Keep secrets out of the user workflow. Use one GitHub folder link to find the same project as the manual picker, including nested roots and slash-containing branch names.

**Non-Goals**

Automatic organization-wide GitHub App installation, arbitrary disk browsing, cloning, other URL formats, write grants and runtime connections are outside this change.

## Decisions

1. Parse a bounded input locally. Require HTTPS on github.com and an owner/repository/tree path. Reject credentials, extra ports, queries, fragments, controls, dot segments and encoded separators before URL normalization. Decode path segments once. Never log, persist or fetch the pasted string.
2. Identify GitHub.com using trusted provider metadata. Expose a stable provider key if missing from the Studio contract. Display labels and repository names alone cannot establish provider identity. Auto-select a sole GitHub installation or ask the user to choose among approved installations.
3. Match the approved locator and compare complete branch segments against listed refs. When prefixes overlap, ask for the branch before discovery. Match the remaining directory exactly against returned project roots. Show explicit choices for duplicate roots. This avoids guessing a split or scanning every branch.
4. Use the server-established source session and existing pinned open command. Invalidate pending results on edits or session changes. Confirm the server-returned project identity and pinned target, rechecking authorization and revision on open. Preserve the existing selection until confirmation succeeds.
5. Use the shared Studio header beside the environment label. Reuse SourceInventory's approved locator, revision and project metadata. Show the repository name, branch and first 12 hash characters inline. Provide a keyboard-accessible details control for the full copyable hash and project directory. Keep details reachable at mobile widths.
6. Resolve authorized source status for the active project on load, switch and refresh. Clear obsolete data on disconnect, expiry or mismatched identity. For linked local projects use trusted checkout metadata even without a remote. Never infer Git identity from the environment label or browser path. Label the inspected revision as source and show verified deployment evidence separately when available.

## Connection and authorization

- **Entry point.** Start with both named actions and their availability. Return only setup guidance before authorization. Keep other approved provider pickers accessible through existing authorized sessions. Preserve the CLI and external connector protocol. The Studio browser must never need to submit a connector secret.
- **Open local repository.** A trusted local launcher or desktop host supplies a one-time, session-bound approval for the local user. For Compose, expose the local connector through private IPC and provide a host-approved launch or confirmation step. Keep the connector credential inside the trusted services. Loopback reachability or an application login alone grants no access. Resolve an opaque selection against approved checkout identities and project mappings. Show actionable setup guidance when the local integration is disabled. Opening a repository alone never enables the writer.
- **Connect with GitHub.** Use an operator-configured GitHub App and browser authorization. Bind each short-lived, single-use state value to the initiating browser session and tenant. Validate the callback against the configured return endpoint, exchange the code on the server and return to a clean Studio route. Resolve the GitHub user, intersect their repository access with installation permissions and host project grants, then offer folder lookup and manual selection. Ask the user to choose among multiple eligible installations. Explain how to request installation or repository access when none qualifies.
- **Session lifecycle.** Issue a short-lived opaque HttpOnly, SameSite session cookie with Secure on HTTPS. Scope grants to the authorized tenant, principal, provider and installation. Validate origin for browser actions, rotate sessions on successful account changes and recheck access on every source request. Keep credentials, callback codes and private paths out of logs, browser storage and project files. Discard stale responses. On logout, expiry or revocation, clear the affected session and source state. Retry through the original entry action. Preserve the previous valid selection on cancellation.
- **Rollout.** Document operator setup separately from developer onboarding. Local and GitHub support can be enabled independently. A missing integration must never trigger a manual secret prompt or a fallback to another provider.

## Risks / Trade-offs

Provider limits may hide a valid choice. Explain unavailable access and offer manual selection. A local-only installation cannot resolve hosted links. Document this explicitly and test without live credentials.
