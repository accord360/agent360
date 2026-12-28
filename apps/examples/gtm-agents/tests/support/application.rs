use super::*;
#[path = "publication.rs"]
mod publication;
#[path = "release.rs"]
mod release;
use crate::agent360_src::settings::constants::{DEMO_OWNER, GTM_FLOW, GTM_WEBHOOK, HR_FLOW};
use agent360_sdk::MemoryRunStore;
use agent360_sdk::StorageServices;
use agent360_sdk::{Application, ApplicationConfig, Trigger};
use agent360_sdk::{Invocation, RunStatus};
#[test]
fn typed_project_preserves_release_and_placement_identity() -> Result<()> {
    for approval in [false, true] {
        let config = configuration(Arc::new(MemoryRunStore::default()), approval)?;
        for registration in &config.agents {
            let policy = &registration.agent().policy;
            assert_eq!(policy.short_term_messages, 8);
            assert_eq!(policy.thread_scoped_history, registration.key() == GTM);
            assert!(policy.long_term.is_none() && policy.execution.working.is_none());
        }
        let base = if approval {
            "gtm-agents-demo-approval"
        } else {
            "gtm-agents-demo"
        };
        assert_eq!(config.runtime.release, format!("{base}-v5"));
        let mut graphs = config
            .workflows
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            graphs.remove(workflows::lead_qualification_report::ID),
            crate::agent360_src::project::ENABLE_QUALIFICATION_REPORT
        );
        assert_eq!(
            graphs,
            [
                "batch-follow-up",
                "capacity-plan",
                "demo-follow-up",
                "discount-review",
                GTM_FLOW,
                HR_FLOW,
                "lead-audit",
                "lead-intake",
            ]
            .into()
        );
        assert!(config.recovery.is_empty());
        assert!(config.retired_generation.is_empty());
        assert_eq!(config.generation_only.len(), 2);
        assert!(config.runtime.selected.prior_tools.is_empty());
        let app = Application::from_config(config)?;
        let catalog = app.definitions();
        let entries = app.source_manifest()?.unwrap().entries;
        for (trigger, workflow) in [
            ("daily-capacity", "capacity-plan"),
            ("gtm-webhook", "gtm-flow"),
            ("lead-import", "lead-audit"),
            ("discount-request", "discount-review"),
        ] {
            let key = format!("route/{}", serde_json::json!([trigger, null]));
            assert_eq!(
                catalog[&key].references,
                [format!("trigger/{trigger}"), format!("workflow/{workflow}")]
            );
            for reference in &catalog[&key].references {
                assert!(entries[&key].dependencies.contains(reference));
            }
        }
        for (flow, agent) in [(GTM_FLOW, GTM), (HR_FLOW, HR)] {
            let key = format!("step/{}", json!([flow, "generate-response"]));
            let step = &catalog[&key];
            assert_eq!(step.config["approval"], approval && agent == GTM);
            assert_eq!(step.config["effect"], "Reconcile");
            assert_eq!(step.references, [format!("agent/{agent}")]);
            assert!(
                entries[&key]
                    .dependencies
                    .contains("step-definition/generate-response")
            );
            assert!(
                entries[&key].files[0]
                    .owners
                    .contains(&format!("workflow/{flow}"))
            );
            assert_eq!(
                app.step_schema_key(&step.id).unwrap(),
                r#"step-schema/["shared","Generate Response","1"]"#
            );
        }
        assert!(
            entries["agent/gtm"]
                .dependencies
                .contains("processor/lead-qualification")
        );
        assert!(
            !entries["agent/hr"]
                .dependencies
                .contains("processor/lead-qualification")
        );
        assert!(!catalog.contains_key(r#"agent-tool/["hr","qualify_lead"]"#));
        assert!(!catalog.contains_key(r#"binding/["hr","slack"]"#));
        for (agent, scoped) in [("gtm", true), ("hr", false)] {
            let id = format!("memory-policy/{agent}-memory");
            let entry = &entries[&id];
            assert!(entry.dependencies.contains("storage/primary"));
            let fields = &entry.schema["properties"];
            assert_eq!(fields["history"]["const"], 8);
            assert_eq!(fields["thread_scoped"]["const"], scoped);
            assert_eq!(fields["write_after_reply"]["const"], false);
            assert!(fields["semantic_limit"]["const"].is_null());
            assert!(
                entries[&format!("agent/{agent}")]
                    .dependencies
                    .contains(&id)
            );
        }
        let storage = &entries["storage/primary"];
        assert!(storage.writer.is_some());
        let fields = &storage.schema["properties"];
        for role in ["runs", "conversations", "memory", "slack"] {
            assert_eq!(fields["roles"]["const"][role], "primary");
        }
        assert_eq!(fields["artifact_retention_seconds"]["const"], 900);
        assert!(!storage.schema.to_string().contains("password"));
        assert!(entries["fixtures/models"].read_only.is_some());
        assert_eq!(
            entries["trigger/daily-capacity"].writer,
            Some(agent360_sdk::SourceWriter::Rust)
        );
    }
    Ok(())
}

#[test]
fn compiled_declaration_matches_checkout_and_rejects_stale_evidence() -> Result<()> {
    let project = inspect_project(&ModelBinding::Fixture, false)?;
    let storage = project.storage_requirements().unwrap();
    assert!(storage.memory && storage.conversations);
    let index = project.check_sources(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))?;
    for (key, file) in [
        ("model-choice/flash-lite", "model_profiles/flash_lite.rs"),
        ("memory-policy/hr-memory", "memory/hr_memory.rs"),
        ("memory-policy/gtm-memory", "memory/gtm_memory.rs"),
        ("storage/primary", "storage/primary.rs"),
        ("workspace/lead-reports", "workspaces/lead_reports.rs"),
        ("sandbox/report-builder", "workspaces/lead_reports.rs"),
        ("workspace/draft-files", "workspaces/draft_files.rs"),
        ("sandbox/draft-checks", "workspaces/draft_files.rs"),
        ("surface/web", "channels/web.rs"),
        ("surface/slack", "channels/slack.rs"),
        (
            "processor/lead-qualification",
            "processors/lead_qualification.rs",
        ),
        (
            "continuation/verified-follow-up",
            "processors/verified_follow_up.rs",
        ),
        ("trigger/daily-capacity", "triggers/daily_capacity.rs"),
        ("trigger/gtm-webhook", "triggers/gtm_webhook.rs"),
    ] {
        assert_eq!(index.components[key], [format!("src/agent360_src/{file}")]);
    }
    let pairs = [
        ("daily-capacity", "capacity-plan"),
        ("discount-request", "discount-review"),
        ("gtm-webhook", "gtm-flow"),
        ("lead-import", "lead-audit"),
    ];
    assert_eq!(project.triggered_workflows().collect::<Vec<_>>(), pairs);
    assert!(!index.components.contains_key("registration/triggers"));
    assert_eq!(
        index.components["trigger-preset/slack-message"],
        ["src/agent360_src/channels/slack.rs"]
    );
    for (id, _) in pairs {
        let key = format!("route/{}", json!([id, null]));
        assert_eq!(index.components[&key], ["src/agent360_src/project.rs"]);
        assert_eq!(
            index.writers[&format!("trigger/{id}")],
            agent360_sdk::SourceWriter::Rust
        );
    }
    let mut evidence = compiled_hashes()?;
    assert_eq!(index.digests, evidence);
    assert!(project.compiled_sources(&evidence).is_ok());
    evidence.remove("src/agent360_src/agents/hr.rs");
    assert!(project.compiled_sources(&evidence).is_err());
    Ok(())
}

#[test]
fn showcase_runs_locally() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let daily = app.tick(32400)?;
    assert_eq!(daily.len(), 1);
    assert_eq!(daily[0].run.output.as_ref().unwrap()["slots"], 18);
    let id = &daily[0].run.id;
    let (trace, record) = app.studio_trace(&VerifiedCaller::new("scheduler")?, id)?;
    assert!(trace.is_some());
    assert_eq!(record["workflow"], "capacity-plan");
    assert!(!record["events"].as_array().unwrap().is_empty());
    assert!(
        app.studio_trace(&VerifiedCaller::new("outsider")?, id)
            .is_err()
    );
    assert!(app.tick(32400)?.is_empty());
    for key in ["workflow/capacity-plan", "workflow/lead-audit"] {
        let output = app.studio_test(key, app.studio_test_input(key).unwrap().clone(), 0)?;
        if key.ends_with("audit") {
            assert_eq!(output["invalid"], 1);
            assert_eq!(output["rows"][1]["index"], 1);
        }
    }
    let run = |flow, id, value| app.run_workflow(flow, id, value, Invocation::default());
    assert_eq!(
        run("lead-audit", "empty", json!([]))?.status,
        RunStatus::Failed
    );
    assert_eq!(
        run("discount-review", "small", json!({"percent":10}))?
            .output
            .unwrap()["approved_by"],
        "policy"
    );
    assert_eq!(
        run("discount-review", "large", json!({"percent":15}))?.status,
        RunStatus::WaitingForApproval
    );
    app.decide(
        "large",
        "main/1:approve-discount",
        &VerifiedCaller::new(DEMO_OWNER)?,
        true,
    )?;
    assert_eq!(
        app.resume_workflow("large")?.output.unwrap()["approved_by"],
        "reviewer"
    );
    Ok(())
}
use std::sync::Arc;

fn configuration(store: Arc<MemoryRunStore>, require_approval: bool) -> Result<LaunchConfig> {
    let services = StorageServices::shared(store, false);
    let report = ENABLE_QUALIFICATION_REPORT
        .then(|| {
            workflows::lead_qualification_report::Resources::offline_for_publication(
                &services, true,
            )
        })
        .transpose()?;
    let mut config = ApplicationConfig::new(services.run_store);
    config.conversation_store = services.conversation_store;
    config.memory_store = services.memory_store;
    configure_runtime(
        inventory()?,
        &mut config,
        report,
        require_approval,
        ModelBinding::Fixture,
    )?;
    Ok(config)
}
use serde_json::json;
#[test]
fn for_each_calls_real_follow_up_with_distinct_child_ids() -> Result<()> {
    let mut cfg = configuration(Arc::new(MemoryRunStore::default()), false)?;
    cfg.runtime.linked_sources = true;
    let app = Application::from_config(cfg)?;
    let run = app.run_workflow(
        "batch-follow-up",
        "batch",
        json!(["first", "second", "first"]),
        Invocation::default(),
    )?;
    let output = run.output.unwrap();
    for (i, text) in ["first", "second", "first"].iter().enumerate() {
        assert_eq!(output[i]["index"], i);
        assert!(output[i]["output"].as_str().unwrap().contains(text));
        let child = app.graph_run(&format!("batch/main/0:reviews/item:{i}/0:plan-review"))?;
        assert_eq!(child.status, RunStatus::Succeeded);
        assert_eq!(child.context.release_pin, run.context.release_pin);
    }
    Ok(())
}
#[test]
fn studio_test_reports_keep_visits_and_agent_loops_separate_from_payloads() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let report =
        app.studio_test_report("workflow/capacity-plan", json!({"scheduled_at":32400}), 0)?;
    assert_eq!(report["output"]["slots"], 18);
    let flow = &report["flow"];
    assert_eq!(flow["graph"]["nodes"].as_array().unwrap().len(), 4);
    let visits: Vec<_> = flow["visits"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["node"] == "days-remaining")
        .collect();
    assert_eq!(visits.len(), 6);
    assert_eq!(visits[0]["targets"], json!(["estimate-day"]));
    assert_eq!(visits[5]["targets"], json!(["total-capacity"]));
    assert!(!flow.to_string().contains("scheduled_at"));
    let failed = app.studio_test_report("workflow/capacity-plan", json!({}), 0)?;
    assert_eq!(failed["failed"], true);
    assert_eq!(failed["flow"]["status"], "failed");
    assert!(failed.get("output").is_none());
    let agent = app.studio_test_report("agent/hr", json!("Private test input"), 0)?;
    assert_eq!(agent["flow"]["loops"][0]["agent"], "hr");
    assert!(!agent["flow"].to_string().contains("Private test input"));
    assert!(app.studio_test_report("agent/hr", json!("x"), 1).is_err());
    Ok(())
}

