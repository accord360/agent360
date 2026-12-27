## Context
The example registers historical workflow graphs and release-specific recovery paths alongside v5. The local stack contains persistent identity and execution state.

## Goals and non-goals
Expose only current GTM definitions to Studio and preserve v5 restart behavior. Leave shared SDK migration APIs and stored data intact.

## Decisions
Remove the example recovery hook and regenerate Studio bindings. Exercise pending reviews, recorded assessments and delivery retries using isolated stores and synthetic transports. Keep the v5 release identifiers unchanged.

## Risks and migration
A retired checkpoint cannot resume under v5. Before rollout verify the existing volume, cluster identity, scoped human Slack link and outstanding work. Stop if storage is missing, identity differs or retired work remains. Never substitute a fresh database. With a verified backup and prior images available, replace only the affected services with a single harness. Recheck identity, health and Studio access. Roll back to the prior images on the same volumes if verification fails.
