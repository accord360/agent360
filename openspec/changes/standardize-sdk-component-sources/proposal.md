# SDK component sources

## Why

GTM has a component tree, yet some portable settings and triggers still live in host wiring. A developer needs every project-owned behavior to have a reviewable source.

## What Changes

- Move portable GTM definitions under the SDK component root and validate ownership against a build manifest.
- Generate typed edits for existing and new components, including all files and registrations affected by a shared change.

## Capabilities

### New Capabilities

- `sdk-component-sources` — Every GTM project-owned definition resolves to source. Visual and developer editors agree on the files to review.

### Modified Capabilities

None. Existing behavior remains available to unlinked applications.

## Impact

SDK registration, GTM layout, source bindings, Studio component discovery and typed writers.

**Depends on** — [Local Studio edits](../archive/2026-12-25-edit-studio-projects-locally/proposal.md)