#[test]
fn studio_tests_use_authorized_registered_targets() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    for key in [
        "agent/hr",
        "model/hr",
        "tool/qualify_lead",
        "tool/plan_agent360_pilot",
        "workflow/demo-follow-up",
    ] {
        let input = app.studio_test_input(key).unwrap().clone();
        let output = app.studio_test(key, input.clone(), 0)?;
        if key == "tool/plan_agent360_pilot" {
            assert_eq!(output["fit"], "pilot");
            assert!(output["pass_if"].as_str().unwrap().contains("counter"));
        } else {
            assert!(output.is_string() || output["estimated_monthly_usd"] == 300);
        }
        assert!(app.studio_test(key, input, 1).is_err());
        assert!(app.studio_test(key, json!(null), 0).is_err());
    }
    for key in [
        "workflow/lead-intake",
        "workflow/notification-batch",
        "tool/missing",
        "model/unknown",
    ] {
        assert!(app.studio_test(key, json!("demo"), 0).is_err());
    }
    Ok(())
}
#[test]
fn source_defaults_are_validated_and_apply_to_all_registrations() -> Result<()> {
    let build = |schema| {
        let mut c = configuration(Arc::new(MemoryRunStore::default()), false)?;
        c.runtime.source_defaults.insert(
            r#"step-schema/["shared","internal-draft","1"]"#.into(),
            json!({"input_schema":schema,"output_schema":null}),
        );
        c.runtime
            .source_defaults
            .insert(r#"binding/["gtm","web"]"#.into(), json!({"enabled":false}));
        Application::from_config(c)
    };
    assert!(build(json!({"type":"object"})).is_err());
    let app = build(json!({"type":"string","minLength":5}))?;
    let s = app.snapshot(None)?;
    assert_eq!(
        s.components[r#"binding/["gtm","web"]"#].config["enabled"],
        false
    );
    for flow in ["lead-intake", "demo-follow-up"] {
        assert!(
            app.check_step(&s, flow, "internal-draft", "input_schema", &json!("tiny"))
                .is_err()
        );
    }
    Ok(())
}
#[test]
fn lead_pipeline_routes_and_executes_nested_follow_up() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    for (id, budget, expected) in [
        ("lead-ready", 300, "Demo agenda"),
        ("lead-nurture", 299, "Review budget"),
    ] {
        let run = app.run_workflow(
            "lead-intake",
            id,
            json!({"company":"Acme","seats":12,"monthly_budget_usd":budget}),
            Invocation::default(),
        )?;
        assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
        let result = run.output.unwrap();
        let text = result.as_str().unwrap();
        assert!(
            text.starts_with("Internal draft") && text.contains(expected) && text.contains("Acme"),
            "{text}"
        );
        let assessments = run
            .steps
            .values()
            .filter(|s| s.node == "qualify-lead")
            .collect::<Vec<_>>();
        assert_eq!(assessments.len(), 1);
        assert_eq!(assessments[0].attempts, 1);
        assert_eq!(
            assessments[0].output.as_ref().unwrap()["qualified"],
            budget == 300
        );
        assert!(app.graph_run(&format!("{id}/main/0:qualify-lead")).is_err());
        if budget == 300 {
            assert!(text.contains("Verified GTM qualification"));
        }
    }
    Ok(())
}

#[test]
fn catalog_covers_registered_gtm_components_and_excludes_private_settings() -> Result<()> {
    let mut config = configuration(Arc::new(MemoryRunStore::default()), false)?;
    config.runtime.operators.insert("private-operator".into());
    config
        .runtime
        .studio_tests
        .insert("agent/gtm".into(), json!("private-fixture"));
    let mut keys = Vec::new();
    for registration in &config.agents {
        for kind in ["agent", "prompt", "memory", "model"] {
            keys.push(format!("{kind}/{}", registration.key()));
        }
        for surface in &registration.agent().policy.surfaces {
            keys.push(format!("binding/{}", json!([registration.key(), surface])));
        }
    }
    for (flow, graph) in &config.workflows {
        keys.push(format!("workflow/{flow}"));
        for node in graph.nodes.keys() {
            keys.push(format!("step/{}", json!([flow, node])));
        }
    }
    for route in &config.triggered_workflows {
        keys.push(format!("route/{}", json!([route.trigger, route.target])));
    }
    keys.extend(
        config
            .providers
            .iter()
            .map(|(id, _)| format!("provider/{id}")),
    );
    keys.extend(
        config
            .notification_sinks
            .iter()
            .flat_map(|(id, _)| [format!("notification/{id}"), format!("delivery/{id}")]),
    );
    let app = Application::from_config(config)?;
    keys.extend(app.tool_keys().map(|id| format!("tool/{id}")));
    keys.extend(app.surface_keys().map(|id| format!("surface/{id}")));
    keys.extend(app.trigger_keys().map(|id| format!("trigger/{id}")));
    let catalog = app.snapshot(None)?.components;
    assert_eq!(app.messaging_definitions().len(), 3);
    assert_eq!(
        catalog
            .keys()
            .filter(|k| k.starts_with("workflow/"))
            .count(),
        8
    );
    for name in [
        "notification-batch",
        "notification-delivery",
        "sdk.notify-group.notification-test",
        "sdk.delivery.slack-notifications",
    ] {
        assert!(app.workflow(name).is_err());
        assert!(!catalog.keys().any(|key| key.contains(name)));
        assert!(
            app.run_workflow(name, "forbidden", json!({}), Invocation::default())
                .is_err()
        );
    }
    assert_eq!(
        catalog["trigger/notification-test"].config["builtin"],
        "sdk.notify-group"
    );
    for flow in [GTM_FLOW, HR_FLOW] {
        for node in ["generate-response", "reply"] {
            assert!(catalog.contains_key(&format!("step/{}", json!([flow, node]))));
        }
        assert!(!catalog.contains_key(&format!("step/{}", json!([flow, "answer"]))));
    }
    for key in keys {
        assert!(catalog.contains_key(&key), "{key}");
    }
    for (key, d) in &catalog {
        assert_eq!(key, &d.key());
        assert_eq!(d.schema["type"], "object");
        for edge in &d.references {
            assert!(catalog.contains_key(edge), "{key} -> {edge}");
        }
    }
    assert!(!json!(catalog).to_string().contains("private-"));
    Ok(())
}

#[test]
fn studio_source_paths_resolve_for_registered_components() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let catalog = app.snapshot(None)?.components;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = app.source_manifest()?.unwrap();
    assert_eq!(manifest, app.source_manifest()?.unwrap());
    assert_eq!(manifest.project, APPLICATION_KEY);
    for key in catalog.keys() {
        assert!(manifest.entries[key].registered);
    }
    for (key, entry) in &manifest.entries {
        assert!(entry.read_only.is_some() || entry.writer.is_some());
        for file in &entry.files {
            assert!(
                root.join(&file.path).is_file() && file.owners.contains(key),
                "{key}"
            );
        }
    }
    assert!(manifest.entries["trigger/user-message"].read_only.is_some());
    assert!(
        manifest.entries["configuration/defaults"].schema["properties"]["agent/gtm"]["default"]
            ["max_model_calls"]
            .is_number()
    );
    assert!(
        manifest.entries["configuration/defaults"].files[0]
            .owners
            .contains("agent/hr")
    );
    assert!(
        manifest.entries["step/[\"gtm-flow\",\"generate-response\"]"].files[0]
            .owners
            .len()
            >= 2
    );
    Ok(())
}

