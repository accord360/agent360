# SDK authoring verification

## Studio walkthrough

Tested a throwaway branch and a dedicated Compose project with network-disabled
GTM fixture and writer, a separate private admin socket, generated local credentials,
a loopback Studio port, no Slack and no external model. Reviewed from Chromium at
1380 × 960 and 375 × 800. These are reproducible cases, not production evidence.

| Action | Observed |
| --- | --- |
| Sign in, open GTM and Channels | Running GTM profile, Slack and Web, eight messages, long-term off. The agent and each channel have separate owner links. |
| Open Daily Capacity and Capacity Plan. Focus Review destination and press Enter from each | Both opened the same route with the same source, current capacity plan and the one allowed alternate. No horizontal page overflow on the narrow viewport. No destination was applied. |
| Follow GTM Flow and old qualify-lead workflow URLs | Call Agent and Reply had separate effects. A route without allowed destinations explained the restriction. The retired workflow linked to its replacement tool and historical runs. |
| Edit only the disposable GTM instructions | Draft review added two lines in the prompt. Apply left the pre-existing deployment change intact. Studio reported different running instructions. After rebuilding the isolated harness and signing in again, the running instructions matched and the new line was present. |
| Run the Playground example and follow View run details | One mocked qualification tool, fixture trace, private memory and generation 0 on the v5 demo. |
| Submit synthetic Web inputs directly to the isolated fixture | Two unrecognized phrasings produced clarification with visible policy fallback. “Qualify Synthetic: 12 seats and USD 600 monthly budget.” produced a verified qualification. Runs showed three succeeded workflows, two marked fallback. The successful waterfall included tool validation, tool execution and model calls. No provider calls outside the fixture. |

A second isolated Compose run checked the same tool in both roles. The SQLite
fixture allowed inspection and correctly blocked placement editing. With an
isolated PostgreSQL catalog and an authorized fixture editor, `checkComposition`
in `apps/studio-web/tests/composition-browser.mjs` passed. Search revealed
Qualify Lead, GTM Bot and Lead Intake. Keyboard navigation, previewing the tool
and replacing its step placement worked, including at 360 × 800 in dark mode.
The separate `checkAccess` browser fixture passed for nested and shared
connection choices and revocation using synthetic account projections.
The checks made no live connections and changed no deployed bindings.

The scenario titled “Find a qualification workflow” retains its historical
OpenSpec label. It now exercises the selected qualification tool in both
placements. Whole-file reviews of the GTM inventory are blocked to protect
inline pairs. In projects with an editable entry point, the generated index
and its owners are part of registration review.

Use the writer and Studio tests for denial and concurrency. The example ships
history-only memory. Read-only and read/write fact tools are covered by synthetic
permission fixtures rather than enabled on GTM.

## Design §9 comparison gates

These are scoped authoring and host checks against the ten concerns in the
OpenSpec design. They do not establish coverage of the entire Mastra SDK.

| Gate | Concrete acceptance evidence |
| --- | --- |
| Agent selection | GTM and HR each have one factory. The channel-boundary test denies HR on Slack. The standalone reader cannot invoke the analyst’s tool. |
| Role reuse | The binding tests resolve the same selected entry in either role, reject cyclic and malformed placements and resume a reviewed call on its original occurrence. Lead Intake and GTM share the selected qualification tool. |
| Memory and processors | Verified follow-up requires trusted history. Long-term tests commit after success, deny revoked access and isolate agent, thread and subject. The GTM defaults leave long-term memory off. |
| Storage, workspace and sandbox | Storage role and lazy factory checks, the isolated renderer suite and durable report recovery cover handle validation, resource bounds and lost acknowledgment. |
| Channels | Web, Slack and origin replies have separate proofs. The Slack fixture suite tests acknowledgment and deduplication locally. No live installation is needed. |
| Server configuration | Invalid paths and unsupported capability combinations fail before serving in `mount_refuses_bad_policy_before_serving`. |
| Host adaptation | Both hosts receive the checked router. The embedded fixture verifies validation, resource ownership and teardown after a listener error. |
| Middleware, identity and scope | The two host tests exercise verified callers, rejection, concurrent locale isolation, denied context injection, streaming and terminal callbacks. |
| Signals | The host suite exercises routing and cancellation. The recording exporter separately inspects attempts, redaction, sampling, queue loss and shutdown. Private run visibility is checked through the scoped adapter and isolated Studio. No new production exporter connection was opened. |
| Build and inspection | The external SDK package, authenticated browser round trip and offline publication worker cover generation, source review, rebuild and rollout. The worker verified four generations with call limits 4 → 8 → 4 → 8, stale metadata rejection and report recovery. |

## Verification results

