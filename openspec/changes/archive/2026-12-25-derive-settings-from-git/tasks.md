# Tasks

## 1. Derive an immutable candidate

- [x] 1.1 Add immutable release, configuration and activation records. Verify full object IDs, scoped uniqueness, backward-compatible reads and absence of resolved secrets. Define the activation record format here. Leave pointer mutation to the run identity change.
- [x] 1.2 Build a scoped immutable component index on the existing version, edge and snapshot stores. Verify completeness, schema compatibility, authorization before search, unchanged revisions, retired components, duplicate ingestion, interrupted imports and digest mismatches.
- [x] 1.3 Resolve typed portable fields from a reviewed manifest with one owner per field. Test missing required fields, removal of an override, duplicate owners, unchanged imports and invalid values. Check that secret rotation leaves the portable digest unchanged.

## 2. Verify visibility and reconstruction

- [x] 2.1 Show authorized draft, source, candidate, active and run-pinned values separately in Studio. Verify a draft, Git merge, candidate import and application restart cannot publish the new settings. Deny direct catalog mutation and restore as a source proposal for a linked project.
- [x] 2.2 Exercise the four-to-eight call-limit fixture with two snapshot selections and a rollback. Assert previous runs retain their revisions, settings vary independently per environment, and revoking access still takes effect. Use a test selector before the production activation integration.
- [x] 2.3 Rebuild a lost derived index from a verified manifest and compare with a clean deployment. Document and test separate restoration of runtime stores, grants, drafts and audit. Reject unavailable or corrupted evidence without erasing the last verified state.

## 3. Compare authored definitions and placements

- [x] 3.1 Import two GTM builds differing in a workflow approval edge and a module location. Rebuild the index and compare identities, release-specific files, step reuse, authorization-filtered totals and historical queries.
- [x] 3.2 Index GTM table and policy revisions and compare public digests across operational writes, report generation and reconstruction. Verify neither business data nor artifact contents appear in the catalog.
