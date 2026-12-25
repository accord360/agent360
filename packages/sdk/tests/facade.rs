use agent360_sdk::{
    Agent, Application, Error, ExecutionControl, MemoryRunStore, ModelProvider, ModelRequest,
    ModelResponse, ModelResult, RunStatus, SqliteStore, prelude::*, unix_time_ms,
};
use serde_json::json;
use std::{sync::Arc, time::Duration};

#[tool(args)]
fn echo(text: String) -> String {
    text
}
#[tool(args)]
fn quote(seats: u32, rate: u32) -> Result<u64> {
    if seats == 0 {
        return Err(Error("empty order".into()));
    }
    Ok(u64::from(seats) * u64::from(rate))
}
struct Local;
impl ModelProvider for Local {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok(ModelResponse::text(
            &r.model,
            r.messages.last().unwrap().text_content(),
        ))
    }
}
fn agent() -> AgentBuilder {
    AgentBuilder::new("helper")
        .model(Model::new(Local, "test"))
        .instructions("help")
}

#[test]
fn typed_tools_and_legacy_registration() -> Result<()> {
    let (_, tool) = quote::register();
    assert_eq!(
        quote::metadata().input_schema["properties"]["seats"]["type"],
        "integer"
    );
    assert_eq!(tool.invoke(json!({"seats":3,"rate":5}))?, 15);
    assert!(tool.invoke(json!({"seats":"3","rate":5})).is_err());
    assert!(tool.invoke(json!({"seats":0,"rate":5})).is_err());
    let mut app = Application::new(MemoryRunStore::default());
    app.register_agent(
        "a",
        Agent::new("example", "answer", "fixture"),
        &Local,
        vec![],
    )?;
    assert_eq!(app.invoke("a", "hello")?, "hello");
    assert_eq!(app.run("a", "once", "hello")?.status, RunStatus::Succeeded);
    assert!(AgentBuilder::new("a").build().is_err());
    assert!(agent().max_model_calls(0).build().is_err());
    assert!(
        agent()
            .tool(echo::register())
            .tool(echo::register())
            .build()
            .is_err()
    );
    assert!(
        ApplicationBuilder::new("test")
            .agent(agent().build()?)
            .agent(agent().build()?)
            .build()
            .is_err()
    );
    assert!(
        agent()
            .long_term_memory(LongTermMemory::new().max_entries(0))
            .build()
            .is_err()
    );
    Ok(())
}
#[tokio::test]
async fn prompt_is_stateless_and_chats_are_isolated() -> Result<()> {
    let helper = agent().short_term_memory(4).build()?;
    let mut first = helper.chat()?;
    let mut second = helper.chat()?;
    first.prompt("red").await?;
    assert!(first.prompt("again").await?.contains("red"));
    assert!(!second.prompt("again").await?.contains("red"));
    assert_eq!(helper.prompt("again").await?, "again");
    let mut no_history = agent().build()?.chat()?;
    no_history.prompt("secret").await?;
    assert_eq!(no_history.prompt("again").await?, "again");
    Ok(())
}
#[tokio::test]
async fn echo_respects_budget_and_control() -> Result<()> {
    let build = || {
        AgentBuilder::new("echo")
            .model(Model::new(EchoProvider, "fixture/echo"))
            .tool(echo::register())
    };
    assert!(
        build()
            .max_model_calls(1)
            .build()?
            .prompt("x")
            .await
            .is_err()
    );
    let a = build().max_model_calls(2).build()?;
    assert!(a.prompt("hi").await?.contains("hi"));
    let stop = ExecutionControl::default();
    stop.cancel();
    assert!(a.prompt_with_control("x", stop).await.is_err());
    assert!(
        a.prompt_with_control("x", ExecutionControl::new(Some(0)))
            .await
            .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn blocking_model_leaves_async_timer_responsive() -> Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    let rx = std::sync::Mutex::new(rx);
    let model = agent360_providers::provider_fn(Default::default(), move |r| {
        rx.lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(3))
            .expect("timer must run while model waits");
        Ok(ModelResponse::text(&r.model, "ok"))
    })?;
    let a = agent().model(Model::new(model, "slow")).build()?;
    let (answer, ()) = tokio::join!(a.prompt("wait"), async {
        tokio::time::sleep(Duration::from_millis(10)).await;
        tx.send(()).unwrap();
    });
    assert_eq!(answer?, "ok");
    Ok(())
}