| Check | Result |
| --- | --- |
| Workspace format, locked check and strict Clippy across all targets | Passed. Also checked formatting for GTM's generated module tree and deployment modules. |
| `cargo test --workspace --locked` | 461 passed, zero failures. The 30 opt-in tests are accounted for below. |
| Isolated PostgreSQL | 24 distinct opt-in tests passed across 15 suites. The settings recovery case also ran a second worker. Each suite used a new database. |
| Docker and report recovery | Both isolation cases passed with pinned local images. The separate SQLite report test resumed after persistence and a lost acknowledgment. |
| External SDK and source review | The standalone starter compiled, tested and ran offline. The authorized analyst used its tool, the reader was denied. The GTM writer passed seven cases. A separate generated starter passed the remaining writer case using the compiled index on stdin. |
| Publication | The isolated publication worker passed the four-generation rehearsal and report recovery. An obsolete generated index correctly stopped the stale build. |
| Studio | TypeScript check, 81 Bun tests with CLI fixtures, production build and the Chromium cases above passed. |
| GTM launch | `cargo run -p agent360-gtm-agents --locked` completed with the fixture model and no live credentials. The compiled owner check also passed. |
| OpenSpec | Strict change validation and all 63 repository checks passed. All 84 scenario titles match the nine deltas, with 105 distinct test or fixture references. |

These checks cover disposable data and local clients. Production migration
requires a verified, deployment-specific backup and a clean inventory of
outstanding work. The breaking release still needs its version bump before
distribution. The separate model profile proposal has its own acceptance gates.

## Reproduction and release boundaries

