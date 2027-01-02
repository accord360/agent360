# Spec Delta

## ADDED Requirements

### Requirement: Flat agent destinations

Studio SHALL present a single ordered row of eligible agent destinations across details and Playground, without grouping or a standalone Source destination. It SHALL clearly distinguish the current destination from keyboard focus.

#### Scenario: Navigate an agent with all destinations
- **WHEN** an agent has instructions and Playground access and the row fits
- **THEN** show Settings, Instructions, Tools, Surfaces, Playground, Runs, Tests, Versions and Where used in order
- **AND** expose one current destination programmatically and by a non-color cue in both themes

#### Scenario: Constrained width
- **WHEN** the agent view cannot fit the row including at narrow widths or zoom
- **THEN** expose only a labeled keyboard-operable selector with the same eligible destinations and current value
- **AND** navigation requires no horizontal scrolling or duplicate focus stops

#### Scenario: Limited destinations
- **WHEN** a prompt is absent or Playground is unavailable
- **THEN** omit the corresponding normal entry and preserve the existing explanation and way back on a direct restricted Playground visit

### Requirement: Compatible agent navigation

Studio SHALL maintain agent identity, applicable search state, history and draft protection across navigation and preserve non-agent source routes.

#### Scenario: Open old source bookmarks
- **WHEN** a user follows an agent Source query or supported legacy hash bookmark
- **THEN** resolve to the same agent's Settings without automatically opening files
- **AND** keep eligible non-agent Source links working

#### Scenario: Follow other deep links
- **WHEN** a user follows chat, test, Playground, Versions or References links or navigates history
- **THEN** resolve the appropriate screen and reflect it in the visible navigation including Where used for References

### Requirement: Contextual agent source review

Studio SHALL retain prompt review in Instructions and provide deliberate permission-checked developer review within Settings. It SHALL preserve existing review, save, restore and deployment safeguards without granting additional access.

#### Scenario: Review mapped instructions
- **WHEN** the checkout exposes a mapped agent prompt
- **THEN** keep visual prompt review in Instructions with existing edit restrictions and dirty protection
- **AND** a prompt mapping alone offers no Rust entry

#### Scenario: Review developer files
- **WHEN** authorized checkout paths include the agent's Rust file
- **THEN** Settings offers an identifiable developer entry for that mapping and retains access to eligible related owners
- **AND** contextual review actions resolve to relevant permitted review surfaces without visiting a removed tab
- **AND** read-only, blocked or stale contexts cannot bypass existing write restrictions

#### Scenario: No file access
- **WHEN** a viewer has only structured settings access or lacks file permissions even on a direct review URL
- **THEN** show applicable settings or guidance without exposing unauthorized files, paths or file actions

#### Scenario: Unlinked development
- **WHEN** an authorized unlinked user explicitly requests developer review
- **THEN** keep the generation-bound review and save flow separate from ordinary prompt and settings drafts
- **AND** opening or leaving review never saves, restores, publishes or deploys

#### Scenario: Leave modified review
- **WHEN** a user navigates away from unsaved local source edits
- **THEN** retain the discard guard and keep the edits and destination if cancelled
