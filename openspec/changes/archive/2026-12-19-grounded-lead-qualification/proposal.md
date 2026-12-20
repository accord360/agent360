## Why

GTM Bot currently qualifies underspecified leads using model-invented seat counts
and budgets; its offline fixture also supplies hardcoded sample values. Users
need clarification before a qualification or pricing estimate is treated as fact.

## What Changes

- Require user-supplied company, positive seat count and monthly USD budget.
- Ask only for missing or ambiguous details before model/tool qualification.
- Guard qualification tool proposals against the user-sourced intake values.
- Ignore assistant text, tool results and recalled memory as confirmation.
- Preserve explicit partial details in existing scoped conversation history,
  reset on an explicitly different company, and keep zero budget meaningful.
- Make the deterministic fixture consume explicit input; update examples/tests.

## Capabilities

### New Capabilities
- `lead-qualification`: Grounded GTM intake, clarification and guarded qualification.

### Modified Capabilities
None. Core/provider protocols and general conversation storage stay unchanged.

## Impact
GTM application policy/provider composition and fixture, domain intake helper,
qualification input visibility, examples and offline tests. No new dependency,
external lookup, paid inference, delivery, schema migration or new permissions.
Conservative supported input forms are documented; unclear text asks for details
rather than guessing. This is not a general natural-language truth verifier.
