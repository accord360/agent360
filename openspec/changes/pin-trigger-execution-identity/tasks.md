# Tasks

## 1. Trigger policy

- [ ] 1.1 Add the mutually exclusive SDK and trigger policy, activation checks and a migration report. Test two triggers targeting one workflow, unsigned callers, forged subject fields and missing policies.
- [ ] 1.2 Add scoped multi-account metadata and explicit audited system selection per trigger and required service. Verify duplicate, revoked, foreign and incomplete choices on save and activation.
- [ ] 1.3 Migrate the four scoped tables after change 4. Exercise exclusive app/server targets, composite foreign keys, cross-tenant rejection, repeated and interrupted upgrades on populated SQLite and PostgreSQL and compatibility with in-memory fixtures.
- [ ] 1.4 Test many Salesforce users per config, database-enforced single system connection, simultaneous provisioning, same-row rotation, distinct configs for alternate accounts, config edits, revocation and secret isolation.

## 2. Durable execution

- [ ] 2.1 Store root pins and logical account selections with admission and deduplication. Test concurrent duplicate events and durable recovery in SQLite and PostgreSQL.
- [ ] 2.2 Propagate authority and narrowed leases across nested agents, MCP, skills, fan-out, approvals and retries. Simulate changed defaults, same-account rotation and revocation without credential disclosure.
- [ ] 2.3 Compile immutable per-path maps including server and downstream apps. Verify parent B, root A, sibling A and independent server choices across nested calls, retries, approval and restart.
- [ ] 2.4 Exercise SDK, API, activation and runtime denials for arbitrary user choices, unapproved shared connections, user credentials in System, missing assignment rights, scope expansion, missing paths and revoked B without fallback.
- [ ] 2.5 Implement reviewed shared operation policies and redacted provenance. Verify path pins, independent MCP needs, resource enforcement before calls and cached results, permission revocation during approval and safe retries.

## 3. Operational proof

- [ ] 3.1 Run the scheduled directory, authenticated MCP server, Calendar and mail digest with two synthetic recipients and a separate Slack run. Assert exact account use, no cross-run access or fallback and no real sends.
- [ ] 3.2 Document connection ownership, slot migration and rollback. Regression-test existing surface dispatch and the unavailable user-connection path.
- [ ] 3.3 Demonstrate personal Calendar plus a shared company knowledge lookup. Test denied documents, revoked grants, siblings, nested calls and missing personal access with no automatic account switch. Document the seven-table relationship diagram and upgrade procedure.