#[test]
#[ignore = "requires Node 24 and Git for the Studio writer integration"]
fn review_compiled_sources_in_studio() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let sources = app.source_manifest()?.unwrap();
    let mut child = std::process::Command::new("node")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../studio-web"))
        .arg("tests/registered-sources.mts")
        .env("AGENT360_TEST_SOURCES", "stdin")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("start Studio writer integration");
    serde_json::to_writer(child.stdin.take().unwrap(), &sources).unwrap();
    assert!(child.wait().unwrap().success());
    Ok(())
}
#[test]
fn agent_owned_bindings_preserve_channel_boundaries() -> Result<()> {
    let config = configuration(Arc::new(MemoryRunStore::default()), false)?;
    assert_eq!(config.surfaces.len(), 2);
    let app = Application::from_config(config)?;
    assert!(app.has_chat_triggered_workflow(GTM, WEB, USER_MESSAGE));
    assert!(app.has_chat_triggered_workflow(GTM, SLACK, USER_MESSAGE));
    assert!(app.has_chat_triggered_workflow(HR, WEB, USER_MESSAGE));
    assert!(!app.has_chat_triggered_workflow(HR, SLACK, USER_MESSAGE));
    let denied = app.dispatch(
        agent360_sdk::IncomingEvent {
            trigger: USER_MESSAGE.into(),
            event_id: "denied".into(),
            target: Some(HR.into()),
            surface: Some(SLACK.into()),
            thread: Some("thread".into()),
            conversation: None,
            payload: json!("What is the leave policy?"),
        },
        &VerifiedCaller::new(DEMO_OWNER)?,
        None,
    );
    assert_eq!(
        denied.err().unwrap().0,
        "agent has not enabled this surface"
    );
    Ok(())
}

#[test]
fn simultaneous_gtm_replies_stay_on_the_originating_thread() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    slack_fixture::bind_fixture(&app, &caller)?;
    let send = |surface: &str, thread: &str, id: &str, company: &str| {
        app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: id.into(),
                target: Some(GTM.into()),
                surface: Some(surface.into()),
                thread: Some(if surface == SLACK {
                    json!([FIXTURE_WORKSPACE, "D1", thread]).to_string()
                } else {
                    thread.into()
                }),
                conversation: None,
                payload: json!(format!(
                    "Qualify {company}: 30 seats and USD 1200 monthly budget."
                )),
            },
            &caller,
            None,
        )
    };
    let (web, slack) = std::thread::scope(|scope| {
        let web = scope.spawn(|| send(WEB, "shared", "web-1", "Acme"));
        let slack = send(SLACK, "shared", "slack-1", "Globex");
        (web.join().unwrap(), slack)
    });
    let (web, slack) = (web?, slack?);
    assert_ne!(web.conversation, slack.conversation);
    for (turn, own, other) in [(&web, "Acme", "Globex"), (&slack, "Globex", "Acme")] {
        let history = app.conversation(&caller, turn.conversation.as_deref().unwrap())?;
        let replies: Vec<_> = history
            .messages
            .iter()
            .filter(|m| m.author == GTM)
            .collect();
        assert_eq!(replies.len(), 1);
        let reply = replies[0].content["text"].as_str().unwrap();
        assert!(reply.contains(own) && !reply.contains(other), "{reply}");
    }
    assert_eq!(
        send(SLACK, "shared", "slack-2", "Globex")?.conversation,
        slack.conversation
    );
    assert_ne!(
        send(SLACK, "another", "slack-3", "Globex")?.conversation,
        slack.conversation
    );
    Ok(())
}

