## ADDED Requirements

### Requirement: Meaningful application log records
The harness SHALL emit correlated, severity-labelled milestones and diagnostic messages without duplicating routine successful spans or exposing unreviewed content.

#### Scenario: Inspect historical logs
- **WHEN** a record predates structured logging
- **THEN** it remains distinguishable and accessible without inventing messages or severity

#### Scenario: Inspect a failed operation
- **WHEN** a failure includes a private provider response
- **THEN** only approved metadata and diagnostic codes are logged and the related trace and span are identifiable

### Requirement: Inspect a hierarchical trace
Studio SHALL use the earliest timed signal across the trace for relative time, preserve timestamps and durations and provide keyboard-accessible disclosure and span inspection.

#### Scenario: Investigate a span
- **WHEN** an operator selects a span in the parent-child waterfall
- **THEN** a side inspector presents available safe attributes, timing, status, events, errors and associated logs

#### Scenario: Partial trace
- **WHEN** a parent or time is missing or a filter hides earlier records
- **THEN** retained spans remain accessible and the common time origin stays unchanged

### Requirement: Investigate operational health in one time window
Studio SHALL prioritize authorized run health over the component catalog and show volume, success rate, failures and latency percentiles for a shared explicit run and harness range. Nested service operations SHALL remain distinct from runs.

#### Scenario: More runs than one page
- **WHEN** an operator views a busy interval
- **THEN** totals and percentile trends cover all eligible timestamped runs and recent failures link to inspection

#### Scenario: Quiet or incomplete window
- **WHEN** no activity or measurements are available
- **THEN** Studio distinguishes missing evidence from a healthy result, offers access to older runs and retains catalog navigation

### Requirement: Follow a diagnostic across run views
Studio SHALL support dense filtered run browsing with latency and status indicators, zoomable searchable traces, approximate critical path highlighting, a resizable inspector, severity filtering and correlated log navigation.

#### Scenario: Investigate a suspected cause
- **WHEN** an operator opens a diagnostic span, follows its logs and returns
- **THEN** the selected span is identifiable, legacy logs remain available and private list filters stay in scope

#### Scenario: Examine overlapping work
- **WHEN** spans are nested, parallel or incomplete
- **THEN** the path estimate is labelled as approximate, overlapping time is counted only once and accessible controls work at narrow widths

#### Scenario: Select a log severity
- **WHEN** an operator filters Logs on a desktop or narrow screen
- **THEN** the native severity selector uses one centered chevron inset like the inspector group selector, with clear label spacing, visible keyboard focus and pointer access across the control. Changing severity preserves search and span filters.

### Requirement: Understand the recorded exchange
Studio SHALL present the same run-specific question, recorded actions, optional public plan evidence and final response from Traces, Logs, Metrics and Events. New step attempts, model calls and tool activity SHALL retain their correlation to spans and runs. Logs SHALL identify specific recorded actions and Metrics SHALL distinguish model and tool measurements from service-wide operations.

#### Scenario: Caller inspects a fresh tool turn
- **WHEN** a conversation owner inspects an authorized turn that called a tool
- **THEN** the retained question and answer resolve separately, the ordered registered tool and outcome link to retained spans, and telemetry excludes private content and reasoning

#### Scenario: Historical or restricted evidence
- **WHEN** message ownership, a precise match, an explicit plan or retained spans are absent
- **THEN** the view identifies the gaps without substituting thread neighbors, inferring intent or granting message access through trace permission alone

### Requirement: Inspect triggered workflows end to end
A triggered run SHALL retain one trace across recorded workflow work, resumption and terminal outcomes. Studio SHALL identify available registered targets without placing them in metric dimensions or exporting payloads.

#### Scenario: Follow real application work
- **WHEN** a message, webhook or scheduled workflow calls a model, tool, connected application or MCP server
- **THEN** retained calls identify their safe targets and parent operations, and queued work remains distinguishable from confirmed delivery

### Requirement: Link run and conversation records
PostgreSQL and SQLite SHALL project conversation membership and message relationships without duplicating message bodies. A message-triggered run SHALL link to its exact triggering message when supported by retained evidence.

#### Scenario: Multiple turns and retention
- **WHEN** two messages in one caller's thread start distinct workflows
- **THEN** their incoming messages and replies reference their own runs and the same conversation, other callers stay isolated, and deleting canonical evidence removes obsolete links

#### Scenario: Upgrade existing history
- **WHEN** a database with historical runs is opened
- **THEN** supported links are backfilled without assuming that every run has a message or using thread order as evidence

### Requirement: Inspect and search safe span attributes
Studio SHALL show every available approved span and resource attribute with canonical key and typed value separately from execution context. Unknown tags and private content SHALL remain excluded.

