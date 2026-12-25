# Studio configuration

## ADDED Requirements

### Requirement: Browse registered project components

Studio SHALL render the authorized components mapped under src/agent360_src
in Agents, Workflows, Steps, Tools and Surfaces groups, with searchable
names and relative locations. The view SHALL preserve existing editor
permissions and exclude source contents.

#### Scenario: Explore the connected project
- **WHEN** an operator opens Components with a valid project map
- **THEN** the five groups reflect registered keys and offer links to editors, including agent-owned surface settings

#### Scenario: Respect visibility and availability
- **WHEN** a mapping is missing, invalid, foreign or outside the permitted catalog
- **THEN** Studio discloses no unapproved entries or paths and the ordinary libraries remain usable

#### Scenario: Return to a filtered project
- **WHEN** a user searches, chooses a group, visits a component and navigates back
- **THEN** the browser restores the filter and search from the URL