#[test]
fn keyed_webhook_resumes_on_original_release() -> Result<()> {
    use agent360_sdk::{DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink};
    use std::sync::Mutex;
    #[derive(Default)]
    struct Sink(Mutex<Vec<DeliveryRequest>>, std::sync::atomic::AtomicBool);
    impl DeliverySink for Sink {
        fn send(&self, r: &DeliveryRequest, _: &Invocation) -> Result<DeliveryOutcome> {
            if r.content["external_user"] == "bob"
                && !self.1.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                return Ok(DeliveryOutcome::Retryable {
                    message: "fixture rate limit".into(),
                    retry_at_unix_ms: None,
                });
            }
            let mut sends = self.0.lock().unwrap();
            sends.push(r.clone());
            let id = sends.len().to_string();
            let thread = json!([
                FIXTURE_WORKSPACE,
                format!("D{}", r.content["external_user"]),
                id
            ])
            .to_string();
            Ok(DeliveryOutcome::Delivered {
                receipt: DeliveryReceipt {
                    id,
                    metadata: json!({"thread_ref":thread}),
                },
            })
        }
    }
    let path = std::env::temp_dir().join(format!(
        "notification-restart-{}-{}.sqlite",
        std::process::id(),
        agent360_sdk::unix_time_ms()
    ));
    let open = |file: &std::path::Path| -> Result<LaunchConfig> {
        let services =
            StorageServices::shared(Arc::new(agent360_sdk::SqliteStore::open(file)?), true);
        let mut config = ApplicationConfig::new(services.run_store);
        config.conversation_store = services.conversation_store;
        config.memory_store = services.memory_store;
        configure(&mut config, false, ModelBinding::Fixture)?;
        Ok(config)
    };
    let config = open(&path)?;
    let mut app = Application::from_config(config)?;
    let sink = Arc::new(Sink::default());
    app.bind_notification_transport(GTM, SLACK, FIXTURE_WORKSPACE, sink.clone())?;
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    let mut items = vec![];
    for name in ["alice", "bob"] {
        let recipient = app
            .bind_surface_user(&VerifiedCaller::new(name)?, SLACK, FIXTURE_WORKSPACE, name)?
            .user_id;
        items.push(json!({"key":name,"input":{"recipient":recipient,"content":{"conversation":{"kind":"new"},"text":name}}}));
    }
    let event = agent360_sdk::IncomingEvent {
        trigger: "notification-test".into(),
        event_id: "batch".into(),
        target: None,
        surface: None,
        thread: None,
        conversation: None,
        payload: json!({"items":items}),
    };
    let mut bad = event.clone();
    bad.event_id = "denied".into();
    assert_eq!(
        app.dispatch(bad, &VerifiedCaller::new("other")?, None)?
            .run
            .status,
        RunStatus::Failed
    );
    let mut duplicate = event.clone();
    duplicate.event_id = "duplicate".into();
    duplicate.payload["items"][1]["input"]["recipient"] =
        duplicate.payload["items"][0]["input"]["recipient"].clone();
    assert_eq!(
        app.dispatch(duplicate, &caller, None)?.run.status,
        RunStatus::Failed
    );
    let mut existing = event.clone();
    existing.event_id = "wrong-thread".into();
    existing.payload["items"][1]["input"]["content"]["conversation"] =
        json!({"kind":"existing","conversation_id":"old"});
    assert_eq!(
        app.dispatch(existing, &caller, None)?.run.status,
        RunStatus::Failed
    );
    assert!(sink.0.lock().unwrap().is_empty());
    let first = app.dispatch(event.clone(), &caller, None)?;
    assert_eq!(first.run.status, RunStatus::Paused, "{:?}", first.run);
    // Run the original worker until the first recipient is acknowledged.
    app.resume_pending()?;
    assert_eq!(sink.0.lock().unwrap().len(), 1);
    let old_children = app.child_runs(&first.run.id, &caller, 0, 10)?.children;
    drop(app);
    // All handles are closed. Reopen a physical restore with only its
    // original release and no bound transport or background worker.
    let restore = path.with_extension("restore.sqlite");
    std::fs::copy(&path, &restore).unwrap();
    {
        let original = open(&restore)?;
        let snapshot = Application::from_config(original)?;
        let saved = snapshot.graph_run(&first.run.id)?;
        assert_eq!(saved.release, first.run.release);
        assert_eq!(saved.context.caller, first.run.context.caller);
        assert_eq!(
            saved.context.trigger_event_id,
            first.run.context.trigger_event_id
        );
        assert_eq!(
            saved.context.triggered_workflow_id,
            first.run.context.triggered_workflow_id
        );
        assert_eq!(
            snapshot
                .child_runs(&saved.id, &caller, 0, 10)?
                .children
                .len(),
            2
        );
    }
    std::fs::remove_file(restore).unwrap();
    {
        let db = agent360_sdk::SqliteStore::open(&path)?;
        exercise_port(&db, &first.run.context.application, false, true)?;
        assert_eq!(sink.0.lock().unwrap().len(), 1);
    }
    let mut reopened = Application::from_config(open(&path)?)?;
    reopened.bind_notification_transport(GTM, SLACK, FIXTURE_WORKSPACE, sink.clone())?;
    reopened.resume_pending()?;
    let children = reopened.child_runs(&first.run.id, &caller, 0, 10)?.children;
    assert_eq!(children.len(), 2);
    for prior in &old_children {
        let now = children.iter().find(|c| c.key == prior.key).unwrap();
        assert_eq!(now.run_id, prior.run_id);
        assert_eq!(now.status, prior.status);
        let child = reopened.graph_run(&now.run_id)?;
        assert_eq!(child.context.caller, first.run.context.caller);
        assert_eq!(child.context.parent_run.as_ref(), Some(&first.run.id));
    }
    let failed = children
        .iter()
        .find(|c| c.status == RunStatus::Failed)
        .expect("retryable recipient");
    assert_eq!(failed.key, "bob");
    let success = children
        .iter()
        .find(|c| c.status == RunStatus::Succeeded)
        .unwrap();
    assert_eq!(success.key, "alice");
    let sent = reopened.graph_run(&success.run_id)?;
    assert_eq!(sent.workflow, "sdk.delivery.slack-notifications");
    assert_eq!(sent.release, first.run.release);
    assert!(
        reopened
            .retry_child(
                &first.run.id,
                &failed.run_id,
                &VerifiedCaller::new("other")?
            )
            .is_err()
    );
    assert!(
        reopened
            .retry_child(&first.run.id, &success.run_id, &caller)
            .is_err()
    );
    reopened.retry_child(&first.run.id, &failed.run_id, &caller)?;
    reopened.resume_pending()?;
    assert_eq!(reopened.graph_run(&success.run_id)?.output, sent.output);
    for _ in 0..2 {
        let run = reopened.dispatch(event.clone(), &caller, None)?.run;
        assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run);
        assert_eq!(run.id, first.run.id);
        assert_eq!(run.release, first.run.release);
        assert_eq!(
            run.context.triggered_workflow_id,
            first.run.context.triggered_workflow_id
        );
        assert_eq!(run.version, "1");
        assert_eq!(run.workflow, "sdk.notify-group.notification-test");
        let result = run.output.unwrap();
        for i in 0..2 {
            let child = &result["children"][i];
            assert_eq!(child["content"]["text"], child["key"]);
            assert!(child["content"]["a2ui"].is_array());
        }
    }
    drop(reopened);
    std::fs::remove_file(path).unwrap();
    let sends = sink.0.lock().unwrap();
    assert_eq!(sends.len(), 2);
    assert_ne!(sends[0].recipient, sends[1].recipient);
    assert_ne!(
        sends[0].content["conversation_id"],
        sends[1].content["conversation_id"]
    );
    Ok(())
}
#[test]
fn reviewed_chat_survives_restart_and_delivers_once() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let config = configuration(store.clone(), true)?;
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    let event = agent360_sdk::IncomingEvent {
        trigger: USER_MESSAGE.into(),
        event_id: "review".into(),
        target: Some(GTM.into()),
        surface: Some(WEB.into()),
        thread: Some("review".into()),
        conversation: None,
        payload: json!("Hello"),
    };
    let waiting = Application::from_config(config)?.dispatch(event.clone(), &caller, None)?;
    assert_eq!(waiting.run.status, RunStatus::WaitingForApproval);
    assert_eq!(waiting.messages.len(), 1);
    exercise_port(
        store.as_ref(),
        &waiting.run.context.application,
        true,
        false,
    )?;
    let app = Application::from_config(configuration(store, true)?)?;
    app.decide(&waiting.run.id, "main/1:generate-response", &caller, true)?;
    app.resume_workflow(&waiting.run.id)?;
    for _ in 0..2 {
        let turn = app.dispatch(event.clone(), &caller, None)?;
        assert_eq!(turn.messages.len(), 2);
        assert_eq!(turn.run.status, RunStatus::Succeeded);
        let content = &turn.run.steps["main/2:reply"].output.as_ref().unwrap()["content"];
        assert_eq!(
            content["text"],
            turn.run.steps["main/1:generate-response"]
                .output
                .clone()
                .unwrap()
        );
        assert_eq!(content["a2ui"], turn.messages[1].content["a2ui"]);
        assert!(content["a2ui"].is_array());
    }
    Ok(())
}
#[test]
fn graphs_keep_their_answer_step_and_review_policy() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let app = Application::from_config(configuration(store, true)?)?;
    let gtm = app.run_workflow(
        GTM_FLOW,
        "gtm-review",
        json!("Qualify Acme: 30 seats and USD 1200 monthly budget."),
        Invocation::default(),
    )?;
    assert_eq!(gtm.status, RunStatus::WaitingForApproval);
    assert_eq!(gtm.release, "gtm-agents-demo-approval-v5");
    assert_eq!(gtm.version, "4-generation");
    let step_key = "main/1:generate-response";
    let step = &app.graph_run("gtm-review")?.steps[step_key];
    assert_eq!(step.node, "generate-response");
    assert_eq!(step.version, "1");
    assert_eq!(step.approval.as_ref().unwrap().reviewer, DEMO_OWNER);

    let hr = app.run_workflow(
        HR_FLOW,
        "hr-answer",
        json!("What is the leave policy?"),
        Invocation::default(),
    )?;
    assert_eq!(hr.status, RunStatus::Succeeded);
    assert_eq!(
        hr.output,
        Some(json!("Offline HR: What is the leave policy?"))
    );
    assert_eq!(hr.steps[step_key].node, "generate-response");
    assert_eq!(hr.steps[step_key].version, step.version);
    assert!(hr.steps[step_key].approval.is_none());
    Ok(())
}

#[test]
fn chat_intake_asks_only_missing_details_and_preserves_scoped_user_facts() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let app = Application::from_config(configuration(store, false)?)?;
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    slack_fixture::bind_fixture(&app, &caller)?;
    let send = |id: &str, thread: &str, text: &str| {
        app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: id.into(),
                target: Some(GTM.into()),
                surface: Some(SLACK.into()),
                thread: Some(json!([FIXTURE_WORKSPACE, "D1", thread]).to_string()),
                conversation: None,
                payload: json!(text),
            },
            &caller,
            None,
        )
    };
    let answer = |result: &agent360_sdk::DispatchResult| {
        result
            .messages
            .iter()
            .find(|m| m.author == GTM)
            .unwrap()
            .content["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let capabilities = send("caps", "form", "What can you do?")?;
    assert!(answer(&capabilities).contains("monthly USD budget"));
    let qualified = send(
        "form-1",
        "form",
        "Northwind Labs\nSeats - 100\nBudget - 5000 USD",
    )?;
    assert!(answer(&qualified).contains("2500"));
    let accepted = send("form-yes", "form", "Yes please")?;
    let agenda = answer(&accepted);
    assert!(
        agenda.contains("Internal demo agenda for Northwind Labs"),
        "expected the verified agenda"
    );
    assert!(agenda.contains("2500") && agenda.contains("100 seats"));
    let recap = send("form-recap", "form", "What was the estimate?")?;
    assert!(answer(&recap).contains("2500"));
    let conversation = app.conversation(&caller, accepted.conversation.as_deref().unwrap())?;
    let history = serde_json::to_value(&conversation.history).unwrap();
    assert_eq!(
        history
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry["kind"] == "tool")
            .count(),
        1
    );
    let wrong = VerifiedCaller::new("another-operator")?;
    assert!(app.conversation(&wrong, &conversation.id).is_err());
    let isolated_yes = send("form-isolated", "other", "Yes please")?;
    assert!(!answer(&isolated_yes).contains("2500"));
    let correction = send("form-change", "form", "What if we need 150 seats?")?;
    assert!(answer(&correction).contains("reassess"));
    assert!(!answer(&correction).contains("2500"));
    let stale = send("form-stale", "form", "Yes please")?;
    assert!(!answer(&stale).contains("2500"));
    let negative = send(
        "form-decline",
        "small",
        "Qualify SmallCo: 3 seats and USD 10 monthly budget",
    )?;
    assert!(answer(&negative).contains("not qualified"));
    let review = send("form-review", "small", "Yes, please!")?;
    assert!(answer(&review).contains("Internal review for SmallCo"));
    assert!(!answer(&review).contains("demo agenda"));
    let unrelated = send("new-topic", "small", "What can you do?")?;
    assert!(!answer(&unrelated).contains("SmallCo"));
    assert!(!answer(&send("after-topic", "small", "Yes")?).contains("SmallCo"));
    let linked = send(
        "form-link",
        "base",
        "Qualify Alpine: 20 seats and USD 600 monthly budget",
    )?;
    app.link_surface(
        &caller,
        linked.conversation.as_deref().unwrap(),
        SLACK,
        &json!([FIXTURE_WORKSPACE, "D1", "linked"]).to_string(),
    )?;
    assert!(!answer(&send("form-other", "linked", "Yes please")?).contains("Alpine"));
    let isolated = send(
        "form-2",
        "unrelated",
        "Northwind Labs\nSeats - 100\nBudget - 5000 USD",
    )?;
    assert!(answer(&isolated).contains("monthly budget"));
    let first = send("intake-1", "intake", "Qualify Acme")?;
    assert!(answer(&first).contains("seat count"));
    assert!(answer(&first).contains("monthly budget"));
    let partial = send("intake-2", "intake", "50 seats")?;
    assert!(!answer(&partial).contains("seat count"));
    assert!(answer(&partial).contains("monthly budget"));
    let complete = send("intake-3", "intake", "USD 5,000 monthly budget")?;
    assert!(answer(&complete).contains("1250"));
    assert!(answer(&complete).contains("Acme"));
    let separate = send("intake-4", "another-thread", "Qualify Acme")?;
    assert!(answer(&separate).contains("seat count"));
    let new_company = send("intake-5", "intake", "Qualify Beta")?;
    assert!(answer(&new_company).contains("seat count"));
    assert!(answer(&new_company).contains("monthly budget"));
    Ok(())
}

