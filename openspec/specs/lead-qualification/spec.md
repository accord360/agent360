# lead-qualification Specification

## Purpose

Ensure the GTM bot qualifies leads and estimates prices using confirmed company, seat count and budget details supplied by the user.

## Requirements

### Requirement: Ask for missing qualification details
GTM Bot SHALL require a user-supplied company, positive integer seat count and nonnegative integer monthly USD budget before qualifying a lead or estimating its price. Unknown or ambiguous values SHALL remain unknown; no fixture or model default SHALL satisfy intake. Missing-input clarification SHALL avoid upstream inference and tool execution.

#### Scenario: Company-only request
- **WHEN** a user asks to qualify Acme without quantities
- **THEN** the bot asks for seats and monthly USD budget without a model or tool call or qualification result

#### Scenario: Partial and uncertain details
- **WHEN** only one quantity is supplied, a quantity is uncertain, or input is invalid
- **THEN** the bot asks for missing/ambiguous details rather than inventing them, and explicit zero budget remains valid

### Requirement: Ground qualification in user evidence
The GTM qualification guard SHALL compare proposed qualification arguments with user-sourced intake before tool execution. Assistant replies, tool results and memory SHALL NOT confirm lead facts. User details from the existing scoped history MAY fill missing slots; a different explicit company SHALL reset prior quantities.

#### Scenario: Model invents tool arguments
- **WHEN** a completion proposes different seat counts or budget from the user evidence
- **THEN** qualification does not execute and the bot requests confirmation

#### Scenario: Follow-up supplies missing details
- **WHEN** a user supplies explicit remaining details in the same scoped conversation
- **THEN** the existing user facts combine with the new facts and the tool uses those exact values

#### Scenario: Old assistant claim or different company
- **WHEN** history contains assistant-invented quantities or a new company is requested
- **THEN** those values do not satisfy the current lead's missing details

### Requirement: Deterministic fixture uses explicit input
The offline GTM fixture SHALL preserve deterministic qualification with complete explicit lead input and SHALL request clarification for missing details. It SHALL NOT substitute fixed company, seats or budget values.

#### Scenario: Complete offline input
- **WHEN** an explicit company, seat count and monthly USD budget are provided
- **THEN** the fixture invokes the typed tool with exactly those facts and returns the deterministic qualification result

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
