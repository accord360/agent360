# Spec Delta

## ADDED Requirements

### Requirement: Typed run state (G1)
A workflow SHALL validate initial state and updates against a pinned schema, restrict each step to declared fields and persist successful updates with their step outcome.

#### Scenario: Child resumes with restricted state
- **WHEN** a child resumes after restart with permission to read region and write score
- **THEN** it sees the committed region, cannot read hidden fields and returns its validated score once to the parent

#### Scenario: Conflicting parallel updates
- **WHEN** two branches write the same field without an explicit ordered reducer
- **THEN** admission rejects the conflict before either starts

#### Scenario: Invalid update
- **WHEN** a step supplies a value outside the state schema
- **THEN** the previous state revision remains readable and no successful step output is committed

#### Scenario: Replace and patch state
- **WHEN** a step replaces its declared writable fields then patches a single value before suspension
- **THEN** the merged state validates, reads include the update and unrelated fields survive restart

### Requirement: All matching routes (G4)
An opt-in routing operation SHALL record all matching paths against one input and return results keyed by selected step in declaration order. Existing Conditional and Switch behavior SHALL remain unchanged.

#### Scenario: Overlapping predicates
- **WHEN** two predicates match and a restart follows the second branch finishing first
- **THEN** the join reuses its output, waits for the first and excludes unselected branches

#### Scenario: Empty selection
- **WHEN** no predicate matches
- **THEN** the operation returns an empty map without executing a branch

#### Scenario: Labeled bounded control paths
- **WHEN** a labeled mapper consumes a prior result in a nested post-test loop and bounded list
- **THEN** stable IDs and index paths survive replay, an exhausted limit fails the loop and no strict join emits partial success

### Requirement: Reviewed data definitions (G8)
Authorized authors SHALL be able to validate and publish versioned data-only workflows using registered, permitted dependencies without rebuilding the host.

#### Scenario: Replace a nested definition
- **WHEN** a reviewed replacement is published and the server reopens
- **THEN** new runs resolve the replacement while suspended runs retain their original definition

#### Scenario: Reject an unsafe batch
- **WHEN** a batch refers to an unavailable component, a dependency cycle, incompatible schemas or executable source
- **THEN** no part of the batch is activated and the previous version stays available

#### Scenario: Independent definition permissions
- **WHEN** a caller with execution rights alone submits a replacement or retrieves private definitions
- **THEN** access is denied while an authorized reviewer can publish a reverse-ordered bundle
