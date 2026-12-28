//! Public authoring paths and failure boundaries, without a live provider.
use agent360_sdk::{
    Effect, Error, Graph, Project, ProjectSource, Result, WorkflowBuilder,
    authoring::{McpServer, Named, Tool, Workflow, WorkflowStep},
    builtins::REPLY as RESPONSE,
    project,
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
const ROOT: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "selections");
const FILE: ProjectSource = ProjectSource::new("src/agent360_src/workflows/echo.rs", "source");
fn base() -> agent360_sdk::ProjectBuilder {
    Project::builder("demo", ROOT)
}

#[agent360_sdk::tool]
fn twice(number: u32) -> Result<u32> {
    number
        .checked_mul(2)
        .ok_or_else(|| Error("overflow".into()))
}

#[agent360_sdk::step(name = "plus-one", isolated_test)]
fn increment(number: u32) -> Result<u32> {
    number
        .checked_add(1)
        .ok_or_else(|| Error("overflow".into()))
}

#[agent360_sdk::mcp_server(name = "search")]
fn search() -> Result<McpServer> {
    McpServer::builder("search")
        .endpoint_ref("approved")
        .tool::<String, String>("query")
        .build()
}

#[test]
fn public_names_coexist_and_importing_grants_nothing() -> Result<()> {
    let generated: Tool<u32, u32> = twice::definition();
    let explicit = Tool::new("twice", "", twice);
    for tool in [generated, explicit] {
        let (_, t): (_, Arc<dyn agent360_sdk::Tool>) = tool.registration();
        assert_eq!(t.invoke(json!(6))?, 12);
        assert!(tool.call(u32::MAX).is_err());
        assert!(t.invoke(json!("one")).is_err());
    }
    let server = search()?;
    let transport: &dyn agent360_sdk::McpServer = &server;
    assert_eq!(transport.tools()?.len(), 1);
    let empty = base().build()?;
    assert!(empty.mcp_server("search").is_err() && empty.tool("twice").is_err());
    let explicit = Named::new("search", FILE, server)
        .select_mcp_server(base())?
        .build()?;
    assert!(explicit.mcp_server("search").is_ok());
    assert_eq!(
        explicit.source_index()?.components["mcp-tool/search.query"],
        ["src/agent360_src/workflows/echo.rs"]
    );
    assert!(
        Named::new("wrong", FILE, search()?)
            .select_mcp_server(base())
            .is_err()
    );
    // An external test file cannot claim ownership inside the project's source tree.
    assert!(project! {"demo",ROOT;mcp_server(search);}.build().is_err());
    Ok(())
}

fn echo(id: &str) -> Result<Graph> {
    WorkflowBuilder::new(id)
        .then(increment::definition().placement(Effect::Pure))
        .build()
}

#[test]
fn selection_is_order_independent_and_preserves_the_real_origin() -> Result<()> {
    let ordinary = || {
        Ok::<_, Error>(Named::new(
            "ready",
            FILE,
            Workflow::<u32, u32>::ready(echo("ready")?),
        ))
    };
    let deferred = || {
        Named::new(
            "deferred",
            FILE,
            Workflow::<String, agent360_sdk::messaging::Reply>::deferred(|b| {
                WorkflowBuilder::new("deferred")
                    .then(b.reply()?.text("reply"))
                    .build()
            }),
        )
    };
    let original = base().reply(RESPONSE, ROOT);
    let original = WorkflowStep::new("plus-one", "", increment).select(original, FILE);
    let original = deferred()
        .select_workflow(ordinary()?.select_workflow(original)?)?
        .build()?;
    let alternate = ordinary()?.select_workflow(deferred().select_workflow(base())?)?;
    let alternate = increment::definition().select(alternate, FILE);
    let alternate = agent360_sdk::register! {alternate; step(RESPONSE);}.build()?;
    assert_eq!(
        json!(original.source_index()?),
        json!(alternate.source_index()?)
    );
    assert_eq!(
        original.source_index()?.references["workflow/deferred"],
        ["step-definition/sdk.reply"]
    );
    assert_eq!(original.step("plus-one")?.invoke(json!(3))?, 4);
    assert!(deferred().select_workflow(base())?.build().is_err());
    assert!(base().step("sdk.reply", ROOT).build().is_err());
    assert!(
        base()
            .named_step("fake", "sdk.reply", ROOT)
            .build()
            .is_err()
    );
    assert!(ordinary()?.select_workflow(base())?.build().is_err());
    assert!(
        Named::new(
            "ready",
            FILE,
            Workflow::<u32, String>::ready(echo("ready")?)
        )
        .select_workflow(base())?
        .build()
        .is_err()
    );
    Ok(())
}

