# Spec Delta

## ADDED Requirements

### Requirement: Explain agent settings by stage
Studio SHALL identify build source, selected candidate and running settings in the current environment, explain their roles and mark visible additions, changes and removals against running values. It SHALL distinguish checkout and draft edits from build and running state.

#### Scenario: A candidate changes a limit
- **WHEN** the build source and running configuration specify four calls and a candidate specifies eight
- **THEN** the comparison identifies the candidate increase and explains that importing or drafting it leaves four configured for the running agent
- **AND** available revision identifiers distinguish the stages without implying an environment restriction

#### Scenario: A comparison is incomplete
- **WHEN** a candidate is unselected, unavailable or explicitly removes the agent
- **THEN** Studio distinguishes those states and only reports removal from authoritative evidence
- **AND** missing or restricted comparisons leave permitted running details usable without inferring differences or disclosing protected fields

### Requirement: Explain effective model call limits
Studio SHALL distinguish the configured call maximum from a reported effective limit and identify a binding environment ceiling alongside the setting.

#### Scenario: GTM Bot is capped
- **WHEN** GTM Bot has eight calls configured for the running build and the environment limits it to four
- **THEN** Studio shows eight configured, four effective and explains why the environment limits execution to four even if the configured value is saved again

#### Scenario: No override evidence
- **WHEN** only a configured value is available
- **THEN** Studio labels it as configured and makes no claim about an unreported ceiling or a historical run's limit

### Requirement: Group agent destinations consistently
Studio SHALL group available agent destinations under Configure (Settings, Instructions, Tools, Surfaces), Evaluate (Playground, Runs, Tests) and Govern (Versions, References, Source). It SHALL retain the same order, active destination and agent context across detail views while omitting empty groups and redundant shortcuts.

#### Scenario: Move through Playground
- **WHEN** a tester follows a direct Playground link from Agents, opens Tests and navigates back
- **THEN** the same agent navigation is reachable throughout, Playground is selected on return and the chat retains a single agent and Playground heading with no configuration controls
- **AND** refresh and browser history resolve existing authorized links on desktop and mobile

#### Scenario: Inspect Settings
- **WHEN** an operator opens Settings
- **THEN** Instructions, Tools and Surfaces each have one primary destination without a second row of equivalent links, and useful summaries remain available

### Requirement: Explain access for each agent action
Studio SHALL explain each visible unavailable action in context, distinguish missing grants from operational prerequisites and offer permitted next steps without revealing protected resources.

#### Scenario: Mixed grants
- **WHEN** an editor can preview changes but cannot publish or restore
- **THEN** Studio keeps preview available, names the missing permission beside each affected action and provides an authorized access path or guidance to ask an administrator for that permission

#### Scenario: Source owns the change
- **WHEN** a setting requires source review
- **THEN** Studio explains the review requirement and links to the permitted review destination when available, otherwise offering safe maintainer guidance
- **AND** a stale revision or unavailable test binding gets its own recovery guidance instead of a permission request

### Requirement: Describe assigned tools
Studio SHALL present each agent tool's identity, enabled state and available authorized purpose together without requiring an edit.

#### Scenario: Incomplete descriptions
- **WHEN** one tool has a registered description and another lacks a visible description
- **THEN** the first shows its description and the second shows a neutral unavailable label without guessing from the name or affecting assignment controls

### Requirement: Summarize and filter agent runs
Studio SHALL show concise agent run summaries using available status, source, time, duration and execution context, include permitted failure details and support filtering by recorded source before pagination.

#### Scenario: Filter across pages
- **WHEN** a viewer selects a source while on a later page with status, time and ID filters
- **THEN** the first page contains the newest authorized matches across the agent's full history with all filters applied
- **AND** clearing source preserves other filters and includes otherwise matching runs with unknown source

#### Scenario: Diagnose a failure
- **WHEN** a failed run has a permitted failed step or reason
- **THEN** the row identifies the failure and available context with a permitted path to inspection
- **AND** absent diagnostics leave the status visible with a neutral fallback and no invented reason or raw payload

### Requirement: Show agent test evidence and potential charges
Studio SHALL surface current case and suite outcomes, distinguish requested and confirmed tested versions and warn about possible provider charges and tool effects before live execution.

#### Scenario: Decide whether to run
- **WHEN** a tester prepares a case or suite
- **THEN** Studio identifies the published target, case count and potential cost before confirmation, omitting numerical estimates unless supported by reliable pricing and usage inputs
- **AND** declining confirmation executes nothing

#### Scenario: Review a partial suite
- **WHEN** a suite stops after passes, assertion failures and execution errors
- **THEN** Studio distinguishes each outcome and unrun cases in the summary and exposes case details
- **AND** each result identifies the confirmed tested version when recorded or labels the requested generation and states that execution version is unconfirmed
- **AND** a later publication never relabels previous results as tests of the new version

### Requirement: Compare agent versions before restore
Studio SHALL allow authorized readers to compare two visible versions independently of restore, identify recorded authors and publication times where available and summarize restore impact before confirmation.

#### Scenario: Compare as a reader
- **WHEN** a reader without publish rights selects two versions
- **THEN** Studio identifies both revisions and shows added, changed and removed visible values with direction, flags incomplete coverage and leaves unavailable attribution unknown
- **AND** comparison performs no write or restore

#### Scenario: Attribute a local publication
- **WHEN** a full-catalog reader views a version with one matching publication record
- **THEN** Studio shows its publication time and identifies the reader as publisher only for a verified match
- **AND** restricted history, draft activity and unrelated generations disclose no audit metadata

#### Scenario: Review the target environment
- **WHEN** an authorized publisher reviews an earlier complete version
- **THEN** Studio compares it against the current agent, including settings that would disappear, names the agent and environment and explains that publication appends a generation while preserving other agents and previous versions
- **AND** cancellation writes nothing and stale, incomplete, incompatible or unauthorized restores cannot publish

### Requirement: Make agent guidance readable
Studio SHALL render agent helper text, permission reasons, limit notes and result metadata at a proposed minimum of 0.875rem (14px at a 16px root) with at least 4.5:1 text contrast in both themes. Meaning SHALL remain available without color or hover.

#### Scenario: Read guidance at narrow widths
- **WHEN** a user navigates by keyboard at a 320 CSS pixel viewport or with 200% zoom
- **THEN** guidance remains legible and reachable without clipping or page-wide horizontal scrolling, with visible focus and text labels for differences and warnings
- **AND** the stage comparison keeps each setting’s running value and ceiling readable without scrolling sideways