#[test]
fn validates_category_entries_at_assembly() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let mut config = configuration(Arc::clone(&store), false)?;
    config.triggers.push((GTM_WEBHOOK.into(), Trigger::Webhook));
    let Err(error) = Application::from_config(config) else {
        panic!("duplicate trigger was accepted");
    };
    assert!(error.to_string().contains("duplicate"));

    let mut config = configuration(store, false)?;
    config.workflows.clear();
    let Err(error) = Application::from_config(config) else {
        panic!("triggered workflow referencing a missing workflow was accepted");
    };
    assert!(error.to_string().contains("workflow"));
    Ok(())
}

// Populate through the original direct adapter boundary, reopen through the actual
// launcher, then verify both the policy view and the original Slack receipt.
#[test]
fn storage_upgrade_sqlite() -> Result<()> {
    let path = std::env::temp_dir().join(format!("a360-upgrade-{}.sqlite", std::process::id()));
    let values = std::collections::BTreeMap::from([(
        "AGENT360_EXAMPLE_DB".into(),
        path.to_str().unwrap().to_owned(),
    )]);
    storage_upgrade(values, || {
        Ok(StorageServices::shared(
            Arc::new(agent360_sdk::SqliteStore::open(&path)?),
            true,
        ))
    })?;
    std::fs::remove_file(path).unwrap();
    Ok(())
}
#[test]
#[ignore = "requires an isolated disposable PostgreSQL database"]
fn storage_upgrade_postgres() -> Result<()> {
    let host = std::env::var("AGENT360_TEST_PG_HOST").unwrap();
    let password = std::env::var("AGENT360_TEST_PG_PASSWORD").unwrap();
    let database = std::env::var("AGENT360_TEST_PG_DATABASE").unwrap();
    let values = std::collections::BTreeMap::from([
        ("AGENT360_EXAMPLE_POSTGRES_HOST".into(), host.clone()),
        ("AGENT360_EXAMPLE_POSTGRES_DB".into(), database.clone()),
        (
            "AGENT360_EXAMPLE_POSTGRES_PASSWORD".into(),
            password.clone(),
        ),
    ]);
    storage_upgrade(values, || {
        Ok(StorageServices::shared(
            Arc::new(agent360_sdk::PostgresStore::connect_local_with_credentials(
                &host, &database, "agent360", &password,
            )?),
            true,
        ))
    })
}

