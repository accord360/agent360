# adapter-conformance Specification

## Purpose

Let applications select adapters by demonstrated operations and understand unsupported features before attempting work.

## Requirements

### Requirement: Operation-level capabilities
An adapter SHALL describe support by operation, version and constraints. Discovery SHALL distinguish declared support from tested support, preview, unavailable and unknown states without disclosing credentials.

#### Scenario: Chat-only provider
- **WHEN** an application requires embeddings from an adapter verified only for chat
- **THEN** the host returns an unsupported or unverified capability before sending any content

#### Scenario: Different integration roles
- **WHEN** storage has been tested for workflow checkpoints but not vector search
- **THEN** discovery reports checkpoint evidence without inferring vector search support

### Requirement: Reproducible evidence
Each verified capability SHALL identify an adapter version, test suite, execution environment and outcome. Offline fixtures SHALL remain distinguishable from live vendor tests.

#### Scenario: Version change
- **WHEN** a newer version has no applicable contract test result
- **THEN** the historical result remains attributable to the old version and the newer claim is unverified
