# Tasks

## 1. Catalog and typed processing

- [x] 1.1 Build explicit constructor metadata and examples for all five authoring categories. Check empty import, single selection, collisions and missing dependencies.
- [x] 1.2 Implement summary and extraction agents plus the fixed-schema function. Test an offline model, unsupported schema, malformed output, per-use limits and version pinning.
- [x] 1.3 Add opt-in Connected App and MCP server definitions for Calendar and Scheduling through the public extension API. Check separate selection, compatible custom dependency, missing refs, ID collisions, unsupported permissions and no hosting, network, automatic activation or grants.

## 2. Effects and composition

- [x] 2.1 Add recall and bounded workspace presets. Test permitted reads, traversal, unauthorized writes, isolation and fixture-only draft execution.
- [x] 2.2 Add reply, group notification and digest composition. Verify sealed origins, audience checks, approval and idempotent delivery with an offline transport.
- [x] 2.3 Document registration, required grants and removal. Run the same authorization and receipt contract tests for custom and built-in uses. Include a preset following shared retrieval and verify it cannot borrow the service credential or skip the user's resource restrictions.

- [x] 2.4 Select Reply in GTM project.rs apart from local definitions. Bind both flows to the registered handle. Prove provenance, where-used, authorized execution, missing dependency rejection and no implicit installation or grants. Document the end-to-end example.
- [x] 2.5 Provide an explicit Slack Message preset and demonstrate reuse by two authorized routes with no listener, grant or route on registration alone.