Follow [SDK migration](SDK_MIGRATION.md) for baseline and backup checks.
Run [the starter](AUTHORING.md#start-a-typed-sdk-project) outside the workspace.
Use [the GTM index](../apps/examples/gtm-agents/studio.bindings.json) and the
compiled output of `cargo run --locked -p agent360-gtm-agents -- inspect-sources`
to inspect owners and paired spans. The default map covers 43 files and 99
indexed keys including settings and system records. It does not register 99
executable components. Use `scripts/check-reviewed-publication.py` from a
clean checkout with the complete source set tracked for the isolated release
worker. No customer database, credential or deployment was used.

## Scenario coverage

The 84 scenarios below reference Rust test names or focused fixture files. Find a Rust test with `rg "fn <name>" packages apps/examples`. Studio files live under `apps/studio-web/tests` and the two offline verification scripts under `scripts`. A scenario may rely on multiple layers of evidence. The browser checks above supplement these tests.

### application-launcher

| Scenario | Verification |
| --- | --- |
| Launch a new project from the public starter | `standalone_project` |
| Verify a selected workspace and build | `discovery_is_authorized_explicit_and_drift_sensitive`, `compiled_roots_select_their_own_primary_and_consumer`, `verify_before_mount_and_drop_acquired_host_once` |
| Resolve a live deployment explicitly | `preflight_reports_all_settings_errors_before_touching_storage`, `agent_channel_permission_does_not_enable_slack_transport` |
| Reopen the GTM application | `storage_upgrade_sqlite`, `storage_upgrade_postgres`, `publication_worker` |

### component-authoring

| Scenario | Verification |
| --- | --- |
| Start outside the SDK workspace | `standalone_project` |
| Choose a named MCP Server | `public_names_coexist_and_importing_grants_nothing` |
| Compare forms and reject accidental authority | `public_attributes_and_explicit_descriptors_share_validation` |
| Upgrade an existing application | `check-sdk-consumer.py`, `positional_checkpoint_resumes_with_named_agent_step` |
| Register ordinary and dependent workflows | `selection_is_order_independent_and_preserves_the_real_origin` |
| Reject invalid references before opening services | `rejects_partial_projects_before_installation`, `optional_setup_waits_for_all_validation_and_does_not_run_during_inspection` |
| Keep disabled resources dormant | `reporting_is_explicit_and_inspection_only_returns_contracts` |
| Reuse internal drafting | `draft_boundary`, `lead_pipeline_routes_and_executes_nested_follow_up` |
| Catch a contract mismatch | `invalid_bindings_do_not_install`, `conflicting_alias_or_invalid_projection_is_rejected` |
| Import one Tool for both consumers | `one_selected_reply_and_one_assessment_tool` |
| Reuse across roles | `one_selection_two_roles`, `selected_step_is_an_authorized_agent_tool_only_for_its_consumer` |
| Reject recursive or unsafe composition | `fanout_capacity_and_dynamic_cycle`, `nested_budget_deadline_and_cancellation_fail_closed` |
| Qualify through either path | `sdk_authoring_contracts_at_the_project_boundary`, `slack_form_uses_registered_tool_once_and_never_guesses_period` |
| Review without requalifying | `review_proof_is_scoped_to_the_approved_occurrence_and_rechecked`, `reviewed_assessment_resumes_on_its_original_graph_once` |
| Keep genuine orchestration independent | `for_each_calls_real_follow_up_with_distinct_child_ids`, `lead_pipeline_routes_and_executes_nested_follow_up` |

### example-app-organization

| Scenario | Verification |
| --- | --- |
| Review the entire GTM selection | `one_entry_and_explicit_inventory` |
| Select Slack once | `selected_channels_own_default_or_custom_inbound_events`, `agent_owned_bindings_preserve_channel_boundaries` |
| Distinguish a trigger from its workflow destination | `configured_trigger_has_no_implicit_destination` |
| Require all selections before wiring | `trigger_types_settings_and_pairs_are_independent` |
| Preserve all four existing routes | `one_entry_and_explicit_inventory`, `typed_project_preserves_release_and_placement_identity` |
| Reject unsafe associations before activation | `trigger_types_settings_and_pairs_are_independent`, `registered-sources.mts` |
| Compare GTM and HR | `typed_project_preserves_release_and_placement_identity`, `agent_owned_bindings_preserve_channel_boundaries` |
| Use only proven qualification results | `review_proof_is_scoped_to_the_approved_occurrence_and_rechecked`, `invented_arguments_never_reach_the_registered_qualification_tool` |
| Keep follow-ups specific | `no_assessment_from_untrusted_or_incomplete_history`, `chat_intake_asks_only_missing_details_and_preserves_scoped_user_facts` |
| Preserve branching and approvals | `showcase_runs_locally`, `graphs_keep_their_answer_step_and_review_policy` |
| Preserve parallel and iterative semantics | `sdk_authoring_contracts_at_the_project_boundary`, `paths_require_selection_and_reduce_in_declared_order` |
| Preserve report and trigger boundaries | `report_denies_implicit_access_and_invalid_input_before_side_effects`, `configured_cron_and_webhook_share_dispatch_and_dedup` |
| Upgrade with pending work | `reviewed_chat_survives_upgrade_and_delivers_once`, `positional_checkpoint_resumes_with_named_agent_step` |
| Classify before deleting | `check-sdk-consumer.py`, `scoped_release_audit` |
| Resume and roll back a populated upgrade | `keyed_webhook_resumes_on_original_release`, `backup_fences_unknown_changes_and_ambiguous_delivery_before_writes`, `publication_worker` |
| End a public transition | `check-sdk-consumer.py`, `standalone_project` |

### platform-observability

| Scenario | Verification |
| --- | --- |
| Trace nested execution and recovery | `trigger_to_approval_restart_keeps_trace_and_canonical_users`, `shared_store_isolates_identical_dispatches_and_trace_queries_by_workspace`, `recording_exporter_tracks_attempts_counts_and_deadline_without_payloads` |
| Validate and disable the configuration | `unsafe_settings_are_rejected_and_messages_have_no_secrets`, `verify_before_mount_and_drop_acquired_host_once` |
| Compare telemetry across hosts | `default_and_supplied_mounts_share_typed_operations_and_chat`, `recording_exporter_tracks_attempts_counts_and_deadline_without_payloads` |
| Disable or interrupt export | `recording_exporter_tracks_attempts_counts_and_deadline_without_payloads`, `bounded_retention_evicts_oldest_and_zero_disables_recording` |

### public-api

| Scenario | Verification |
| --- | --- |
| Exercise equivalent hosts | `default_and_supplied_mounts_share_typed_operations_and_chat` |
| Fail closed when mounting | `mount_refuses_bad_policy_before_serving`, `verify_before_mount_and_drop_acquired_host_once` |
| Short circuit and unwind | `hooks_unwind_and_scope_only_verified_requests` |
| Resist untrusted context | `hooks_unwind_and_scope_only_verified_requests`, `default_and_supplied_mounts_share_typed_operations_and_chat` |

### sdk-builtins

| Scenario | Verification |
| --- | --- |
| Restrict effective memory tools | `effective_tools_require_both_policy_and_authority`, `expired_facts_and_forbidden_calls_are_unavailable` |
| Commit memory once | `store_is_post_reply_and_exactly_once_and_reads_are_isolated`, `invalid_failed_and_revoked_stores_leave_no_fact` |
| Choose one path and join parallel work | `paths_require_selection_and_reduce_in_declared_order` |
| Traverse or repeat safely | `typed_lists_bound_concurrency_and_keep_positions`, `ranges_and_fail_fast_lists_preserve_types_and_budget` |
| Recover a control step | `guarded_repeat_checks_seed_and_bound_and_replays_only_decisions`, `durable_choices_and_item_checkpoints` |
| Use one step with distinct targets | `call_agent_has_a_scoped_target_and_never_infers_reply` |
| Review before invoking a model | `reviewed_chat_survives_upgrade_and_delivers_once` |
| Recover after completion | `call_agent_reopens_a_partial_batch_without_repeating_dispatch_or_delivery` |
| Resolve uncertainty safely | `call_agent_retries_only_a_proven_pre_dispatch_failure` |

### sdk-component-sources

| Scenario | Verification |
| --- | --- |
| Build related tables and storage | `named_components_preserve_typed_builder_and_owners`, `reporting_requires_real_matching_declarations` |
| Configure history independently from lasting knowledge | `changing_one_history_window_keeps_the_other_policy_and_store_independent` |
| Select memory without granting access | `effective_tools_require_both_policy_and_authority` |
| Exercise independent memory permissions | `expired_facts_and_forbidden_calls_are_unavailable`, `invalid_failed_and_revoked_stores_leave_no_fact` |
| Rebuild after moving a component | `checkout_drift_cannot_install_or_reassign_an_identity`, `compiled_declaration_matches_checkout_and_rejects_stale_evidence` |
| Select by name once | `one_entry_and_explicit_inventory` |
| Check the generated owner index | `generated_index_joins_shared_and_inline_definitions`, `inspect_sources_exposes_contracts_without_runtime_data` |
| Change one approved destination | `registered-sources.mts`, `authoring-context.test.tsx` |
| Use one Sandbox concept | `check-sdk-consumer.py`, `project-browser.test.tsx` |
| Inspect an enabled reporting project | `check-reviewed-publication.py`, `reporting_publication_preserves_receipts` |
| Author and test the reporting workflow | `report_retry_reuses_the_scoped_assessment_and_artifact`, `durable_report_resumes_after_persistence_and_lost_ack` |
| Preserve ordinary qualification | `reporting_is_explicit_and_inspection_only_returns_contracts`, `one_selected_reply_and_one_assessment_tool` |
| Limit the sandbox to its consumer | `report_denies_implicit_access_and_invalid_input_before_side_effects`, `isolated_renderer_is_bounded_and_revocable` |

### sdk-messaging-steps

| Scenario | Verification |
| --- | --- |
| Distinguish message audiences | `origins_and_actions`, `streams_and_groups`, `sdk_proactive_webhook_and_cron_use_verified_bindings` |
| Recover delivery once | `keyed_webhook_resumes_on_original_release`, `mixed_delivery_retries_only_failed_recipient` |
| Discover before use | `discovery_and_bounds`, `sdk_discovery_stream_and_inert_preview` |
| Reuse and distinguish a custom step | `stable_identity_and_invalid_assembly`, `one_selected_reply_and_one_assessment_tool` |
| Reject unsafe configuration | `forward_references_and_foreign_surface`, `slack_limits_and_required_controls` |
| Omit a built-in | `one_selected_reply_and_one_assessment_tool`, `call_agent_has_a_scoped_target_and_never_infers_reply` |
| Resume older work | `legacy_gtm_hr_history_reopens_without_sdk_placements`, `reviewed_chat_survives_upgrade_and_delivers_once` |
| Inspect actual step results | `approval_then_replay_has_one_reply`, `runs.test.tsx` |
| Keep active and historical placement identity | `typed_project_preserves_release_and_placement_identity`, `previous_generation_only_approval_retains_the_string_contract` |

### studio-configuration

| Scenario | Verification |
| --- | --- |
| Review a schedule from either side | `authoring-context.test.tsx`, `registered-sources.mts` |
| Follow a channel choice | `authoring-context.test.tsx`, `agent_owned_bindings_preserve_channel_boundaries` |
| Inspect derived memory tools | `authoring-context.test.tsx`, `effective_tools_require_both_policy_and_authority` |
| Identify shared tools and sandboxes | `project-browser.test.tsx`, `project-components.test.ts` |
| Inspect an agent and its workflow | `authoring-context.test.tsx`, `steps.test.ts` |
| Review a shared change | `registered-sources.mts`, `linked-gateway.test.ts`, `reviewed_gtm_diff_matrix`, `definition_placements_topology_and_registration_parity`, `checked_registration_in_an_editable_project_includes_generated_owners` |
| Follow a historical qualification link | `authoring-context.test.tsx`, `reviewed_assessment_resumes_on_its_original_graph_once` |
| Find a qualification workflow | `one_selected_reply_and_one_assessment_tool`, `composition-browser.mjs`, `composition.test.ts` |
| Prevent a renamed inventory | `project-browser.test.tsx`, `composition-browser.mjs` |
| Respect limited access | `project-components.test.ts`, `authoring-context.test.tsx`, `triggeredWorkflows.test.ts` |