#[test]
fn optional_setup_waits_for_all_validation_and_does_not_run_during_inspection() -> Result<()> {
    let count = Arc::new(AtomicUsize::new(0));
    let optional = || {
        let calls = count.clone();
        Named::new(
            "report",
            FILE,
            Workflow::<u32, u32>::optional("disabled", move |b, enabled: bool| {
                assert!(enabled);
                b.after_validation(move || {
                    calls.fetch_add(1, SeqCst);
                    Ok(())
                });
                echo("report")
            }),
        )
    };
    let off = optional().select_workflow(base())?.build()?;
    assert!(off.workflow("report").is_err());
    assert!(
        off.source_index()?.resources["registration/report"]
            .writer
            .is_none()
    );
    assert!(base().with_workflow_input("absent", true)?.build().is_err());
    assert!(
        optional()
            .select_workflow(base())?
            .with_workflow_input("report", 42)?
            .build()
            .is_err()
    );
    assert!(
        optional()
            .select_workflow(base())?
            .with_workflow_input("report", true)?
            .build()
            .is_err()
    );
    let selected = || increment::definition().select(base(), FILE);
    assert!(
        optional()
            .select_workflow(selected().workflow(echo("report")?, FILE))?
            .build()
            .is_err()
    );
    assert_eq!(count.load(SeqCst), 0);
    assert!(
        optional()
            .select_workflow(selected())?
            .with_workflow_input("report", true)?
            .build_verified(&Default::default())
            .is_err()
    );
    assert_eq!(count.load(SeqCst), 0, "drift cannot provision tables");
    let active = optional()
        .select_workflow(selected())?
        .with_workflow_input("report", true)?
        .build()?;
    active.source_index()?;
    active.source_index()?;
    assert!(active.workflow("report").is_ok());
    assert_eq!(count.load(SeqCst), 1);
    Ok(())
}

#[test]
fn trigger_types_settings_and_pairs_are_independent() -> Result<()> {
    use agent360_sdk::{WebhookAccess::VerifiedCaller, builtins as sdk};
    let first = || Named::new("first", FILE, sdk::WEBHOOK.verify(VerifiedCaller));
    let selected = || {
        Ok::<_, Error>(agent360_sdk::register! {base();
            trigger(sdk::USER_MESSAGE); trigger(sdk::USER_ACTION);
            trigger(sdk::CRON); trigger(sdk::WEBHOOK);
        })
    };
    assert_eq!(selected()?.build()?.triggered_workflows().count(), 0);
    assert_eq!(
        first()
            .select_trigger(selected()?)?
            .build()?
            .triggered_workflows()
            .count(),
        0
    );
    assert_eq!(
        first()
            .select_trigger(base())?
            .build()?
            .triggered_workflows()
            .count(),
        0
    );
    assert!(selected()?.trigger_type(sdk::CRON).is_err());
    assert!(
        Named::new("wrong", FILE, sdk::USER_MESSAGE.verify(VerifiedCaller))
            .select_trigger(selected()?)
            .is_err()
    );
    assert!(
        Named::new("bad", FILE, sdk::CRON.schedule("invalid"))
            .select_trigger(selected()?)
            .is_err()
    );
    let with_flow = || {
        Ok::<_, Error>(
            increment::definition()
                .select(base(), FILE)
                .workflow(echo("ready")?, FILE),
        )
    };
    let schedule = Named::new("day", FILE, sdk::CRON.schedule("0 0 9 * * *"));
    assert!(
        schedule
            .select_trigger(with_flow()?)?
            .triggered_workflow("day", "ready")
            .build()
            .is_err()
    );
    assert!(
        first()
            .select_trigger(first().select_trigger(with_flow()?)?)
            .is_err()
    );
    for (id, target) in [
        ("missing", "ready"),
        ("first", "missing"),
        ("first", "plus-one"),
    ] {
        assert!(
            first()
                .select_trigger(with_flow()?)?
                .triggered_workflow(id, target)
                .build()
                .is_err()
        );
    }
    let paired = || first().select_trigger(with_flow()?.triggered_workflow("first", "ready"));
    assert!(
        paired()?
            .triggered_workflow("first", "ready")
            .build()
            .is_err()
    );
    let both = Named::new("second", FILE, sdk::WEBHOOK.verify(VerifiedCaller))
        .select_trigger(paired()?)?
        .triggered_workflow("second", "ready")
        .build()?;
    assert_eq!(
        both.triggered_workflows().collect::<Vec<_>>(),
        [("first", "ready"), ("second", "ready")]
    );
    Ok(())
}

