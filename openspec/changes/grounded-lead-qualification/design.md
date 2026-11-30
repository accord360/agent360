## Context and decisions

Keep business validation in the GTM app, not shared core or vendor adapters. A
small GTM ModelProvider decorator composes the common provider and delegates
descriptors/capabilities. It reads only user-role input and authenticated user
entries in the existing selected-context envelope. Assistant replies, tool
exchanges and long-term memory cannot supply lead evidence.

Conservatively recognize explicit company/seat/monthly-USD-budget fields or
documented text forms, retaining missing fields as unknown. Process user history
in order and current input last; an explicit different company resets prior
quantities. Ambiguity/uncertainty/ranges/invalid quantities are not defaults.
Qualification requests with missing values return a deterministic clarification
without a paid model call. Every proposed qualify_lead call must exactly match
the grounded intake before the normal application loop can execute it. A model
proposal with invented/mismatched values becomes a confirmation question.

The model instructions prohibit guessing, treating old assistant claims as
confirmation and reporting successful qualification without the tool result. The
fixture derives its tool request from the same intake rather than fixed numbers.
Complete explicit demo inputs preserve deterministic demos. General non-
qualification requests still reach the model.

This conservative English intake supports explicit integer seats and USD/month
amounts, not arbitrary currencies, fractional budgets or vague shorthand.
Unknown wording asks for explicit details. It does not validate claims against a
CRM, solve general extraction, or make LLM free-text factually infallible. Existing
scoped history limits still apply. No supplied facts are migrated into new global
state, and no paid/live calls are needed for verification.
