# agent360-cli Specification

## Purpose

Give developers one Agent360 command for project discovery, source operations and running a project-specific Studio stack.

## Requirements

### Requirement: One Agent360 executable
The `agent360-cli` package SHALL install one executable named `agent360`. Its help SHALL expose `projects`, `sources` and `studio`. Existing project and source commands SHALL preserve their arguments, output formats, authorization checks and exit behavior.

#### Scenario: Upgrade an existing script
- **WHEN** a developer invokes `agent360 projects list`, `agent360 projects show --project ID` or an existing `agent360 sources` operation with the same host grants
- **THEN** the results match the previous executable without requiring Studio, Docker or a new login

#### Scenario: Discover Studio
- **WHEN** a developer runs `agent360 studio --help`
- **THEN** help describes `setup`, `start`, `status` and `doctor` with standalone, GTM and multi-project examples

### Requirement: Separate source and output locations
`agent360 studio setup` SHALL accept an optional `--monorepo-root DIR`, a destination `--path DIR` and repeatable `--project ID` selectors. It SHALL resolve relative input paths from the invocation directory, default to the current project's root or enclosing workspace, and default output to `.agent360/studio/` beneath that root. Setup SHALL generate files without starting Docker services.

#### Scenario: Run from the example repository root
- **WHEN** a developer runs `agent360 studio setup` from the Agent360 checkout
- **THEN** it prints the selected `gtm-agents` project, generated Compose path, necessary configuration names and the next command `agent360 studio start`
- **AND** the checked-in Compose files are untouched

#### Scenario: Generate outside the checkout
- **WHEN** a developer runs `agent360 studio setup --path "/tmp/team studio" --monorepo-root /src/team --project sales --project support` with valid inputs
- **THEN** the output goes under `/tmp/team studio`, the application roots resolve under `/src/team` and the CLI prints a runnable, quoted start command
- **AND** setup does not create a second configuration in the source tree

### Requirement: Reuse the saved setup
`studio start`, `studio status` and `studio doctor` SHALL accept the same `--path DIR` to locate an existing setup. Without it, they SHALL recognize the current setup directory or the inferred root's default setup. They SHALL reject a missing, invalid or ambiguous selection without silently creating another stack.

#### Scenario: Start from another directory
- **WHEN** the developer runs `agent360 studio start --path "/tmp/team studio"` elsewhere or runs `agent360 studio start` inside that setup directory
- **THEN** both invocations target the same saved source roots, Compose file, stack identity and default projects

#### Scenario: No setup
- **WHEN** `agent360 studio start` cannot resolve a setup
- **THEN** it exits nonzero with a suggested setup command and does not start any nearby Compose file

### Requirement: Safe diagnostics
`studio status` SHALL report the selected stack's actual services, project readiness and local addresses. `studio doctor` SHALL check configuration, paths, Docker Compose availability, port conflicts, required inputs and any configured harness or connector. Both SHALL support redacted human-readable and `--json` output without starting services or changing state.

#### Scenario: Diagnose a failed start
- **WHEN** a required service is unhealthy or a required secret is absent
- **THEN** diagnostics identify the affected project and service or missing variable by name and suggest a remedy without printing secret values, raw environment data or credentials
- **AND** the failed check yields a nonzero exit status