fn storage_upgrade(
    mut vars: std::collections::BTreeMap<String, String>,
    legacy: impl Fn() -> Result<StorageServices>,
) -> Result<()> {
    use agent360_sdk::{
        outgoing::slack_web::{SlackReplyStatus, SlackWebDelivery},
        settings::SettingOverrides,
    };
    let key = format!(
        "{}/replies",
        json!(["agent360.slack", APPLICATION_KEY, SLACK, FIXTURE_WORKSPACE])
    );
    let open = |services: StorageServices| {
        let mut config = ApplicationConfig::new(services.run_store);
        config.conversation_store = services.conversation_store;
        config.memory_store = services.memory_store;
        configure(&mut config, true, ModelBinding::Fixture)?;
        Application::from_config(config)
    };
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    let (expected, histories) = {
        let old = legacy()?;
        old.slack_store.as_ref().unwrap().compare_exchange(
            &key,
            "receipt",
            None,
            json!(SlackReplyStatus::Sent),
        )?;
        let app = open(old)?;
        let run = app.run_workflow(
            GTM_FLOW,
            "review-pending",
            json!("Qualify Synthetic: 12 seats and USD 600 monthly budget."),
            Invocation {
                caller: DEMO_OWNER.into(),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::WaitingForApproval);
        let mut histories = vec![];
        for agent in [GTM, HR] {
            let turn = app.dispatch(
                agent360_sdk::IncomingEvent {
                    trigger: USER_MESSAGE.into(),
                    event_id: format!("test-{agent}"),
                    target: Some(agent.into()),
                    surface: Some(WEB.into()),
                    thread: Some("same".into()),
                    conversation: None,
                    payload: json!(format!("hello {agent}")),
                },
                &owner,
                None,
            )?;
            let id = turn.conversation.unwrap();
            histories.push((
                id.clone(),
                serde_json::to_value(app.conversation(&owner, &id)?).unwrap(),
            ));
        }
        // A thread has one caller-owned transcript, independent of the agent selected.
        assert_eq!(histories[0].0, histories[1].0);
        histories.remove(0);
        (
            serde_json::to_value(app.graph_run("review-pending")?).unwrap(),
            histories,
        )
    };
    vars.insert("AGENT360_EXAMPLE_MODEL_PROVIDER".into(), "fixture".into());
    for _ in 0..2 {
        project()
            .application_definition(agent360_sdk::build_inputs!())?
            .run_with(
                vec![
                    "start-cli".into(),
                    "inspect".into(),
                    "review-pending".into(),
                ],
                &vars,
                SettingOverrides::default(),
            )?;
        let services = legacy()?;
        let slack = SlackWebDelivery::new(
            services.slack_store.clone().unwrap(),
            APPLICATION_KEY,
            SLACK,
            FIXTURE_WORKSPACE,
            ["xoxb", "synthetic"].join("-"),
        )?;
        assert!(matches!(
            slack.reply_status("receipt")?,
            Some(SlackReplyStatus::Sent)
        ));
        let app = open(services)?;
        assert_eq!(
            serde_json::to_value(app.graph_run("review-pending")?).unwrap(),
            expected
        );
        for (id, history) in &histories {
            assert_eq!(
                &serde_json::to_value(app.conversation(&owner, id)?).unwrap(),
                history
            );
            assert!(
                app.conversation(&VerifiedCaller::new("other")?, id)
                    .is_err()
            );
        }
    }
    Ok(())
}

#[test]
fn selected_agent_history_survives_distinct_store_restart() -> Result<()> {
    use agent360_sdk::{ModelRequest, ModelResponse, ModelResult, SqliteStore};
    use std::sync::Mutex;
    #[derive(Default)]
    struct Capture(Mutex<Vec<String>>);
    impl ModelProvider for Capture {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.lock().unwrap().push(
                r.messages
                    .iter()
                    .map(|m| m.text_content())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            Ok(ModelResponse::text(&r.model, "How can I help?"))
        }
    }
    let root = std::env::temp_dir().join(format!("gtm-history-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let capture = Arc::new(Capture::default());
    let open = || -> Result<_> {
        let mut host = LaunchConfig::new(Arc::new(SqliteStore::open(root.join("runs"))?));
        host.conversation_store = Some(Arc::new(SqliteStore::open(root.join("history"))?));
        host.memory_store = Some(Arc::new(SqliteStore::open(root.join("facts"))?));
        configure(
            &mut host,
            false,
            ModelBinding::Provider {
                provider: capture.clone(),
                model: "fixture/capture".into(),
            },
        )?;
        Application::from_config(host)
    };
    let mut missing = LaunchConfig::new(Arc::new(MemoryRunStore::default()));
    assert!(configure(&mut missing, false, ModelBinding::Fixture).is_err());
    for (agent, caller, thread, text, expected, excluded) in [
        (GTM, DEMO_OWNER, "one", "markerAlpha", "", "markerBeta"),
        (HR, DEMO_OWNER, "one", "markerBeta", "", "markerAlpha"),
        (HR, DEMO_OWNER, "one", "nextHr", "markerBeta", "markerAlpha"),
        (
            GTM,
            DEMO_OWNER,
            "one",
            "nextGtm",
            "markerAlpha",
            "markerBeta",
        ),
        (GTM, DEMO_OWNER, "two", "differentThread", "", "markerAlpha"),
        (HR, "different", "one", "differentUser", "", "markerBeta"),
    ] {
        let app = open()?;
        capture.0.lock().unwrap().clear();
        let turn = app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: text.into(),
                target: Some(agent.into()),
                surface: Some(WEB.into()),
                thread: Some(thread.into()),
                conversation: None,
                payload: json!(text),
            },
            &VerifiedCaller::new(caller)?,
            None,
        )?;
        assert_eq!(turn.run.status, RunStatus::Succeeded);
        let prompts = capture.0.lock().unwrap().join(" ");
        assert!(
            prompts.contains(text) && prompts.contains(expected) && !prompts.contains(excluded),
            "incorrect selected history for {text}"
        );
    }
    std::fs::remove_dir_all(root).unwrap();
    Ok(())
}

fn compiled_git_fixture(changed: bool) -> Result<agent360_sdk::git::Candidate> {
    use agent360_sdk::git::{Build, digest};
    let mut config = configuration(Arc::new(MemoryRunStore::default()), false)?;
    let tag = if changed { "d" } else { "c" };
    if changed {
        // A second offline build fixture switches only the GTM approval edge
        // and moves one shared module, leaving the HR placement intact.
        let graph = &mut config
            .workflows
            .iter_mut()
            .find(|(id, _)| id == GTM_FLOW)
            .unwrap()
            .1;
        graph.nodes.get_mut("generate-response").unwrap().reviewer = Some(DEMO_OWNER.into());
        let index = config.runtime.project_sources.as_mut().unwrap();
        let old = index.components["step-definition/generate-response"][0].clone();
        let moved = "src/agent360_src/steps/reply_text.rs";
        // This build moves only the shared implementation. Other SDK
        // selections and reviewed routing remain at the composition root.
        index.components.insert(
            "step-definition/generate-response".into(),
            vec![moved.into()],
        );
        let hash = index.digests[&old].clone();
        index.digests.insert(moved.into(), hash);
        let map = digest(index)?;
        index.digests.insert("studio.bindings.json".into(), map);
    }
    let app = Application::from_config(config)?;
    app.git_candidate(Build {
        application: APPLICATION_KEY.into(),
        repository: "org/mono".into(),
        root: "apps/examples/gtm-agents".into(),
        commit: tag.repeat(40),
        artifact: tag.repeat(64),
    })
}

#[test]
fn git_gtm_placement_is_distinct_from_authored_identity() -> Result<()> {
    let first = compiled_git_fixture(false)?;
    let current = compiled_git_fixture(true)?;
    let a = first.reference()?;
    let b = current.reference()?;
    let old = first.verify(&a)?;
    let new = current.verify(&b)?;
    let changes: Vec<_> = old
        .candidate()
        .components
        .keys()
        .filter(|key| old.revision(key).unwrap() != new.revision(key).unwrap())
        .map(String::as_str)
        .collect();
    assert_eq!(
        changes,
        [
            r#"step/["gtm-flow","generate-response"]"#,
            "workflow/gtm-flow"
        ]
    );
    let shared = "step-definition/generate-response";
    assert_ne!(
        old.candidate().membership.sources[shared],
        new.candidate().membership.sources[shared]
    );
    assert_eq!(
        old.descriptor(shared).unwrap().schema["class"],
        "definition"
    );
    for key in ["workflow/gtm-flow", "workflow/hr-flow"] {
        let edge = &new.descriptor(key).unwrap().schema["placements"]["generate-response"];
        assert_eq!(edge["approval"], key == "workflow/gtm-flow");
        assert!(edge["targets"].as_array().unwrap().contains(&json!(shared)));
    }
    assert_eq!(
        new.descriptor("fixtures/models").unwrap().schema["class"],
        "system"
    );
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn git_gtm_reconstructs_placements_and_contracts() -> Result<()> {
    use agent360_sdk::{CatalogStore, PostgresStore, Workspace, git::*};
    let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
    let old = compiled_git_fixture(false)?;
    let current = compiled_git_fixture(true)?;
    let original = old.reference()?;
    let latest = current.reference()?;
    let shared = "step-definition/generate-response";
    let mut expected = None;
    for env in ["original", "clean"] {
        let workspace = Workspace {
            environment: env.into(),
            project: "gtm".into(),
            ..Default::default()
        };
        let scope = workspace.scope(APPLICATION_KEY)?;
        for (c, release) in [(&old, &original), (&current, &latest)] {
            let retained = serde_json::to_vec(c).unwrap();
            let restored: Candidate = serde_json::from_slice(&retained).unwrap();
            db.index_git(&scope, &restored.verify(release)?)?;
            let read = db.read_git(&scope, release)?;
            assert_eq!(&read.candidate().components, &c.components);
            for k in [
                "sandbox/report-builder",
                "workspace/lead-reports",
                "table/leads",
                "table/lead_qualifications",
            ] {
                assert_eq!(read.descriptor(k).unwrap().schema["class"], "definition");
            }
        }
        let full = search(&db, &workspace, &latest, "", |_| true)?;
        assert_eq!(*expected.get_or_insert(full.totals.clone()), full.totals);
        let visible = search(&db, &workspace, &latest, "", |r| match r {
            Read::Release(..) => true,
            Read::Component(k) => k == shared,
            _ => false,
        })?;
        assert_eq!(visible.entries.len(), 1);
        assert_eq!(visible.totals["definition"], 1);
        assert!(visible.entries[shared].get("files").is_none());
        let earlier = search(&db, &workspace, &original, shared, |_| true)?;
        assert_ne!(
            earlier.entries[shared]["files"],
            full.entries[shared]["files"]
        );
        assert_eq!(
            earlier.entries[shared]["revision"],
            full.entries[shared]["revision"]
        );
    }
    Ok(())
}

#[test]
fn playground_qualification_reuses_synthetic_context_only_in_draft() -> Result<()> {
    use agent360_sdk::playground::{Mode, Request, Thread};
    let mut cfg = configuration(Arc::new(MemoryRunStore::default()), false)?;
    cfg.runtime.linked_sources = true;
    use agent360_sdk::{
        AgentRegistration, DeliveryOutcome, DeliveryRequest, DeliverySink, Executor, ModelProvider,
        ModelRequest, ModelResponse, ModelResult, StateStore, Tool, ToolDefinition, VersionedState,
    };
    use serde_json::Value;

    // Keep the real schemas and assignments. Fail at the live execution boundary,
    // even if an apparently harmless read or an indirect delivery is attempted.
    struct Live;
    impl StateStore for Live {
        fn load(&self, _: &str, _: &str) -> Result<Option<VersionedState>> {
            panic!("live memory read")
        }
        fn list(&self, _: &str) -> Result<Vec<(String, VersionedState)>> {
            panic!("live memory search")
        }
        fn compare_exchange(&self, _: &str, _: &str, _: Option<u64>, _: Value) -> Result<u64> {
            panic!("live memory write")
        }
    }
    impl DeliverySink for Live {
        fn send(&self, _: &DeliveryRequest, _: &Invocation) -> Result<DeliveryOutcome> {
            panic!("live delivery")
        }
    }
    impl ModelProvider for Live {
        fn complete(&self, _: &ModelRequest) -> ModelResult<ModelResponse> {
            panic!("live inference")
        }
    }
    struct LiveTool(Arc<dyn Tool>);
    impl Tool for LiveTool {
        fn definition(&self) -> ToolDefinition {
            self.0.definition()
        }
        fn output_schema(&self) -> Option<Value> {
            self.0.output_schema()
        }
        fn validate_input(&self, _: &Value) -> Result<()> {
            panic!("live validation hook")
        }
        fn invoke(&self, _: Value) -> Result<Value> {
            panic!("live tool")
        }
    }
    struct LiveExecutor(Vec<(ToolDefinition, Option<Value>)>);
    impl Executor for LiveExecutor {
        fn tool_definitions(&self) -> Vec<ToolDefinition> {
            self.0.iter().map(|(d, _)| d.clone()).collect()
        }
        fn tool_contracts(&self) -> Vec<(ToolDefinition, Option<Value>)> {
            self.0.clone()
        }
        fn execute(&self, _: &str) -> Result<String> {
            panic!("live or nested executor")
        }
    }
    cfg.memory_store = Some(Arc::new(Live));
    cfg.conversation_store = Some(Arc::new(Live));
    for (_, sink) in &mut cfg.delivery_sinks {
        *sink = Arc::new(Live);
    }
    for (_, provider) in &mut cfg.providers {
        *provider = Arc::new(Live);
    }
    for (_, tool) in &mut cfg.tools {
        *tool = Arc::new(LiveTool(tool.clone()));
    }
    for (_, executor) in &mut cfg.executors {
        *executor = Box::new(LiveExecutor(executor.tool_contracts()));
    }
    for registration in &mut cfg.agents {
        match registration {
            AgentRegistration::Owned {
                provider, tools, ..
            } => {
                *provider = Arc::new(Live);
                for tool in tools {
                    *tool = Arc::new(LiveTool(tool.clone()));
                }
            }
            AgentRegistration::Handler { executor, .. } => {
                *executor = Box::new(LiveExecutor(executor.tool_contracts()))
            }
            AgentRegistration::Borrowed { .. } => {
                panic!("expected a project-owned GTM registration")
            }
        }
    }
    let app = Application::from_config(cfg)?;
    let plan = app.test_plan(GTM)?;
    let script = plan.scenario.clone().unwrap();
    let mut thread = Thread {
        id: "synthetic".into(),
        plan: plan.clone(),
        expires: u64::MAX,
        turns: vec![],
    };
    let mut draft = plan.settings.clone();
    draft.instructions.push_str(&script.instruction);
    let mut counter = 0;
    for (i, text) in [script.first, script.follow_up].into_iter().enumerate() {
        let request = Request {
            event: i.to_string(),
            text,
            revision: i,
            mode: if i == 0 {
                Mode::Published
            } else {
                Mode::Compare
            },
            draft: (i == 1).then(|| draft.clone()),
            external: false,
            retry: None,
        };
        app.validate_test(GTM, &plan, &request)?;
        thread.admit(request, 1, || {
            counter += 1;
            counter.to_string()
        })?;
        let t = thread.turns.last_mut().unwrap();
        for (j, b) in t.branches.clone().into_iter().enumerate() {
            t.branches[j] = app.test_branch(&plan, t, b, |_, _| Ok(()))?;
        }
        t.end("completed");
    }
    let t = &thread.turns[1];
    assert_eq!(t.prefix.len(), 1);
    assert_eq!(t.branches[0].before, t.branches[1].before);
    assert_eq!(t.branches[0].answer.as_ref(), Some(&script.regression));
    assert_eq!(t.branches[1].answer.as_ref(), Some(&script.correction));
    assert_eq!(
        thread
            .turns
            .iter()
            .flat_map(|t| &t.branches)
            .map(|b| b.tools.len())
            .sum::<usize>(),
        1
    );
    assert_eq!(app.test_plan(GTM)?, plan);
    Ok(())
}

#[test]
fn one_selected_reply_and_one_assessment_tool() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let metadata = app.composition_inventory()?;
    let reply = metadata.reference("step-definition/sdk.reply")?;
    assert_eq!(
        metadata.definitions[&reply.key].origin.as_deref(),
        Some("sdk")
    );
    let uses = |key: &str| {
        metadata
            .uses
            .iter()
            .filter(|e| e.target.key == key)
            .map(|e| e.owner.key.clone())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        uses(&reply.key),
        ["workflow/gtm-flow".into(), "workflow/hr-flow".into()].into()
    );
    assert_eq!(
        uses("tool/qualify_lead"),
        ["workflow/lead-intake".into(), "agent/gtm".into()].into()
    );
    for (budget, yes) in [(300, true), (299, false)] {
        let outcome = app.studio_test(
            "tool/qualify_lead",
            json!({"company":"Synthetic","seats":12,"monthly_budget_usd":budget}),
            0,
        )?;
        assert_eq!(outcome["qualified"], yes);
    }
    assert!(
        app.studio_test("tool/qualify_lead", json!({"qualified":true}), 0)
            .is_err()
    );
    Ok(())
}

/// Synthetic outcomes stable across graph lowering and the qualification migration.
#[test]
fn sdk_authoring_contracts_at_the_project_boundary() -> Result<()> {
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let run = |flow, id, input| app.run_workflow(flow, id, input, Invocation::default());
    let capacity = run(
        "capacity-plan",
        "golden-days",
        json!({"scheduled_at":32400}),
    )?;
    assert_eq!(
        capacity.output,
        Some(json!({"slots":18,"days":[
            {"day":1,"demo_slots":4},{"day":2,"demo_slots":4},{"day":3,"demo_slots":4},
            {"day":4,"demo_slots":4},{"day":5,"demo_slots":2}
        ]}))
    );
    let draft = run("demo-follow-up", "golden-join", json!("Synthetic"))?;
    assert_eq!(
        draft.output,
        Some(json!(
            "Internal draft · Demo agenda: confirm goals, walk through pricing, agree on next steps. Sales review: Synthetic\nWho owns the evaluation? What is the rollout timeline?"
        ))
    );
    let review = run("discount-review", "golden-approval", json!({"percent":11}))?;
    assert_eq!(review.status, RunStatus::WaitingForApproval);
    let key = "main/1:approve-discount";
    assert!(
        review.steps[key]
            .approval
            .as_ref()
            .unwrap()
            .decision
            .is_none()
    );
    assert!(
        app.decide("golden-approval", key, &VerifiedCaller::new("other")?, true)
            .is_err()
    );
    assert!(
        app.graph_run("golden-approval")?.steps[key]
            .approval
            .as_ref()
            .unwrap()
            .decision
            .is_none()
    );
    app.decide(
        "golden-approval",
        key,
        &VerifiedCaller::new(DEMO_OWNER)?,
        true,
    )?;
    let done = app.resume_workflow("golden-approval")?;
    assert_eq!(done.steps[key].attempts, 1);
    assert_eq!(
        done.output,
        Some(json!({"discount":11,"approved_by":"reviewer"}))
    );
    assert_eq!(
        run("discount-review", "golden-limit", json!({"percent":101}))?.status,
        RunStatus::Failed
    );
    Ok(())
}

#[test]
fn reviewed_assessment_resumes_on_its_original_graph_once() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let old = configuration(store.clone(), true)?;
    let app = Application::from_config(old)?;
    let run = app.run_workflow(
        "lead-intake",
        "intake-resume",
        json!({"company":"Synthetic","seats":10,"monthly_budget_usd":250}),
        Invocation {
            caller: DEMO_OWNER.into(),
            ..Invocation::default()
        },
    )?;
    assert_eq!(run.status, RunStatus::WaitingForApproval, "{:?}", run.error);
    let key = run
        .steps
        .iter()
        .find(|(_, s)| s.node == "sales-review")
        .unwrap()
        .0;
    let before = run
        .steps
        .values()
        .find(|s| s.node == "qualify-lead")
        .unwrap();
    assert_eq!(before.attempts, 1);
    assert_eq!(run.release, "gtm-agents-demo-approval-v5");
    assert!(app.graph_run("intake-resume/main/0:qualify-lead").is_err());
    drop(app);
    exercise_port(store.as_ref(), &run.context.application, true, false)?;
    let upgraded = Application::from_config(configuration(store, true)?)?;
    assert!(upgraded.workflow("qualify-lead").is_err());
    assert!(upgraded.tool("function/assess-lead").is_err());
    assert!(
        upgraded
            .decide(&run.id, key, &VerifiedCaller::new("outsider")?, true)
            .is_err()
    );
    upgraded.decide(&run.id, key, &VerifiedCaller::new(DEMO_OWNER)?, true)?;
    let done = upgraded.resume_workflow(&run.id)?;
    assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
    assert_eq!(done.release, run.release);
    let after = done
        .steps
        .values()
        .find(|s| s.node == "qualify-lead")
        .unwrap();
    assert_eq!(after.attempts, 1);
    assert_eq!(after.output, before.output);
    assert!(
        done.output
            .unwrap()
            .as_str()
            .unwrap()
            .contains("Verified GTM qualification")
    );
    Ok(())
}

