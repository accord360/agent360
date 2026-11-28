# component-configuration Specification

## Purpose

Give application and integration authors one typed declaration for startup
settings, discovery, validation and safe environment templates.

## Requirements

### Requirement: Component-owned setting declarations

The SDK SHALL let application components and adapters declare typed startup
settings before constructing instances. A declaration SHALL identify its owner,
stable effective environment name, description, type, sensitivity, and any
applicable default or mode-dependent requirement. The launcher SHALL aggregate
the declarations from category exports and enabled adapters. It SHALL reject
collisions between declarations, including aliases and names produced by
normalization.

#### Scenario: Discover newly registered settings

- **WHEN** an application adds a component with a declared startup setting
- **THEN** discovery identifies its effective name, owner and activation rule without opening a store or contacting an external service

#### Scenario: Detect a conflicting alias

- **WHEN** two declarations resolve to the same variable name
- **THEN** configuration fails with a diagnostic that identifies both owners and the effective name

### Requirement: Resolve and inject typed settings

The launcher SHALL resolve settings from explicit supported overrides, a supplied
read-only environment source and declared safe defaults in that precedence
order. It SHALL validate selectors and applicable fields together, collect
independent configuration errors, and inject the resolved settings into
component factories and adapters. It SHALL leave process environment values
unchanged and exclude raw secret values from diagnostics and debug output.

#### Scenario: Collect startup errors

- **WHEN** a valid launch mode activates fields with missing or invalid values in multiple components
- **THEN** the launcher reports the affected owners and names together before opening stores, listeners or external connections

#### Scenario: Resolve settings for the selected mode

- **WHEN** an embedding host supplies a typed override and a test environment map
- **THEN** the override takes precedence, remaining active settings use the map or safe defaults, and unrelated mode fields do not block construction

### Requirement: Render an environment template from declarations

The launcher SHALL render a deterministic environment template from the
same declarations used at startup. The template SHALL document supported
conditional settings, use blank entries for secrets, and use only safe
defaults or placeholders. It SHALL be available without resolving live
credentials. An explicit update SHALL target `.env.example` and preserve
handwritten content outside its generated block.

#### Scenario: Generate a template with live values present

- **WHEN** the launcher generates or updates a template on a host with live secrets configured
- **THEN** the output contains declared names and guidance with blank secret entries, and the actual environment file remains untouched