#[tokio::test]
async fn persistent_chat_scopes_history_and_explicit_memory() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "agent360-sdk-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    let a = agent()
        .short_term_memory(4)
        .long_term_memory(
            LongTermMemory::new()
                .retention_days(1)
                .max_entries(3)
                .retrieve_limit(1),
        )
        .build()?;
    assert!(a.chat().is_err());
    assert!(
        ApplicationBuilder::new("shop")
            .agent(a.clone())
            .build()
            .is_err()
    );
    let open = || {
        let db = Arc::new(SqliteStore::open(&path)?);
        ApplicationBuilder::new("shop")
            .storage(db.clone())
            .memory(db)
            .agent(a.clone())
            .build()
    };
    let alice = VerifiedCaller::new("alice")?;
    let bob = VerifiedCaller::new("bob")?;
    {
        let host = open()?;
        let result = host
            .chat("helper", alice.clone(), "thread")?
            .send("acme")
            .await?;
        let id = result.run.id;
        assert_eq!(
            host.run_handle(&id, alice.clone()).inspect()?.status,
            RunStatus::Succeeded
        );
        assert!(host.run_handle(&id, bob.clone()).inspect().is_err());
        let now = unix_time_ms() / 1000;
        assert!(host.application().recall(&alice, "helper", now)?.is_empty());
        host.application()
            .remember(&alice, "helper", "old", "expired", now - 100000)?;
        host.application()
            .remember(&alice, "helper", "new", "gold", now)?;
        assert_eq!(host.application().recall(&alice, "helper", now)?.len(), 1);
    }
    {
        let host = open()?;
        let reply = host
            .chat("helper", alice, "thread")?
            .prompt("continue")
            .await?;
        assert!(reply.contains("acme") && reply.contains("gold") && !reply.contains("expired"));
        let other = host
            .chat("helper", bob, "thread")?
            .prompt("continue")
            .await?;
        assert!(!other.contains("acme") && !other.contains("gold"));
    }
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn hosted_workflow_and_policy_validation() -> Result<()> {
    assert!(WorkflowBuilder::new("empty").build().is_err());
    let helper = agent().build()?;
    let host = ApplicationBuilder::new("test")
        .operator("admin")
        .run_timeout_ms(Some(1000))
        .agent(helper.clone())
        .build()?;
    assert!(
        host.chat("missing", VerifiedCaller::new("bob")?, "test")
            .is_err()
    );
    assert!(
        host.chat("helper", VerifiedCaller::new("bob")?, "")
            .is_err()
    );
    assert!(
        ApplicationBuilder::new("other")
            .agent(helper)
            .build()
            .is_ok()
    );
    Ok(())
}

#[step]
fn length(text: String) -> Result<usize> {
    Ok(text.len())
}
#[step]
fn describe(size: usize) -> Result<String> {
    Ok(size.to_string())
}