#[test]
fn review_proof_is_scoped_to_the_approved_occurrence_and_rechecked() -> Result<()> {
    use agent360_sdk::{AccessRequest, Grant, Operation, StateStore};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let store = Arc::new(MemoryRunStore::default());
    let mut cfg = configuration(store.clone(), true)?;
    let revoked = Arc::new(AtomicBool::new(false));
    let policy = revoked.clone();
    cfg.authorizer = Some(Arc::new(move |req: &AccessRequest| {
        if matches!(req.operation, Operation::ResumeRun(_)) && policy.load(SeqCst) {
            return None;
        }
        Some(Grant {
            request: req.clone(),
            expires_at_ms: u64::MAX,
        })
    }));
    let app = Application::from_config(cfg)?;
    let path = "main/2:sales-review";
    let open = |id, caller: &str| {
        app.run_workflow(
            "lead-intake",
            id,
            json!({"company":"Synthetic","seats":10,"monthly_budget_usd":250}),
            Invocation {
                caller: caller.into(),
                ..Default::default()
            },
        )
    };
    let key = |id: &str| json!(["verified-results.v1", app.application_key(), id]).to_string();
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    let original = open("original", "first")?;
    assert_eq!(
        original.status,
        RunStatus::WaitingForApproval,
        "{:?}",
        original.error
    );
    let proof = store.load(&key("original"), path)?.unwrap().value;
    assert_eq!(proof["producer"], "main/0:qualify-lead");
    assert!(!proof.to_string().contains("Synthetic"));
    let forged = original.steps[path].input.as_str().unwrap();
    if let Ok(text) = app.invoke(GTM, forged) {
        assert!(!text.starts_with("Verified GTM qualification:"));
    }
    for id in ["foreign", "release", "placement", "revoked"] {
        let run = open(id, "second")?;
        assert_eq!(run.status, RunStatus::WaitingForApproval, "{:?}", run.error);
        app.decide(id, path, &owner, true)?;
        let saved = store.load(&key(id), path)?.unwrap();
        let mut altered = saved.value;
        match id {
            "foreign" => altered = proof.clone(),
            "release" => altered["release"] = json!("other"),
            "placement" => altered["consumer"] = json!("main/3:other"),
            _ => revoked.store(true, SeqCst),
        }
        store.compare_exchange(&key(id), path, Some(saved.revision), altered)?;
        let blocked = app.resume_workflow(id)?;
        assert_eq!(
            blocked.status,
            RunStatus::Failed,
            "{id}: {:?}",
            blocked.error
        );
        assert_eq!(blocked.steps["main/0:qualify-lead"].attempts, 1);
        assert!(blocked.output.is_none());
        assert!(blocked.steps.values().all(|s| s.node != "demo-plan"));
        revoked.store(false, SeqCst);
    }
    app.decide("original", path, &owner, true)?;
    let done = app.resume_workflow("original")?;
    assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
    assert_eq!(app.resume_workflow("original")?.output, done.output);
    assert_eq!(done.steps["main/0:qualify-lead"].attempts, 1);
    Ok(())
}

