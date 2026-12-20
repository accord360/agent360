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
