# Spec Delta

## ADDED Requirements

### Requirement: Host the same project with explicit capabilities
The SDK SHALL support a default server and optional supplied host over the same verified project, typed server policy and route contracts. Before serving, each host SHALL reject unsupported required capabilities, invalid limits or origins, conflicting routes, insecure exposure and missing identity policy. Custom endpoints SHALL be protected by default and unable to shadow reserved operations.

#### Scenario: Exercise equivalent hosts
- **WHEN** a project exposes a protected typed custom operation alongside standard chat, streaming and run endpoints on both hosts
- **THEN** both apply equivalent authorization, request and response validation, size limits, routing, cancellation, diagnostics and safe error behavior
- **AND** neither the public listener nor a custom route exposes private Studio administration, including when a Studio login succeeds

#### Scenario: Fail closed when mounting
- **WHEN** a host lacks a required hook, trust boundary, streaming or cancellation capability, declares an invalid policy or mounts a conflicting method and path after prefix normalization
- **THEN** initialization identifies the problem before exposing partial routes or starting background jobs and never silently disables protection

### Requirement: Isolate middleware and verified request context
The SDK SHALL allow ordered before and after processing and early rejection for standard and custom routes. Only the trusted verifier SHALL establish identity. Request extensions SHALL be bounded, validated and isolated from credentials, grants, run identity and other requests. Completion hooks SHALL run exactly once for entered layers on every terminal outcome.

#### Scenario: Short circuit and unwind
- **WHEN** two ordered layers enter a request and the inner one rejects it
- **THEN** downstream handlers and effects never run, entered layers finish in reverse order and one safe outcome is observed
- **AND** normal completion, handler error, timeout, stream cancellation and disconnect also finish once without rewriting a committed response

#### Scenario: Resist untrusted context
- **WHEN** simultaneous users send conflicting project, role, subject or trace assertions through headers, body, Studio test fields or custom middleware
- **THEN** only validated nonprivileged request values reach that request, forged authority fails and neither actor nor grants leak into the other request or a subsequent retry
- **AND** nested operations retain the authorized principal, pinned project, limits and lineage and Slack verification remains bound to the original request bytes
