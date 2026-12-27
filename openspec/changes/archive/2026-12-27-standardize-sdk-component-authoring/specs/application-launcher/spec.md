# Spec Delta

## ADDED Requirements

### Requirement: Launch one declared project without repeated assembly
The public SDK SHALL allow a developer to start a declared project with one entry point. The default path SHALL require no application assembly module, duplicate module list, manual environment registration, command parsing or transport setup. Generated discovery SHALL never implicitly select files, grant rights or activate live integrations.

#### Scenario: Launch a new project from the public starter
- **WHEN** a developer selects a local agent and its dependencies and starts the default server through the documented entry point
- **THEN** it serves the intended project locally under trusted access policy without provider or Slack credentials and without live sends, jobs or provisioning
- **AND** an additional file in the tree confers no registration, loading, permissions or listener

#### Scenario: Verify a selected workspace and build
- **WHEN** an operator lists projects, selects a project or generates, checks or inspects source evidence using the standard commands
- **THEN** selection and review retain their current root, workspace, revision and digest checks without starting an API, opening live stores or requiring production secrets
- **AND** an ambiguous target, unauthorized root, missing required proof or stale release binding stops the affected operation before it writes or serves anything

#### Scenario: Resolve a live deployment explicitly
- **WHEN** the operator chooses configured storage, model, Studio, channel or reporting modes
- **THEN** component declarations supply typed requirements and the deployment supplies trusted values and secret references, with missing or conflicting inputs rejected before readiness
- **AND** the same launch path preserves fixture, supplied, SQLite and PostgreSQL roles, conditional report resources and independent signed Slack modes without a second project build or a silent fallback

#### Scenario: Reopen the GTM application
- **WHEN** a compatible previous deployment restarts with a pending approval and delivery evidence
- **THEN** the selected project and authorized durable bindings restore the pinned versions and receipts without dispatching new work at boot
- **AND** CLI, default API and supported custom host agree on allowed operations and unresolved state blocks unsafe activation
