# Tasks

## 1. Public contracts and registration

- [x] 1.1 Define versioned SDK builders, typed configuration and validation for the four graph controls. Compile a standalone SDK example without custom control handlers.
- [x] 1.2 Expose distinct built-in definitions, configuration schemas and authorized usage through discovery. Test collisions, reserved identities, scoped access and compatibility with existing messaging definitions.

## 2. Execution and recovery

- [x] 2.1 Implement Conditional using durable routes. Test If precedence, ordered Else If, short-circuiting, Else, invalid predicates and missing targets.
- [x] 2.2 Implement typed Switch cases and mandatory Default. Test exact matches, unmatched values, duplicates, invalid types and selector failures.
- [x] 2.3 Implement bounded Iterator over lists with isolated item paths. Verify equal items, empty input, concurrency and size limits, input-order results and terminal failure.
- [x] 2.4 Implement Collect on the existing parallel barrier. Test reordered completion, step-name keys, ambiguous joins, duplicate IDs and preservation of legacy branch-label joins.
- [x] 2.5 Exercise pending approvals, safe retry followed by success, exhausted branch retries, cancellation and deadlines. Assert no partial Collect result and zero downstream delivery attempts on failure.
- [x] 2.6 Reopen persisted runs across releases. Verify recorded choices, completed siblings, item checkpoints, current authorization and deduplicated effects.

## 3. Studio

- [x] 3.1 Add native Built-in catalog and detail views with usage, scoped permissions, keyboard search, list and grid coverage.
- [x] 3.2 Implement placement editors, ordered condition rows, case validation, iteration bounds and join key previews. Test accessible reordering, invalid configuration and versioned save and reopen.
- [x] 3.3 Show selected graph edges, item progress, pending retries and failed branch diagnostics with restricted data hidden. Verify desktop, narrow layouts and keyboard navigation.

## 4. Examples and acceptance

- [x] 4.1 Document executable SDK and Studio examples for support routing, onboarding, lead enrichment and a parallel Sales digest with a downstream delivery spy.
- [x] 4.2 Run locked Rust checks, Studio tests and production build, legacy replay fixtures, offline end-to-end acceptance and strict OpenSpec validation.