#[test]
fn sequences_preserve_types_and_reject_ambiguous_bindings() -> Result<()> {
    use agent360_sdk::{ApplicationConfig, ChatSurface, Effect, Input, MessageAgent, Transition};
    let measure = || {
        WorkflowBuilder::new("measure")
            .then(length::step(Effect::Pure))
            .then(describe::step(Effect::Pure).version("3"))
            .build()
    };
    let graph = measure()?;
    assert_eq!(graph.start, "length");
    assert!(matches!(graph.nodes["length"].input, Input::Root));
    assert!(matches!(&graph.nodes["length"].next,Transition::Next(n) if n=="describe"));
    assert!(matches!(graph.nodes["describe"].input, Input::Previous));
    assert_eq!(graph.nodes["describe"].version, "3");
    assert!(matches!(graph.nodes["describe"].next, Transition::End));
    let message = MessageAgent::new(agent().build()?.registration())
        .surface(("web".into(), ChatSurface::Web));
    let host = ApplicationBuilder::new("test")
        .on_message(message, measure()?)
        .build()?;
    assert!(
        host.application()
            .has_chat_triggered_workflow("helper", "web", "user-message")
    );
    assert!(
        !host
            .application()
            .has_chat_triggered_workflow("helper", "slack", "user-message")
    );
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.surfaces.push(("web".into(), ChatSurface::Web));
    let make = || -> Result<_> { Ok(MessageAgent::new(agent().build()?.registration())) };
    assert!(
        make()?
            .surface(("web".into(), ChatSurface::Slack))
            .on_message(&mut config, measure()?)
            .is_err()
    );
    assert!(
        make()?
            .surface(("web".into(), ChatSurface::Web))
            .surface(("web".into(), ChatSurface::Web))
            .on_message(&mut config, measure()?)
            .is_err()
    );
    assert!(config.agents.is_empty() && config.triggers.is_empty() && config.workflows.is_empty());
    config.register_agent_message_workflow("helper", "conflict");
    assert!(
        make()?
            .surface(("web".into(), ChatSurface::Web))
            .on_message(&mut config, measure()?)
            .is_err()
    );
    assert_eq!(config.triggered_workflows.len(), 1);
    config.triggered_workflows.clear();
    make()?
        .surface(("web".into(), ChatSurface::Web))
        .on_message(&mut config, graph)?;
    assert_eq!(config.surfaces.len(), 1);
    let app = Application::from_config(config)?;
    let run = app.run_workflow("measure", "r", json!("test"), Default::default())?;
    assert_eq!(run.output, Some(json!("4")));
    Ok(())
}

#[test]
fn registry_filters_before_lookup_and_keeps_local_registration_compatible() -> Result<()> {
    let host = ApplicationBuilder::new("fixture")
        .release("r3")
        .agent(agent().tool(quote::register()).build()?)
        .agent(
            AgentBuilder::new("hidden")
                .model(Model::new(Local, "test"))
                .build()?,
        )
        .build()?;
    let allowed = ["agent/helper".to_owned(), "tool/quote".to_owned()].into();
    let view = host.registry(DiscoveryScope::Only(&allowed));
    assert_eq!(
        view.list().map(|d| d.kind.key(&d.id)).collect::<Vec<_>>(),
        ["agent/helper", "tool/quote"]
    );
    assert_eq!(view.resolve("agent/helper")?.version, "r3");
    assert_eq!(
        view.resolve("agent/hidden").unwrap_err(),
        view.resolve("agent/missing").unwrap_err()
    );
    assert_eq!(
        view.resolve("tool/quote")?.output_schema.as_ref().unwrap()["type"],
        "integer"
    );
    assert_eq!(
        host.registry(DiscoveryScope::Only(&Default::default()))
            .list()
            .len(),
        0
    );
    assert!(host.application().get("hidden").is_ok());
    assert!(
        ApplicationBuilder::new("fixture")
            .agent(agent().build()?)
            .agent(agent().build()?)
            .build()
            .is_err()
    );
    Ok(())
}

#[test]
fn negotiated_model_requirements_survive_options_and_block_before_inference() {
    let model = Model::new(Local, "chat")
        .require(ModelOperation::ImageInput)
        .options(Default::default());
    assert!(AgentBuilder::new("blocked").model(model).build().is_err());
    let model = Model::new(EchoProvider, "fixture/echo").require(ModelOperation::ToolCalls);
    assert!(
        AgentBuilder::new("allowed")
            .model(model)
            .tool(echo::register())
            .build()
            .is_ok()
    );
}
