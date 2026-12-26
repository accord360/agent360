# Tasks

## 1. Catalog and typed processing

- [ ] 1.1 Build explicit constructor metadata and examples for all five authoring categories. Check empty import, single selection, collisions and missing dependencies.
- [ ] 1.3 Add opt-in Connected App and MCP server definitions for Calendar and Scheduling through the public extension API. Check separate selection, compatible custom dependency, missing refs, ID collisions, unsupported permissions and no hosting, network, automatic activation or grants.
- [ ] 1.2 Implement summary and extraction agents plus the fixed-schema function. Test an offline model, unsupported schema, malformed output, per-use limits and version pinning.

## 2. Effects and composition

- [ ] 2.1 Add recall and bounded workspace presets. Test permitted reads, traversal, unauthorized writes, isolation and fixture-only draft execution.
- [ ] 2.2 Add reply, group notification and digest composition. Verify sealed origins, audience checks, approval and idempotent delivery with an offline transport.
- [ ] 2.3 Document registration, required grants and removal. Run the same authorization and receipt contract tests for custom and built-in uses. Include a preset following shared retrieval and verify it cannot borrow the service credential or skip the user's resource restrictions.
