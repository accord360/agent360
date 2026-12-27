# Spec Delta

## MODIFIED Requirements

### Requirement: Runnable low-cost Gemini configuration
The GTM/HR application SHALL provide a real Gemini configuration using the common provider interface and a documented stable low-cost tool-capable model. Normal Cargo and Compose execution including CLI, API and demo SHALL use live Gemini. Simulated GTM and HR responses SHALL be confined to tests. Echo and unrelated projects SHALL retain independent provider choices. Model overrides and output/call bounds SHALL be documented without implying a monetary budget.

#### Scenario: Gemini selection
- **WHEN** Gemini is selected with a validly formatted key and no model override
- **THEN** GTM and HR register Gemini with the documented Flash-Lite model, minimal thinking and bounded output/model calls without making a call during configuration

#### Scenario: Missing key or offline selection
- **WHEN** live startup lacks a nonblank GEMINI_API_KEY
- **THEN** it fails before serving or dispatch with setup guidance naming GEMINI_API_KEY and no secret value or fallback

#### Scenario: Reject simulated runs
- **WHEN** an operator selects AGENT360_EXAMPLE_MODEL_PROVIDER=fixture
- **THEN** normal startup rejects the selection with migration guidance

#### Scenario: Offline tests
- **WHEN** tests inject deterministic GTM and HR models
- **THEN** neither credentials nor network calls are required

#### Scenario: Select the shared Flash-Lite profile
- **WHEN** the project builds either agent
- **THEN** its primary model choice is flash-lite with the default gemini-3.5-flash-lite model, with test doubles selected only for offline tests
