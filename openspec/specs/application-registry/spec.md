# application-registry Specification

## Purpose

Let developers build one application from named executable components and expose
its invocations and shared run records through library and adapter entry points.

## Requirements

### Requirement: Named executable registration
The application root SHALL register default agents and custom executors in one
key namespace, support exact keyed lookup, and list keys and component kinds in
lexicographic key order.

#### Scenario: Mixed registrations
- **WHEN** an application registers a default agent and an independent executor
- **THEN** both are discoverable by key and the listing identifies their kinds in stable key order

#### Scenario: Invalid registration
- **WHEN** a caller registers an existing key or an empty or whitespace-only key
- **THEN** registration returns an error without changing the existing registry

### Requirement: Direct and recorded invocation
The application root SHALL offer direct invocation without recording and tracked
invocation through the existing runtime using one shared run store.

#### Scenario: Equivalent execution
- **WHEN** the same deterministic component is invoked directly and in a tracked run
- **THEN** its outputs agree and only tracked invocation creates lifecycle records

#### Scenario: Shared state across components
- **WHEN** tracked runs invoke different named components
- **THEN** the same application can retrieve both records with queued, running and terminal events

#### Scenario: Duplicate run identifier
- **WHEN** another component is dispatched with an existing run identifier
- **THEN** creation fails before its executor is invoked

#### Scenario: Executor failure
- **WHEN** a tracked executor returns an error
- **THEN** the returned and stored run records have failed status and the error

#### Scenario: Missing component
- **WHEN** lookup or invocation requests an unregistered key
- **THEN** it returns an error and tracked invocation creates no run record

### Requirement: Shared application adapters
CLI and transport-neutral server entry points SHALL use the same application
root API rather than define separate component inventories or run stores.

#### Scenario: Server facade dispatch and inspection
- **WHEN** a server facade wraps an application and invokes a registered component
- **THEN** facade listing matches application listing and either surface can read the resulting run record

#### Scenario: CLI compatibility
- **WHEN** the existing CLI demo receives a message
- **THEN** it invokes a registered default agent and emits the existing echo output and serialized run snapshot format

#### Scenario: Runnable GTM agents application
- **WHEN** a developer runs the gtm-agents example app without credentials
- **THEN** it lists a named GTM agent and custom executor and demonstrates direct invocation and tracked runs through one application root using an offline qualification fixture

### Requirement: Scoped discovery
The system SHALL expose versioned descriptors only for authorized keys.

#### Scenario: A principal lists a registry containing a hidden agent
- **WHEN** a principal lists a registry containing a hidden agent
- **THEN** only visible descriptors appear and hidden lookup matches an unknown key
