## ADDED Requirements

### Requirement: Sell Agent360 through a live technical conversation
The GTM agent SHALL use its configured live model for Agent360 discovery, objection handling and draft follow-ups. It SHALL treat seat counts and budgets as prospect context only. It SHALL keep the illustrative qualification calculator separate from sales, avoid unsupported product or commercial claims and never contact a prospect automatically.

#### Scenario: Buyer provides only size and budget
- **WHEN** a buyer shares a company, team size and budget
- **THEN** the bot asks about the engineering workflow or pain and does not issue a per-seat price or a buying decision

#### Scenario: Plan and follow up on a pilot
- **WHEN** a buyer requests an evaluation of a concrete workflow
- **THEN** the registered pilot planner can identify a technical prerequisite, an experiment and a measurable acceptance criterion
- **AND** the model uses that result and the current thread for a follow-up without claiming an external action

#### Scenario: Validate the live provider
- **WHEN** an operator explicitly runs the live check with a configured GTM harness
- **THEN** it exercises the real chat endpoint and checks provider and tool evidence instead of accepting a fixture or a model-loop label alone
