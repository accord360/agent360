# Studio composition walkthrough

The December 26, 2026 check used isolated Compose services on loopback, Chromium,
the GTM fixture model and a synthetic Mastra Studio 1.91.0 instance (CLI 1.44.1,
core 1.91.0). Both had GTM Bot and Qualify Lead. The reference used a single
intake node with a topic field. Only Agent360 had the actual seat assessment,
two placements and scoped accounts. No live credentials, sends or deployment.
Compare task outcomes with the [Studio overview](https://mastra.ai/docs/studio/overview).
Feature and visual parity remain unproven.

## Results

Scores describe scripted UI completion. 2 means completed independently,
1 means required intervention and 0 means blocked. A dash means the fixture
could not support a comparable test. No human usability study was conducted.
Times are wall seconds between captures, including navigation, waits, keyboard
input and screenshots. Click counts include keyboard-generated clicks and
exclude typing, Back, option changes and direct page loads. Each row describes
a segment, not a performance benchmark.

| Task | Agent360 score · clicks · seconds | Reference score · clicks · seconds | Observation |
| --- | --- | --- | --- |
| Discover the qualification workflow and inspect its consumers | 2 · 3 · 0.44 | 2 for discovery · 1 · 1.37 | Search qualification and open [Where used](studio-composition/studio-consumers.png). Mastra opened a [runnable graph](studio-composition/mastra-qualification.png) from Workflows. Its form made input apparent immediately. |
| Distinguish both placements and prepare the tool | 2 · 4 · 0.82 | — · 1 · 1.37 | Reload, follow Lead Intake, go Back and open the GTM picker. The [tool preview](studio-composition/studio-reuse-tool.png) rejects a malformed alias. Mastra displayed the agent editor with no assigned workflow. Reverse lookup and equivalent placement editing were unassessed. |
| Find the event and inspect access | 2 · 1 · 0.63 | — · 0 · 0.72 | Open GTM Flow, inspect channel wiring and select Check access. The reference workflow fixture had no equivalent connection policy. |
| Edit the existing intake step | 2 · 5 · 1.10 | — | Includes visits to settings, a legacy bookmark and Runs. The [mobile preview](studio-composition/studio-reuse-step.png) names the original step and confines the proposal to this use. |
| Explain a nested override, a shared operation and an unavailable connection | 2 · 4 · 1.82 | — | [System](studio-composition/studio-policy-Nested.png) and [User](studio-composition/studio-policy-Knowledge.png) previews show the changed path. Revocation removes selectors and reports repair. No comparable grants were installed on the reference. |

No unexpected browser errors or manual assistance on the measured Agent360
paths. An earlier synthetic response confused a removal with a system change.
The fixture now asserts the exact before and after values on both paths.
The reference's guessed /mcp URL returned 404. This says nothing about
other routes or supported integrations.

## Repeat the checks

1. Start a disposable GTM Compose project with its own database, fixture
   provider, Slack disabled and Studio on a nonstandard loopback port.
   Sign in as an authorized fixture editor. Never use a live project.
2. From Playwright call `checkComposition(page, capture)` and
   `checkAccess(page, capture)` in [composition-browser.mjs](../apps/studio-web/tests/composition-browser.mjs).
   Have capture save the current viewport under the supplied label.
   Follow with `checkPlayground(page)` from the neighboring Playground test.
   Enter opens the picker, Escape restores focus and the search and mapping
   have accessible names. Check 1440 × 940 light and 360 × 800 dark without
   horizontal page scrolling. No screen reader was exercised.
3. Discovery and placements use the real Studio gateway. The second helper
   supplies synthetic account projections at the browser boundary. Check
   actual access enforcement independently in the platform HTTP and SDK
   services tests. In particular a shared knowledge lookup cannot supply
   a missing personal Calendar grant. Preview does not execute new bindings.
4. Use a local reference with GTM Bot and the qualification workflow.
   Start from Workflows, open the workflow, inspect the agent editor
   and look for its uses. Record unavailable operations separately.