#[test]
fn one_entry_and_explicit_inventory() -> Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(
        std::fs::read_to_string(root.join("main.rs"))
            .unwrap()
            .trim(),
        "agent360_sdk::launch!();"
    );
    assert!(!root.join("application.rs").exists());
    // The validation step must never double as a second workflow factory.
    for entry in std::fs::read_dir(root.join("agent360_src/workflows")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let workflow = std::fs::read_to_string(&path).unwrap();
            assert_eq!(
                workflow.matches("#[agent360_sdk::workflow(").count(),
                1,
                "{}",
                path.display()
            );
            for boundary in ["builtins::START", "builtins::END"] {
                assert_eq!(
                    workflow.matches(boundary).count(),
                    1,
                    "{} must place {boundary} exactly once",
                    path.display()
                );
            }
        }
    }
    let body = std::fs::read_to_string(root.join("agent360_src/project.rs")).unwrap();
    for declaration in ["step(builtins::START);", "step(builtins::END);"] {
        assert_eq!(body.matches(declaration).count(), 1, "{declaration}");
    }
    assert!(!root.join("deployment").exists());
    assert_eq!(body.matches("triggered_workflow(").count(), 4);
    assert_eq!(
        body.lines()
            .map(str::trim)
            .filter(|line| line.starts_with("trigger("))
            .collect::<Vec<_>>(),
        [
            "trigger(daily_capacity);",
            "trigger(gtm_webhook);",
            "trigger(lead_import);",
            "trigger(discount_request);",
            "trigger(notification_test);"
        ]
    );
    assert_eq!(body.matches("workspace(Workspace {").count(), 2);
    assert_eq!(body.matches("identity(Identity {").count(), 1);
    let mut inline = false;
    for line in body
        .split("APPLICATION_KEY;")
        .nth(1)
        .unwrap()
        .lines()
        .map(str::trim)
    {
        if inline {
            if line == "});" || (line.starts_with("}) @ workspaces::") && line.ends_with(';')) {
                inline = false;
            }
            continue;
        }
        if matches!(line, "workspace(Workspace {" | "identity(Identity {") {
            inline = true;
            continue;
        }
        if line.is_empty() || line.starts_with("//") || line == "}" || line == "})" {
            continue;
        }
        if line.starts_with("support(") {
            assert!(line.contains(") @ ") && line.ends_with(';'));
            continue;
        }
        let (kind, arg) = line
            .strip_suffix(");")
            .unwrap_or_else(|| panic!("extra declaration {line}"))
            .split_once('(')
            .unwrap();
        assert!(!matches!(
            kind,
            "tool"
                | "processor"
                | "memory"
                | "resource"
                | "configure"
                | "bind_message"
                | "channel_event"
        ));
        let valid = |name: &str| {
            !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        };
        if kind == "triggered_workflow" {
            let (a, b) = arg.split_once(" => ").unwrap();
            assert!(valid(a) && valid(b));
        } else {
            assert!(
                valid(arg.strip_prefix("builtins::").unwrap_or(arg)),
                "{line}"
            );
        }
    }
    assert!(!inline);
    let manifest = inspect_project(&ModelBinding::Fixture, false)?.source_index()?;
    for key in [
        "registration/triggers",
        "registration/routes",
        "registration/graph",
        "registration/loader",
        "settings/loader",
        "recovery/legacy",
    ] {
        assert!(!manifest.components.contains_key(key));
    }
    for owner in ["agent/gtm", "agent/hr"] {
        assert!(
            manifest.references[owner]
                .iter()
                .any(|id| id == "settings/limits")
        );
    }
    assert_eq!(manifest.route_spans.len(), 4);
    assert_eq!(
        manifest.route_spans[r#"route/["daily-capacity",null]"#].workflow,
        "capacity-plan"
    );
    assert!(!manifest.writers.contains_key("application/gtm-agents-demo"));
    Ok(())
}

// Simulate the pre-default v1 wire representation in a frozen fixture.
// Never strip nonempty evidence, and never dispatch through the restored store.
fn exercise_port(
    store: &dyn agent360_sdk::StateStore,
    app: &str,
    approved: bool,
    notifications: bool,
) -> Result<()> {
    use agent360_sdk::{
        StateStore,
        migration::{port_execution, verify_backup},
    };
    let next = configuration(Arc::new(MemoryRunStore::default()), approved)?;

    let current = next.runtime.release.as_str();
    let mut manifest: Vec<_> = next
        .workflows
        .iter()
        .map(|(_, g)| (current, g.id.as_str(), g.version.as_str()))
        .collect();
    if notifications {
        manifest.push((current, "sdk.notify-group.notification-test", "1"));
        manifest.push((current, "sdk.delivery.slack-notifications", "1"));
    }
    let backup = MemoryRunStore::default();
    for kind in [
        "execution",
        "delivery",
        "fanout",
        "fanout_retry",
        "event_delivery",
    ] {
        let scope = if kind == "event_delivery" {
            kind.into()
        } else {
            format!("{kind}:{app}")
        };
        for (key, mut row) in store.list(&scope)? {
            let short = match kind {
                "execution" if row.value["reconciliations"] == json!([]) => Some("reconciliations"),
                "event_delivery" if row.value["shared_reply"].is_null() => Some("shared_reply"),
                _ => None,
            };
            if let Some(field) = short
                && row.value.as_object_mut().unwrap().remove(field).is_some()
            {
                row.revision =
                    store.compare_exchange(&scope, &key, Some(row.revision), row.value.clone())?;
            }
            // This in-memory fixture mirrors a physical restore including revision counters.
            for rev in 0..row.revision {
                backup.compare_exchange(
                    &scope,
                    &key,
                    (rev != 0).then_some(rev),
                    row.value.clone(),
                )?;
            }
        }
    }
    let dry = verify_backup(store, &backup, app, &manifest)?;
    assert!(dry.remaining > 0);
    assert_eq!(dry.written, 0);
    if notifications {
        assert!(dry.remaining >= 3);
        assert_eq!(
            dry.audit
                .releases
                .values()
                .map(|c| c.receipts)
                .sum::<usize>(),
            1
        );
    } else {
        assert!(dry.audit.releases.values().any(|c| c.pending_approvals > 0));
    }
    let interrupted = port_execution(store, &backup, app, &manifest, 1)?;
    assert_eq!(interrupted.remaining + 1, dry.remaining);
    let done = port_execution(store, &backup, app, &manifest, usize::MAX)?;
    assert_eq!(done.audit, dry.audit);
    assert_eq!(done.remaining, 0);
    assert_eq!(
        port_execution(store, &backup, app, &manifest, usize::MAX)?.written,
        0
    );
    assert_eq!(
        verify_backup(store, &backup, app, &manifest)?.audit,
        dry.audit
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn both_agents_count_drafts_in_separate_workspaces() -> Result<()> {
    use agent360_sdk::Executor;
    let app = Application::from_config(configuration(Arc::new(MemoryRunStore::default()), false)?)?;
    let mut context = Invocation {
        run_id: format!("draft-{}", agent360_sdk::unix_time_ms()),
        ..Default::default()
    };
    for (id, input, expected) in [
        (GTM, "/word-count Schedule a demo", "Word count: 3"),
        (HR, "/word-count Leave policy", "Word count: 2"),
    ] {
        let agent = app.get(id)?;
        context.user_id = None;
        assert!(agent.execute_with_context(input, &context).is_err());
        context.user_id = Some("demo-user".into());
        assert_eq!(agent.execute_with_context(input, &context)?, expected);
        assert!(
            agent
                .execute_with_context("/word-count    ", &context)
                .is_err()
        );
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        let turn = app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: format!("{}-{id}", context.run_id),
                target: Some(id.into()),
                surface: Some(WEB.into()),
                thread: Some(format!("draft-{id}")),
                conversation: None,
                payload: json!(input),
            },
            &caller,
            None,
        )?;
        assert_eq!(
            turn.run.status,
            RunStatus::Succeeded,
            "{:?}",
            turn.run.error
        );
        assert!(
            serde_json::to_string(&turn.run.output)
                .unwrap()
                .contains(expected),
            "{:?}",
            turn.run.output
        );
        let next = app.dispatch(
            agent360_sdk::IncomingEvent {
                trigger: USER_MESSAGE.into(),
                event_id: format!("{}-next-{id}", context.run_id),
                target: Some(id.into()),
                surface: Some(WEB.into()),
                thread: Some(format!("draft-{id}")),
                conversation: turn.conversation,
                payload: json!("Hello"),
            },
            &caller,
            None,
        )?;
        assert_eq!(
            next.run.status,
            RunStatus::Succeeded,
            "{:?}",
            next.run.error
        );
        assert!(
            !serde_json::to_string(&next.run.output)
                .unwrap()
                .contains(expected)
        );
    }
    Ok(())
}

#[test]
fn identity_rejects_unknown_agents_and_delegation() -> Result<()> {
    let project = inspect_project(&ModelBinding::Fixture, false)?;
    assert!(project.agent_token("unknown", None).is_err());
    for agent in [GTM, HR] {
        let subject = SecretString::new("test-user-subject");
        assert!(
            project
                .agent_token(agent, Some(&subject))
                .unwrap_err()
                .0
                .contains("cannot delegate")
        );
    }
    Ok(())
}
