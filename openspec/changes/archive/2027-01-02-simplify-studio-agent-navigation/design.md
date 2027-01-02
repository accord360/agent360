# Design

## Context

The worktree implements the pending improve-studio-agent-interface change. Its grouped navigation requirement is absent from the canonical studio-configuration spec. Add distinct requirements here. At future synchronization reconcile the earlier grouping requirement in favor of this change, keeping its other guarantees. Leave that change untouched now.

## Goals / Non-Goals

Use the same flat navigation on agent details and Playground. Keep developer review reachable without a primary Source destination. Preserve user drafts, access checks and lifecycle actions. No new API, repository grants, deployment operations or changes to other libraries.

## Decisions

- Use navigation.ts detailTabs for order and eligibility. AgentNavigation renders registry buttons with aria-current and a native select with identical ungrouped choices. Switch by available container width, hiding the unused control. Use weight and an underline plus a separate focus outline. Keep References as the route behind Where used.
- Treat old agent Source requests as Settings, preserving component and search context without opening files. Retain bookmark migration, chat/test aliases and direct Playground access explanations. Route intentional developer actions through the router to a review state within Settings. Clear it on destination changes. Keep a return control and mount only one local editor at a time so the existing blocker covers leaving review.
- CatalogPage keeps the visual prompt LocalEditor in Instructions and regular draft controls where applicable. For GTM the prompt owner maps to gtm.md while agent/gtm maps to gtm.rs. Derive developer choices from authorized checkout.paths for the selected agent and existing related owners, excluding the prompt. Do not infer mappings from names or catalog descriptors. Reuse Repository and SourcePicker, including local review and blocked reasons. Preserve existing contextual component links.
- Gateway checkout depends on linked local catalog access. Writer roles filter paths independently of structured settings grants. A visible path can be read-only. Keep LocalEditor write checks, identity, revision and branch protections. For unlinked development use the separate source_sync capability and existing Source component on demand. Neither a URL nor edit permission grants file access. Preserve generation checks, explicit review and save, rebuild and deployment boundaries.

## Risks / Trade-offs

- Compact mode hides destinations until opened. Show the current label and test keyboard selection, zoom and focus in both themes.
- Old links lose direct file selection. Land safely on Settings with the appropriate review entry or access guidance. Test denied, prompt-only and mapped sessions including dirty navigation.
- Roll back the web bundle if needed. No schema migration or project changes are involved.
