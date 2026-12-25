# Tasks

## 1. Map the SDK and migrate GTM

- [ ] 1.1 Inventory SDK registrations, existing catalog descriptors and project bindings. Define a versioned public manifest with stable component keys, owners, typed settings, dependencies, approved source references and digests. Verify deterministic output for shared definitions and explicit read-only reasons for unsupported writers. Reconcile all GTM registrations against the component tree, including inline and shared components, project-owned declarations and system-managed references.
- [ ] 1.2 Extend project mappings for shared files and typed changes. Verify deterministic diffs for GTM Markdown, JSON, Rust handlers and workflow definitions against a clean checkout. Migrate GTM defaults, portable model policy, webhook, schedules, bindings and test inputs into the component tree. Update includes, module wiring, source map, defaults writer, fixtures and layout documentation together.

## 2. Edit project-owned components

- [ ] 2.1 Route agent versions, tool assignments, surface settings, triggers, skill resources and sandbox policies through declared writers where supported. Exercise portable settings, missing writers and authorization across all affected owners. Replace the fixed five-folder test and Studio kind filter with registry-based coverage checks. Test authorized review of each GTM project kind, a new resource kind, and denial for unowned or inaccessible files.
- [ ] 2.2 Convert supported Create new, rename and retirement actions into reviewed source, registration and mapping diffs. Test browser draft import, unresolved references, new untracked files, interrupted edits and blocked operations with no database fallback.
