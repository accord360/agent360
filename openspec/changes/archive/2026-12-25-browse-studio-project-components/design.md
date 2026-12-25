# Project component browser

## Context

Studio loads a paged catalog from the authorized harness and filters bindings
and surfaces from ordinary editor navigation. A project-owned source map
already connects catalog keys to files validated by GTM tests.

## Goals / Non-Goals

Show project components in one place and preserve the existing editors.
Keep source text, credentials, absolute paths and mutations out of this view.

## Decisions

- Use a real /components route with typed search, shared session and breadcrumbs.
- Intersect the local project's trusted manifest with current permitted keys
  before filtering the editor list. Pass relative component locations only.
- Read only the manifest in Compose. Validate its project and syntax separately
  from the stricter development source editor, which also checks physical files.
- Include inline workflow steps and collect shared named definitions by version.
  Show the owning agents of each permitted surface and link their Surfaces tabs.

## Risks / Trade-offs

The catalog and manifest can disagree across releases. Omit unregistered keys,
show unavailable or empty states and retain the normal libraries. The manifest
is deployment metadata, not permission to read files. Use no filesystem scan.