#### Scenario: Find a value on one span
- **WHEN** the operator searches attributes using different casing or a partial key or value
- **THEN** the selected span remains active, the inspector reports counts and empty matches, and clearing or selecting a different span restores its available fields

#### Scenario: Locate a span across the waterfall
- **WHEN** the operator searches the waterfall for an approved key or value
- **THEN** matching spans are navigable on desktop and mobile without surfacing unsafe attributes

#### Scenario: Resolve user-visible text only on correlated spans
- **WHEN** a caller can read an exact message matching an opaque reference or the unique historical user message dispatch root for the same run
- **THEN** only its inspector displays and locally searches the resolved message, outside exported attributes, URLs and waterfall search. Other spans and ambiguous matches disclose no text.

#### Scenario: Distinguish absent tools from missing evidence
- **WHEN** a run has recorded model activity with no tool requests or lacks retained activity
- **THEN** Studio distinguishes zero recorded calls from unavailable evidence, and identifies named tool spans when present

#### Scenario: Open a local tool demonstration
- **WHEN** a synthetic demo invokes the registered GTM tool
- **THEN** the authorized Studio user can open the retained trace and inspect the actual named tool outcome, question and final response

#### Scenario: Inspect retained action details
- **WHEN** an authorized developer inspects a specific action
- **THEN** Studio shows descriptive and technical names, measured timing, recorded attempts and approved evidence for the exact span. It distinguishes missing data from false, zero or empty values. Operators can filter by group, see withheld counts and search keys and values independently.

#### Scenario: Resize the inspector
- **WHEN** the operator drags the separator or uses its arrow keys
- **THEN** width remains bounded and persists between span selections, with stacked panels on small screens

### Requirement: Browse only root workflow traces
The top-level Runs view SHALL show one row per authorized root trace, excluding children and duplicates before search, sorting, totals and pagination.

#### Scenario: Navigate a nested run
- **WHEN** a user inspects a root with child runs
- **THEN** the authorized children remain accessible from Related runs and by direct link without appearing in top-level history

#### Scenario: Incomplete or duplicate history
- **WHEN** the store contains duplicate root summaries, missing trace IDs or an inaccessible parent
- **THEN** selection uses only explicit relationships and valid trace identities, retaining distinct legacy root run IDs and excluding children even if their parent is absent

#### Scenario: Search and filter root history
- **WHEN** an operator searches runs and conversations, filters status, source and time, or changes sort order
- **THEN** a compact keyboard-accessible toolbar indicates active choices, offers clear and reset, and bounds menu widths at desktop and mobile sizes

### Requirement: Focus on key steps
Every new operation SHALL have a boolean `agent360.key_step` attribute that can be overridden explicitly. Existing recorded values SHALL take precedence over labelled estimates for older traces.

#### Scenario: Focus an older trace
- **WHEN** the operator selects Key steps
- **THEN** Studio filters spans and search matches with visible counts, retains recorded parentage and time scale, identifies estimates and restores the full trace on request

### Requirement: Navigate run history
Studio SHALL provide compact pagination aligned with the run table, a subdued range and total, a bounded page-size selector, the current page and total pages, and accessible navigation.

#### Scenario: Change page or filter
- **WHEN** an operator changes page, page size or filters
- **THEN** navigation respects the active search, page size and filters reset to the first page when changed, and the last page shows the exact remaining range

#### Scenario: Navigate at different widths
- **WHEN** an operator uses a keyboard or a narrow viewport
- **THEN** the footer remains usable without horizontal scrolling, supports direct page entry for long lists and disables unreachable directions. Empty results have no pager.

#### Scenario: Read a focused page-size choice
- **WHEN** the user selects 10, 25 or 50 runs per page
- **THEN** one vertically centered chevron stays 10–12 CSS pixels inside the right edge, clear of the label, and the entire native control remains clickable and keyboard accessible

### Requirement: Inspect selected execution visits
Studio SHALL show authorized input and output separately for each attempt of the selected node, preserving visit order, status, routing, keyboard navigation and loop details.

#### Scenario: Switch between steps
- **WHEN** an operator selects another step by pointer or keyboard
- **THEN** the inspector replaces previous evidence with only that step’s visits and attempts, including uniquely identified attempts without span IDs

#### Scenario: Evidence is incomplete
- **WHEN** a step was skipped, an attempt is absent or a direction lacks unique authorized evidence
- **THEN** Studio indicates the missing visit, attempt or value without substituting run-level text or another attempt’s data

#### Scenario: Use the execution toolbar
- **WHEN** an operator inspects a recorded plan at desktop or narrow widths
- **THEN** the label, native selector, Focus step button and plan summary align on one row where space permits, with the selector and action aligned when wrapping, visible keyboard focus and no horizontal overflow