#[test]
fn call_agent_has_a_scoped_target_and_never_infers_reply() -> Result<()> {
    use agent360_sdk::{
        Invocation, Model, ModelProvider, ModelRequest, ModelResponse, ModelResult, ProjectAgent,
        RunStatus, VerifiedCaller, builtins,
    };
    struct Counter(Arc<AtomicUsize>);
    impl ModelProvider for Counter {
        fn complete(&self, req: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.fetch_add(1, SeqCst);
            Ok(ModelResponse::text(&req.model, "generated"))
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let prompt = ProjectSource::new("src/agent360_src/agents/prompts/one.md", "Test");
    let selected = || {
        Ok::<_, Error>(agent360_sdk::register! {base();
            step(builtins::CALL_AGENT);
            model("fixture",Model::new(Counter(calls.clone()),"fixture/text"),FILE);
            agent(ProjectAgent::new("one",FILE,prompt,"fixture").max_model_calls(1));
        })
    };
    let flow = |id: &'static str| {
        Named::new(
            "ask",
            FILE,
            Workflow::<String, String>::deferred(move |b| {
                WorkflowBuilder::new("ask")
                    .then(b.call_agent::<String, String>(id)?.review_if(true, "owner"))
                    .build()
            }),
        )
    };
    assert!(flow("one").select_workflow(base())?.build().is_err());
    for id in ["absent", "fixture"] {
        assert!(flow(id).select_workflow(selected()?)?.build().is_err());
    }
    let pair = |second: &'static str| {
        Named::new(
            "pair",
            FILE,
            Workflow::<String, String>::deferred(move |b| {
                WorkflowBuilder::new("pair")
                    .then(b.call_agent::<String, String>("one")?)
                    .then(b.call_agent_at::<String, String>("second-call", second)?)
                    .build()
            }),
        )
    };
    assert!(
        pair("absent")
            .select_workflow(selected()?)?
            .build()
            .is_err()
    );
    let paired = pair("one").select_workflow(selected()?)?.build()?;
    let nodes = &paired.workflow("pair")?.nodes;
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes["second-call"].effect, Effect::Reconcile);
    let p = flow("one").select_workflow(selected()?)?.build()?;
    let graph = p.workflow("ask")?;
    assert_eq!(graph.nodes.len(), 1);
    assert_eq!(graph.nodes["generate-response"].effect, Effect::Reconcile);
    assert!(agent360_sdk::project::generation_only(graph).is_err());
    assert!(selected()?.workflow(graph.clone(), FILE).build().is_err());
    for weaker in [Effect::Pure, Effect::Idempotent] {
        let bad = Named::new(
            "bad",
            FILE,
            Workflow::<String, String>::deferred(move |b| {
                let mut g = WorkflowBuilder::new("bad")
                    .then(b.call_agent::<String, String>("one")?)
                    .build()?;
                g.nodes.get_mut("generate-response").unwrap().effect = weaker;
                Ok(g)
            }),
        );
        assert!(bad.select_workflow(selected()?)?.build().is_err());
    }
    let host = p.host()?;
    let app = host.application();
    let catalog = app.composition_inventory()?;
    assert_eq!(
        catalog.definitions["step-definition/generate-response"]
            .origin
            .as_deref(),
        Some("sdk")
    );
    assert!(
        !catalog
            .definitions
            .contains_key("step-definition/sdk.reply")
    );
    assert_eq!(calls.load(SeqCst), 0);
    let run = app.run_workflow("ask", "approved", json!("hi"), Invocation::default())?;
    assert_eq!(run.status, RunStatus::WaitingForApproval);
    let path = "main/0:generate-response";
    assert!(
        app.decide(&run.id, path, &VerifiedCaller::new("stranger")?, true)
            .is_err()
    );
    assert_eq!(calls.load(SeqCst), 0);
    app.decide(&run.id, path, &VerifiedCaller::new("owner")?, true)?;
    let done = app.resume_workflow(&run.id)?;
    assert_eq!(done.output, Some(json!("generated")), "{:?}", done.error);
    assert_eq!(app.resume_workflow(&run.id)?.output, done.output);
    assert_eq!(calls.load(SeqCst), 1);
    Ok(())
}

