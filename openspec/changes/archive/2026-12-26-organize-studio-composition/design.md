# Design

## Context

`apps/studio-web/src/components/Studio.tsx` still links Project → Advanced. `CatalogPage.tsx`, `Collection.tsx`, `project/ProjectBrowser.tsx`, `source/LocalEditor.tsx` and `agents/Playground.tsx` provide existing surfaces. Retain the merged Playground navigation guarantees and consume changes 1–6 through typed server functions.

## Goals / Non-Goals

**Goals** — Help someone answer what to reuse, where it is used, which account will be used and why a run is blocked. Preserve existing capabilities, isolated testing and review paths.

**Non-goals** — No browser credential exchange, generic inventory as a primary destination, automatic deployment or claim of measured parity before walkthroughs.

## Decisions

### Keep creation and operation central

Keep Dashboard, Agents, Workflows, Tools and Runs & traces prominent. Add MCP Servers as a peer of Agents, Workflows and Tools. Place search, purpose, compatibility and Where used in those collections without a Registry destination. Include a contextual picker in the relevant editor. Prefer useful empty examples over a cloud of internal categories. Use Project Settings for Connected Apps, Git, deployments and an on-demand Diagnostic catalog. Preserve existing authorized source, review, rollback and mapping details there.

### Separate definition and placement

A selected definition shows contract, effects, requirements and authorized usages. Choosing Use in… opens a placement editor with target, alias, description, field mapping, requested agent format, result schema, policy and a before/after impact preview. Clearly distinguish Edit shared definition from Edit this use. Use the existing source or review path for linked projects and indicate running versus proposed versions. Keep unsupported changes read-only with an explanation. Do not silently test published bindings as a draft.

### Give each trigger an Access view

Show the trigger, mode and effective subject policy above the access view. Group requirements by app and MCP server with scope, status, reason and drill-down path. System roots require exact choices. Only System paths offer Inherit parent, Use root and Choose system connection. Show resolved labels and affected paths before saving. Switching modes requires explicit reconciliation. Revalidate permissions and revision on the server.

For User, label each requirement Personal by default. Never offer a runtime account picker. Only authorized developers in the reviewed editor can designate a specific approved shared service for a single operation, dependency and resource set. Show the personal Calendar and shared company lookup side by side. Explain that the initiating user's rights still apply. Show separate server and downstream decisions. An operator sees private Connect pending for a personal grant, or an administrator repair reason for invalid shared access. Keep run provenance visible to authorized reviewers without raw account IDs, credentials or copied authorization links.

### Separate registration from readiness

Project Settings distinguishes registered app or server, configuration, and usable grant. Display custom and built-in definitions using the same typed projections. Show an unprovisioned system setup separately from a valid, expired or revoked connection. A single user setup can serve many users without listing other people's accounts. Show permitted scope and configuration changes that invalidate access. Determine ownership from the configuration family, never by guessing from the authentication method.

### Keep authorized links and test boundaries

Use typed routes, redirects and URL search state in `src/navigation.ts` and the Studio routes. Preserve permitted legacy selections, tabs, history, filters and direct links. Fetch only scoped gateway projections from `src/api/gateway.server.ts`. Separate view, use, assign, review, deploy and live permissions. Clear caches on scope change. Keep private Connect actions at the origin. Preserve the Playground's isolated state, mock effects and separate live consent.

### Measure task completion

Benchmark [Mastra Studio](https://mastra.ai/docs/studio/overview) using a pinned fixture and the same synthetic tasks where supported. Record versions, viewport, theme, screenshots, elapsed time, clicks, errors, keyboard results and a 0 blocked / 1 assisted / 2 independent score per task. Compare discovery, reuse, locating usages and diagnosing access. Score Agent360-specific paths separately, recording unavailable reference tasks honestly. Require independent completion of Agent360 tasks, no technical clutter on primary screens and zero unauthorized actions. Link evidence from the Studio acceptance guide before claiming parity.

### Reusable trigger presets

Show reusable event presets within channel wiring. Show each authorized route in Where used and open its settings under Workflows. Keep technical registrations under Project Settings.

## Risks / Trade-offs

- Reducing navigation can hide features → verify legacy bookmarks, keyboard shortcuts, search and Back/Forward.
- Large graphs obscure a missing account → summarize by service, paginate authorized paths and preserve distinct overrides.
- Narrow screens can hide actions → use a single-column drawer with focus return, sticky action and status text in both themes.

## Migration Plan

Introduce scoped reads before enabling changes. Redirect old Advanced and Components entries to the authorized diagnostic destination. Keep older hosts readable while disabling unsupported mutations. On rollback retain saved definitions and policy and refuse writes lacking required identity or path checks.
