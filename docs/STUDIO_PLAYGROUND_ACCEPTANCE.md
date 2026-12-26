# Studio agent Playground acceptance

For the current navigation and reuse checks see the [composition walkthrough](STUDIO_COMPOSITION_ACCEPTANCE.md). The observations below describe the earlier Playground build.

## What the walkthrough proves

On 26 December 2026 we exercised the in-progress `build-studio-agent-playground` branch based on `f72fc10` against two disposable Compose projects. Agent360 used the GTM fixture, local developer identity, PostgreSQL 17 and private Studio transport. Mastra Studio displayed version 1.91.0 with CLI 1.44.1, the editor, observability, LibSQL, memory, a one-step workflow and a local mock language model. Neither fixture required a production account. Outbound browser requests were blocked. The two Studio apps ran on different loopback ports.

The [Mastra overview](https://mastra.ai/docs/studio/overview) and [Studio product page](https://mastra.ai/studio) informed the tasks. Scores describe only the observed paths in these builds. The synthetic agents share a name, inputs and deterministic answers. Their memory implementations, approval models, instructions and surrounding catalogs differ. The Mastra fixture uses scripted qualification text, without a separate qualification tool or Agent360 source mapping. No claim of full product or visual parity follows from the exercise.

### Reproduce the comparison

Start from the authorized Agent360 Dashboard and the Mastra Agents list. Send “Qualify Northwind Demo for 12 seats at USD 600 monthly.” followed by “What is the next step?”. The diagnostic intentionally asks for seats again. Add “Reuse the verified seat count.” to the instructions and compare. Only the changed prompt should use 12 seats for the internal demo agenda. Follow the [operator guide](STUDIO.md#try-a-draft-safely) to inspect context and get back to the reply.

The [repeatable Chromium check](../apps/studio-web/tests/playground-browser.mjs) exports `checkPlayground(page)`. Pass an authenticated Playwright Page on the disposable GTM Dashboard with fixture inference, Slack disabled and an empty private history or room for one more thread. Use a numeric loopback address and an alternate port. The check creates and deletes only its own test thread. It rejects the normal Studio ports and intercepts unexpected published actions. Supply Playwright from the browser test environment. No project dependency or token is embedded.

### Observations

Scale runs from 0 for blocked through 1 for a workaround, 2 for completed with friction and 3 for a direct path. Each cell includes clicks and elapsed seconds for a representative automation pass. Keyboard submission, reload, direct URL restoration and typing do not count as clicks. Times include waits for rendering, screenshots and scripted pauses. They describe the observed journey, with no statistical performance significance.

| Task | Agent360 | Mastra | Observation and follow-up |
| --- | --- | --- | --- |
| Find GTM and start safely | 3 · 3 clicks · 0.60 s | 3 · 1 click · 1.86 s | Agent360 exposed the starter, mode and tool boundary. Mastra opened chat from the row. Safety on that fixture came from the mock backend. |
| Restore the conversation | 3 · 0 · 0.28 s | 3 · 0 · 1.99 s | Both restored both messages after reload without resubmission. Agent360 retained side selection and also survived a same-build harness restart. |
| Explain the repeated question | 2 · 2 · 0.07 s | 2 · 2 · 1.09 s | Agent360 exposed the retained seat count and request prefix with a separate recorded regression reason. Memory and request sections required expansion. Mastra exposed input, output and memory recall in a richer span tree. Neither reveals hidden reasoning. A concise context summary would reduce searching. |
| Revise and compare | 3 · 5 · 0.76 s | 2 · 4 · about 7 s | Agent360 showed the diff and two responses against one prefix. In Mastra, an unsaved prompt left the old answer in place. Save draft and manual replay produced the corrected answer. Equivalent simultaneous branching was unassessed. |
| Inspect a trace and return | 3 · 2 · 0.79 s | 2 · 2 · 3.79 s | Agent360 returned to the exact Draft answer. Mastra showed detailed spans and the saved thread URL restored the chat. A direct link back to the exact bubble was unassessed. |
| Find a binding and technical source | 2 · 4 · 1.15 s | Unassessed · 2 · 0.82 s to graph | Agent360 grouped bindings under Workflows and kept registered file paths in Project → Advanced. Discovering two locations takes context. Mastra opened a workflow graph, but this fixture lacked equivalent trigger bindings and a Git writer. Retain contextual links as the catalog grows. |

### Screen and input checks

Chromium 156.0.8078.4 ran at 1440 × 940, 1024 × 800, 720 × 470 and 360 × 780 CSS pixels with light and dark system themes. A separate 720 × 470 viewport at device scale 2 exercised the equivalent layout of 200% zoom on a 1440 × 940 display. Native browser zoom, physical software keyboards, assistive technology, Safari and Firefox remain unassessed.

- Agent360 preserved the composer and mode controls across widths. At phone width we switched comparison sides, stopped a turn from the keyboard and verified focus restoration after dismissing both sheets. A transparent portal found during the visual check now inherits the Studio theme. The browser regression checks both backgrounds, distinct foreground and background colors and horizontal overflow.
- Enter sent the message. Shift+Enter inserted a line. A composing Enter did not submit. A long unbroken message wrapped. Reading earlier replies during progress kept scroll position, and Latest reply returned to the bottom. The status region announced progress separately from generated text. Reduced-motion mode was enabled during the responsive checks.
- Mastra kept the chat central, consolidated navigation on small screens and offered a larger trace breakdown. Keep the compact Agent360 inspector and prioritize clearer context summaries and richer spans in a later design pass.

The local evidence bundle includes paired `a360-{width}-{theme}.png` and `mastra-{width}-{theme}.png`, plus `a360-zoom.png` and `mastra-zoom.png`. Task captures include `diagnosis.png`, `compare.png`, `test-evidence.png`, `mobile-inspect.png`, `binding-graph.png`, `project-advanced.png`, `mastra-inspect.png`, `mastra-saved-outcome.png` and `mastra-graph.png`. Disposable screenshots stay outside the source repository.

### Safety and recovery

- In the isolated database the full GTM browser pass left zero workflow runs, zero configuration drafts, zero source reviews and the original single configuration audit row. All seven trigger bindings had the same content checksum before and after. The scheduler cursor advances every second even when idle. The only other StateStore document was the private test history. The agent source diff stayed empty.
- A real stream disconnect followed by one reconnect yielded one completed reply. A denied stream ended observation. Six successive cancellation requests reached stopped. The worker can retry a conflicted cancellation state transition without reissuing a provider request. The harness restored the original conversation after restart. Rebuilding with a changed baseline left evidence readable and blocked new submissions on the stale thread.
- An older-host simulation removed test and live confirmation flags from gateway responses. Both entry points explained the restriction with zero execution attempts. A dismissed Live chat confirmation sent nothing. The unlinked instructions handoff opened a modified editor without saving. Linked source permissions and review remained covered by fixtures. No Git write, deployment, actual provider billing, real tool execution or Slack send was attempted from the Playground.
- The test trace consists of measured branch-local spans and recorded stages. No production telemetry backend was queried for simulated tokens or usage. GTM's deterministic test does not validate a production model fix, live Slack delivery, external inference quality or custom application hooks.


### Verification record

- Repository pre-commit checks passed with `RUST_TEST_THREADS=1`. Rustfmt and strict workspace Clippy passed, with 374 Rust tests passed and 27 ignored by the repository. Ignored coverage includes disposable PostgreSQL suites, separately provisioned Docker and writer environments, and standalone builds. The browser exercise independently used disposable PostgreSQL. Earlier concurrent runs hit provider timing and tracing failures. The serial suite passed both. A cancellation conflict found during verification was fixed with bounded state retries and retested.
- The strengthened GTM regression also passed independently with live stores, providers, tools, executors and delivery sinks replaced by failing test doubles. Formatting and strict workspace Clippy passed again after this test change.
- Studio typecheck and production build passed. Bun ran all 72 tests with the local SDK CLI and synthetic source fixture enabled. No Studio tests were skipped. The build emitted existing dependency directive warnings. The standalone Playwright check passed separately.
- Strict OpenSpec validation passed all 59 items. Git whitespace checks passed. Both isolated Compose projects were removed after the checks.