#[test]
fn call_agent_retries_only_a_proven_pre_dispatch_failure() -> Result<()> {
    use agent360_sdk::{
        Invocation, Model, ModelProvider, ModelRequest, ModelResponse, ModelResult, ProjectAgent,
        ProviderError, ProviderErrorKind, RunStatus, VerifiedCaller, builtins,
    };
    struct Interrupted {
        checks: AtomicUsize,
        dispatches: Arc<AtomicUsize>,
        lost_ack: bool,
        persistent: bool,
    }
    impl ModelProvider for Interrupted {
        fn preflight(&self, _: &ModelRequest) -> ModelResult<()> {
            if self.persistent || (self.checks.fetch_add(1, SeqCst) == 0 && !self.lost_ack) {
                return Err(ProviderError::new(
                    "fixture",
                    ProviderErrorKind::InvalidConfiguration,
                ));
            }
            Ok(())
        }
        fn complete(&self, req: &ModelRequest) -> ModelResult<ModelResponse> {
            self.dispatches.fetch_add(1, SeqCst);
            if self.lost_ack {
                return Err(ProviderError::new("fixture", ProviderErrorKind::Transport));
            }
            Ok(ModelResponse::text(&req.model, "generated"))
        }
    }
    for (id, lost_ack, cancel) in [
        ("rejected", false, false),
        ("lost", true, false),
        ("exhausted", false, false),
        ("cancel", false, true),
    ] {
        let dispatches = Arc::new(AtomicUsize::new(0));
        let provider = Interrupted {
            checks: AtomicUsize::new(0),
            dispatches: dispatches.clone(),
            lost_ack,
            persistent: id == "exhausted",
        };
        let prompt = ProjectSource::new("src/agent360_src/agents/prompts/one.md", "Test");
        let builder = agent360_sdk::register! {base();
            step(builtins::CALL_AGENT);
            model("fixture",Model::new(provider,"fixture/text"),FILE);
            agent(ProjectAgent::new("one",FILE,prompt,"fixture").max_model_calls(1));
        };
        let flow = Named::new(
            "ask",
            FILE,
            Workflow::<String, String>::deferred(|b| {
                WorkflowBuilder::new("ask")
                    .then(b.call_agent::<String, String>("one")?)
                    .build()
            }),
        );
        let p = flow.select_workflow(builder)?.build()?;
        let host = p.host()?;
        let app = host.application();
        let run = app.run_workflow(
            "ask",
            id,
            json!("hi"),
            Invocation {
                caller: "owner".into(),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::Failed);
        let path = "main/0:generate-response";
        assert_eq!(dispatches.load(SeqCst), usize::from(lost_ack));
        assert_eq!(run.steps[path].attempts, 1);
        if lost_ack {
            assert!(
                app.reconcile_effect(
                    id,
                    path,
                    run.steps[path].action.clone(),
                    json!("unverified"),
                    &VerifiedCaller::new("other")?
                )
                .is_err()
            );
            for _ in 0..2 {
                let stopped = app.resume_workflow(id)?;
                assert!(
                    stopped
                        .error
                        .as_deref()
                        .is_some_and(|s| s.contains("reconciliation")),
                    "{:?}",
                    stopped.error
                );
                assert_eq!(stopped.steps[path].attempts, 1);
            }
            assert_eq!(dispatches.load(SeqCst), 1);
        } else if id == "exhausted" {
            for _ in 0..3 {
                let stopped = app.resume_workflow(id)?;
                assert_eq!(stopped.status, RunStatus::Failed);
                assert_eq!(stopped.steps[path].attempts, 2);
                assert_eq!(stopped.steps[path].status, "preflight_exhausted");
            }
            assert_eq!(dispatches.load(SeqCst), 0);
        } else if cancel {
            assert!(app.cancel_run(id, &VerifiedCaller::new("other")?).is_err());
            app.cancel_run(id, &VerifiedCaller::new("owner")?)?;
            assert_eq!(app.resume_workflow(id)?.status, RunStatus::Cancelled);
            assert_eq!(dispatches.load(SeqCst), 0);
        } else {
            assert_eq!(
                run.steps[path].status, "preflight_rejected",
                "{:?}",
                run.error
            );
            let done = app.resume_workflow(id)?;
            assert_eq!(done.output, Some(json!("generated")), "{:?}", done.error);
            assert_eq!(done.steps[path].attempts, 2);
            assert_eq!(app.resume_workflow(id)?.output, done.output);
            assert_eq!(dispatches.load(SeqCst), 1);
        }
    }
    Ok(())
}

mod renamed_prelude {
    use agent360_sdk as renamed;
    use renamed::prelude::*;
    #[data_table(name="rows",sdk=renamed)]
    fn rows() -> DataTable<Vec<u32>> {
        DataTable::new()
    }
    #[observability(name="test-config",sdk=renamed)]
    fn signals() -> Observability {
        Observability::new().enabled(true)
    }
    #[test]
    fn public_attributes_and_explicit_descriptors_share_validation() -> Result<()> {
        let _: DataTable<Vec<u32>> = rows::definition()?.value;
        let declared = signals::definition()?;
        let selected = |policy: Observability| {
            Named::new(declared.name, super::FILE, policy)
                .select_observability(super::base())?
                .build()
        };
        let explicit = selected(Observability::new().enabled(true))?;
        assert_eq!(
            serde_json::json!(selected(declared.value)?.source_index()?),
            serde_json::json!(explicit.source_index()?)
        );
        assert!(selected(signals().queue_capacity(0)).is_err());
        let _ = Scope::project_user_agent_thread();
        let _: Tool<u32, u32> = super::twice::definition();
        let _: McpServer = super::search()?;
        Ok(())
    }
}

#[agent360_sdk::tool(effect = agent360_sdk::Effect::Pure)]
fn scoped_echo(value: u32, ctx: &agent360_sdk::Invocation) -> Result<u32> {
    ctx.check_control()?;
    Ok(value)
}
#[agent360_sdk::tool(name = "scoped_echo")]
fn conflicting(value: u32) -> Result<u32> {
    Ok(value)
}

#[test]
fn typed_attachment_preserves_scope_and_rejects_conflicts() -> Result<()> {
    let (_, tool) = scoped_echo::register();
    assert_eq!(tool.minimum_effect(), Some(Effect::Pure));
    assert_eq!(
        tool.definition().input_schema,
        scoped_echo::metadata().input_schema
    );
    assert!(!tool.definition().input_schema.to_string().contains("ctx"));
    assert!(tool.invoke(json!(1)).is_err());
    let ctx = agent360_sdk::Invocation::default();
    assert_eq!(tool.invoke_with_context(json!(1), &ctx)?, json!(1));
    assert!(tool.invoke_with_context(json!("bad"), &ctx).is_err());
    let make = |name, attachment| {
        Named::new(
            name,
            FILE,
            agent360_sdk::LlmAgent::new("Agent")
                .instructions(FILE)
                .model_profile("local")
                .tools([attachment]),
        )
    };
    let builder = make("first", scoped_echo::attachment()).select_agent(base())?;
    let shared = make("second", scoped_echo::attachment()).select_agent(builder)?;
    assert!(
        make("third", conflicting::attachment())
            .select_agent(shared)
            .is_err()
    );
    Ok(())
}
