use agent360_sdk::{prelude::*, *};
use serde_json::json;
use std::sync::Arc;
struct Fixture;
impl ModelProvider for Fixture {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok(ModelResponse::text(&r.model, r.messages[0].text_content()))
    }
}
fn open(name: &str) -> Result<Application<'static, PostgresStore>> {
    let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
    let mut config = ApplicationConfig::new(db);
    config.runtime.application = name.into();
    let agent = AgentBuilder::new("sales")
        .model(Model::new(Fixture, "fixture"))
        .instructions("original")
        .build()?;
    let agent = MessageAgent::new(agent.registration())
        .surface(("web".into(), ChatSurface::Web))
        .allow_surface(("sales-slack".into(), ChatSurface::Slack));
    let graph = WorkflowBuilder::new("flow")
        .then(
            TypedStep::agent("reply", agent.registration(), Effect::Pure)
                .review_if(true, "reviewer"),
        )
        .build()?;
    agent.on_message(&mut config, graph)?;
    config.conversation_store = Some(Arc::new(MemoryRunStore::default()));
    Application::from_config(config)
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn publish_on_another_replica_and_resume() -> Result<()> {
    let name = format!(
        "catalog-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    );
    let app = open(&name)?;
    let ba = VerifiedCaller::new("reviewer")?;
    let before = app.run_workflow("flow", "before", json!("hello"), Invocation::default())?;
    assert_eq!(before.context.config_generation, Some(1));
    assert_eq!(before.status, RunStatus::WaitingForApproval);
    let second = open(&name)?;
    assert!(
        second
            .save_edit(
                &ba,
                1,
                "agent/sales".into(),
                json!({"name":"sales","max_model_calls":999})
            )
            .is_err()
    );
    let draft = second.save_edit(&ba, 1, "prompt/sales".into(), json!({"text":"published"}))?;
    assert_eq!(app.invoke("sales", "hello")?, "original");
    second.publish_edit(&ba, &draft.id)?;
    assert_eq!(app.invoke("sales", "hello")?, "published");
    drop(app);
    let restarted = open(&name)?;
    assert_eq!(restarted.invoke("sales", "hello")?, "published");
    restarted.decide("before", "main/0:reply", &ba, true)?;
    let resumed = restarted.resume_workflow("before")?;
    assert_eq!(resumed.output, Some(json!("original")));
    assert_eq!(restarted.component_history("prompt/sales")?.len(), 2);
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn add_surface_is_authorized_durable_and_conversation_scoped() -> Result<()> {
    let name = format!(
        "surfaces-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    );
    let app = open(&name)?;
    let replica = open(&name)?;
    let actor = VerifiedCaller::new("reviewer")?;
    let send = |a: &Application<'static, PostgresStore>, surface: &str, id: &str| {
        a.dispatch(
            IncomingEvent {
                trigger: "user-message".into(),
                target: Some("sales".into()),
                thread: Some("same-thread".into()),
                surface: Some(surface.into()),
                event_id: id.into(),
                conversation: None,
                payload: json!("hello"),
            },
            &actor,
            None,
        )
    };
    let option = r#"surface-option/["sales","sales-slack"]"#;
    let binding = r#"binding/["sales","sales-slack"]"#;
    let config = json!({"destination":"sales-slack"});
    assert!(!app.snapshot(None)?.components.contains_key(binding));
    assert!(send(&replica, "sales-slack", "before").is_err());
    assert!(
        app.save_edit(&actor, 1, option.into(), json!({"destination":"unknown"}))
            .is_err()
    );
    assert!(
        app.save_edit(
            &actor,
            1,
            r#"surface-option/["sales","unknown"]"#.into(),
            config.clone()
        )
        .is_err()
    );
    let draft = app.save_edit(&actor, 1, option.into(), config.clone())?;
    let stale = app.save_edit(&actor, 1, option.into(), config.clone())?;
    assert!(send(&replica, "sales-slack", "draft").is_err());
    let published = app.publish_edit(&actor, &draft.id)?;
    assert!(published.components.contains_key(binding));
    assert!(replica.publish_edit(&actor, &stale.id).is_err());
    assert!(
        app.save_edit(&actor, published.generation, option.into(), config)
            .is_err()
    );
    let first = send(&replica, "sales-slack", "first")?;
    let second = send(&replica, "web", "second")?;
    assert!(first.conversation.is_some() && second.conversation.is_some());
    assert_ne!(first.conversation, second.conversation);
    assert_eq!(
        first.run.context.config_generation,
        Some(published.generation)
    );
    let reopened = open(&name)?;
    assert!(reopened.snapshot(None)?.components.contains_key(binding));
    assert!(!reopened.snapshot(Some(1))?.components.contains_key(binding));
    send(&reopened, "sales-slack", "reopened")?;
    for enabled in [false, true] {
        let generation = reopened.snapshot(None)?.generation;
        let edit = reopened.save_edit(
            &actor,
            generation,
            option.into(),
            json!({"destination":"sales-slack","enabled":enabled}),
        )?;
        let now = reopened.publish_edit(&actor, &edit.id)?;
        assert_eq!(now.components[binding].config["enabled"], enabled);
        let check = send(&replica, "sales-slack", &format!("toggle-{generation}"));
        assert_eq!(check.is_ok(), enabled);
        send(&replica, "web", &format!("unaffected-{generation}"))?;
    }
    let generation = reopened.snapshot(None)?.generation;
    let web = reopened.save_edit(
        &actor,
        generation,
        r#"binding/["sales","web"]"#.into(),
        json!({"enabled":false}),
    )?;
    reopened.publish_edit(&actor, &web.id)?;
    assert!(send(&replica, "web", "denied").is_err());
    send(&replica, "sales-slack", "still-enabled")?;
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn restore_complete_agent_atomically() -> Result<()> {
    let name = format!(
        "restore-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    );
    let app = open(&name)?;
    let actor = VerifiedCaller::new("publisher")?;
    let publish = |base, key: &str, config| -> Result<()> {
        let d = app.save_edit(&actor, base, key.into(), config)?;
        app.publish_edit(&actor, &d.id)?;
        Ok(())
    };
    let mut agent = app.snapshot(None)?.components["agent/sales"].config.clone();
    agent["name"] = json!("New display name");
    publish(1, "agent/sales", agent.clone())?;
    publish(2, "prompt/sales", json!({"text":"changed"}))?;
    publish(3, r#"binding/["sales","web"]"#, json!({"enabled":false}))?;
    publish(
        4,
        r#"surface-option/["sales","sales-slack"]"#,
        json!({"destination":"sales-slack"}),
    )?;
    let second = open(&name)?;
    assert!(
        app.restore_agent(&actor, "sales", 5, 2, |key| !key.starts_with("prompt/"))
            .is_err()
    );
    assert!(app.restore_agent(&actor, "sales", 4, 2, |_| true).is_err());
    assert!(app.restore_agent(&actor, "sales", 5, 0, |_| true).is_err());
    assert_eq!(app.snapshot(None)?.generation, 5);
    let restored = app.restore_agent(&actor, "sales", 5, 2, |_| true)?;
    assert_eq!(restored.generation, 6);
    assert!(
        second
            .restore_agent(&actor, "sales", 5, 1, |_| true)
            .is_err()
    );
    let restarted = open(&name)?;
    let history = restarted.agent_history("sales")?;
    assert_eq!(history.len(), 6);
    assert_eq!(history[0].components, history[4].components);
    assert_eq!(history[0].components["agent/sales"].config, agent);
    assert_eq!(restarted.invoke("sales", "hello")?, "original");
    assert_eq!(
        restored.components[r#"binding/["sales","web"]"#].config["enabled"],
        true
    );
    let binding = r#"binding/["sales","sales-slack"]"#;
    assert!(!restored.components.contains_key(binding));
    assert!(
        restarted
            .restore_agent(&actor, "sales", 6, 5, |_| true)?
            .components
            .contains_key(binding)
    );
    assert_eq!(restarted.invoke("sales", "hello")?, "changed");
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn internal_agent_with_typed_workflow_uses_versioned_models_and_schemas() -> Result<()> {
    use std::sync::Mutex;
    struct Capture(Arc<Mutex<Vec<String>>>);
    impl ModelProvider for Capture {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.lock().unwrap().push(r.model.clone());
            Ok(ModelResponse::text(&r.model, r#"{"count":7}"#))
        }
    }
    let seen = Arc::new(Mutex::new(Vec::new()));
    let app_id = format!(
        "internal-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    );
    let build = || -> Result<Application<'static, PostgresStore>> {
        let mut config = ApplicationConfig::new(PostgresStore::connect_local(
            &std::env::var("AGENT360_TEST_POSTGRES").unwrap(),
        )?);
        config.runtime.application = app_id.clone();
        for key in ["analyst", "other"] {
            let registration = AgentBuilder::new(key)
                .model(Model::new(Capture(seen.clone()), "model-a"))
                .studio_models(["model-b"])
                .instructions("Count")
                .build()?
                .registration();
            if key == "analyst" {
                let graph = WorkflowBuilder::new("count")
                    .then(TypedStep::<
                        serde_json::Value,
                        std::collections::BTreeMap<String, u32>,
                    >::structured_agent(
                        "compute", &registration, Effect::Pure
                    ))
                    .build()?;
                config.workflows.push(("count".into(), graph));
            }
            config.agents.push(registration);
        }
        Application::from_config(config)
    };
    let app = build()?;
    let actor = VerifiedCaller::new("publisher")?;
    let publish = |base, key: &str, config| -> Result<()> {
        let d = app.save_edit(&actor, base, key.into(), config)?;
        app.publish_edit(&actor, &d.id)?;
        Ok(())
    };
    let key = "agent/analyst";
    let mut settings = app.snapshot(None)?.components[key].config.clone();
    assert_eq!(settings["internal"], true);
    assert!(!app.has_chat_triggered_workflow("analyst", "web", "user-message"));
    assert!(publish(1, "model/analyst", json!({"model":"unregistered"})).is_err());
    settings["input_schema"] = json!({"type":"object","required":["seats"],"properties":{"seats":{"type":"integer","minimum":1}}});
    settings["output_schema"] =
        json!({"type":"object","required":["count"],"properties":{"count":{"type":"integer"}}});
    publish(1, key, settings.clone())?;
    let run = |id: &str, payload| app.run_workflow("count", id, payload, Invocation::default());
    assert_eq!(run("bad", json!({"seats":0}))?.status, RunStatus::Failed);
    assert!(seen.lock().unwrap().is_empty());
    let valid = json!({"seats":7});
    assert_eq!(
        run("before", valid.clone())?.output,
        Some(json!({"count":7}))
    );
    publish(2, "model/analyst", json!({"model":"model-b"}))?;
    assert_eq!(
        run("after", valid.clone())?.output,
        Some(json!({"count":7}))
    );
    app.invoke("other", "ordinary text")?;
    assert_eq!(*seen.lock().unwrap(), ["model-a", "model-b", "model-a"]);
    settings["output_schema"]["required"] = json!(["missing"]);
    publish(3, key, settings)?;
    let rejected = run("invalid-output", valid.clone())?;
    assert_eq!(rejected.status, RunStatus::Failed);
    assert!(rejected.output.is_none());
    let reopened = build()?;
    assert_eq!(
        reopened.snapshot(None)?.components["model/analyst"].config["model"],
        "model-b"
    );
    reopened.restore_agent(&actor, "analyst", 4, 2, |_| true)?;
    assert_eq!(run("restored", valid)?.output, Some(json!({"count":7})));
    assert_eq!(seen.lock().unwrap().last().unwrap(), "model-a");
    Ok(())
}
#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn internal_switch_preserves_web_binding_and_workflow() -> Result<()> {
    let app = open(&format!(
        "exposure-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ))?;
    let actor = VerifiedCaller::new("publisher")?;
    let mut config = app.snapshot(None)?.components["agent/sales"].config.clone();
    let dispatch = |id: &str| {
        app.dispatch(
            IncomingEvent {
                trigger: "user-message".into(),
                event_id: id.into(),
                target: Some("sales".into()),
                surface: Some("web".into()),
                thread: Some(id.into()),
                conversation: None,
                payload: json!("hello"),
            },
            &actor,
            None,
        )
    };
    assert!(dispatch("initial").is_ok());
    config["internal"] = json!(true);
    let edit = app.save_edit(&actor, 1, "agent/sales".into(), config)?;
    app.publish_edit(&actor, &edit.id)?;
    assert!(dispatch("blocked").is_err());
    assert_eq!(
        app.run_workflow("flow", "internal", json!("hello"), Invocation::default())?
            .status,
        RunStatus::WaitingForApproval
    );
    app.restore_agent(&actor, "sales", 2, 1, |_| true)?;
    assert!(dispatch("resumed").is_ok());
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn shared_step_schemas_follow_definition_version_and_survive_restart() -> Result<()> {
    let name = format!(
        "steps-{}",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    );
    let build = || -> Result<Application<'static, PostgresStore>> {
        let mut config = ApplicationConfig::new(PostgresStore::connect_local(
            &std::env::var("AGENT360_TEST_POSTGRES").unwrap(),
        )?);
        config.runtime.application = name.clone();
        let registration = AgentBuilder::new("echo")
            .model(Model::new(Fixture, "fixture"))
            .instructions("original")
            .build()?
            .registration();
        for (flow, def, version) in [
            ("a", "shared", "1"),
            ("b", "shared", "1"),
            ("c", "shared", "2"),
            ("d", "other", "1"),
        ] {
            let graph = WorkflowBuilder::new(flow)
                .then(
                    TypedStep::agent("reply", &registration, Effect::Pure)
                        .definition(def)
                        .version(version),
                )
                .build()?;
            config.workflows.push((flow.into(), graph));
        }
        config.agents.push(registration);
        Application::from_config(config)
    };
    let app = build()?;
    let key = app.step_schema_key(r#"["a","reply"]"#).unwrap();
    assert_eq!(app.step_schema_uses(&key).len(), 2);
    let actor = VerifiedCaller::new("developer")?;
    let defaults = app.snapshot(None)?.components[&key].config.clone();
    for bad in [
        json!({"type":"object"}),
        json!({"type":"string","$ref":"https://invalid.example"}),
        json!({"type":"string","maxLength":-1}),
    ] {
        for field in ["input_schema", "output_schema"] {
            let mut edit = defaults.clone();
            edit[field] = bad.clone();
            assert!(app.save_edit(&actor, 1, key.clone(), edit).is_err());
        }
    }
    let edit=app.save_edit(&actor,1,key.clone(),json!({"input_schema":{"type":"string","minLength":3},"output_schema":{"type":"string","maxLength":4}}))?;
    app.publish_edit(&actor, &edit.id)?;
    let restarted = build()?;
    for flow in ["a", "b", "c", "d"] {
        let run = restarted.run_workflow(flow, flow, json!("x"), Invocation::default())?;
        assert_eq!(run.status == RunStatus::Failed, matches!(flow, "a" | "b"));
    }
    let rejected = restarted.run_workflow("a", "output", json!("hello"), Invocation::default())?;
    assert_eq!(rejected.status, RunStatus::Failed);
    assert!(rejected.output.is_none());
    assert!(
        restarted
            .save_edit(&actor, 1, key.clone(), defaults.clone())
            .is_err()
    );
    let restore = restarted.save_edit(&actor, 2, key.clone(), defaults)?;
    restarted.publish_edit(&actor, &restore.id)?;
    assert_eq!(restarted.component_history(&key)?.len(), 3);
    assert!(
        restarted
            .run_workflow("b", "restored", json!("x"), Invocation::default())?
            .output
            .is_some()
    );
    Ok(())
}

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn atomic_prompt_and_limit_then_tool_selection() -> Result<()> {
    struct Probe;
    impl ModelProvider for Probe {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            let mut response = ModelResponse::text(
                &r.model,
                format!("{}:{}", r.messages[0].text_content(), r.tools.len()),
            );
            if !r.tools.is_empty() && r.messages.len() == 2 {
                response.finish_reason = agent360_core::FinishReason::ToolCalls;
                response.content = vec![agent360_core::ContentBlock::ToolCall {
                    id: "a".into(),
                    name: "echo".into(),
                    arguments: json!({"text":"ok"}),
                }];
            }
            Ok(response)
        }
    }
    let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
    let mut config = ApplicationConfig::new(db);
    config.runtime.application = agent360_core::telemetry::TraceContext::fresh().trace_id;
    let agent = AgentBuilder::new("sales")
        .model(Model::new(Probe, "fixture"))
        .instructions("old")
        .max_model_calls(2)
        .tool(echo::register())
        .build()?;
    config.agents.push(agent.registration());
    let app = Application::from_config(config)?;
    let ba = VerifiedCaller::new("editor")?;
    assert_eq!(app.invoke("sales", "hello")?, "old:1");
    let mut agent = app.snapshot(None)?.components["agent/sales"].config.clone();
    agent["max_model_calls"] = json!(1);
    let limit = app.save_edit(&ba, 1, "agent/sales".into(), agent)?;
    let prompt = app.save_edit(&ba, 1, "prompt/sales".into(), json!({"text":"new"}))?;
    let preview = app.preview_edit(&prompt)?;
    assert!(
        preview["simulation"]["output"]
            .as_str()
            .unwrap()
            .starts_with("new\nQualify Acme")
    );
    let ids = [prompt.id, limit.id];
    assert!(
        app.publish_edits(&ba, &ids, |k| k.starts_with("prompt/"))
            .is_err()
    );
    assert_eq!(app.invoke("sales", "hello")?, "old:1");
    assert_eq!(app.publish_edits(&ba, &ids, |_| true)?.generation, 2);
    assert!(app.invoke("sales", "hello").is_err());
    let tool = app.save_edit(
        &ba,
        2,
        r#"agent-tool/["sales","echo"]"#.into(),
        json!({"enabled":false}),
    )?;
    app.publish_edit(&ba, &tool.id)?;
    assert_eq!(app.invoke("sales", "hello")?, "new:0");
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn bounded_step_parameters_are_pinned_at_approval() -> Result<()> {
    struct Clip;
    impl GraphTask for Clip {
        fn parameter_limits(&self) -> std::collections::BTreeMap<String, u64> {
            [("length".into(), 5)].into()
        }
        fn execute(
            &self,
            input: serde_json::Value,
            _: &dyn StepHost,
            context: &Invocation,
        ) -> Result<TaskOutcome> {
            Ok(TaskOutcome::Completed(json!(
                input
                    .as_str()
                    .unwrap()
                    .chars()
                    .take(context.step_parameters["length"] as usize)
                    .collect::<String>()
            )))
        }
    }
    let mut config = ApplicationConfig::new(PostgresStore::connect_local(
        &std::env::var("AGENT360_TEST_POSTGRES").unwrap(),
    )?);
    config.runtime.application = agent360_core::telemetry::TraceContext::fresh().trace_id;
    let agent = AgentBuilder::new("sales")
        .model(Model::new(Fixture, "fixture"))
        .instructions("original")
        .build()?
        .registration();
    let mut graph = WorkflowBuilder::new("clip")
        .then(TypedStep::agent("reply", &agent, Effect::Pure).review_if(true, "editor"))
        .build()?;
    graph.nodes.get_mut("reply").unwrap().task = Arc::new(Clip);
    config.workflows.push(("clip".into(), graph));
    config.agents.push(agent);
    let app = Application::from_config(config)?;
    let actor = VerifiedCaller::new("editor")?;
    let start = |id| app.run_workflow("clip", id, json!("abcdef"), Invocation::default());
    let finish = |id| -> Result<_> {
        app.decide(id, "main/0:reply", &actor, true)?;
        Ok(app.resume_workflow(id)?.output)
    };
    start("prior")?;
    let key = r#"step/["clip","reply"]"#;
    let mut value = app.snapshot(None)?.components[key].config.clone();
    value["parameter_length"] = json!(6);
    assert!(app.save_edit(&actor, 1, key.into(), value.clone()).is_err());
    value["parameter_length"] = json!(2);
    let draft = app.save_edit(&actor, 1, key.into(), value)?;
    app.publish_edit(&actor, &draft.id)?;
    start("after")?;
    assert_eq!(finish("prior")?, Some(json!("abcde")));
    assert_eq!(finish("after")?, Some(json!("ab")));
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn publish_tools_per_agent_and_preserve_pinned_runs() -> Result<()> {
    struct Tools;
    impl ModelProvider for Tools {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            Ok(ModelResponse::text(&r.model, r.tools.len().to_string()))
        }
    }
    let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
    let mut config = ApplicationConfig::new(db);
    config.runtime.application = agent360_core::telemetry::TraceContext::fresh().trace_id;
    for name in ["sales", "hr"] {
        let agent = AgentBuilder::new(name)
            .model(Model::new(Tools, "fixture"))
            .tool(echo::register())
            .build()?;
        let registration = agent.registration();
        if name == "sales" {
            let graph = WorkflowBuilder::new("review")
                .then(
                    TypedStep::agent("reply", &registration, Effect::Pure)
                        .review_if(true, "reviewer"),
                )
                .build()?;
            config.workflows.push(("review".into(), graph));
        }
        config.agents.push(registration);
    }
    let app = Application::from_config(config)?;
    let actor = VerifiedCaller::new("reviewer")?;
    let key = r#"agent-tool/["sales","echo"]"#;
    let draft = app.save_edit(&actor, 1, key.into(), json!({"enabled":false}))?;
    let stale = app.save_edit(&actor, 1, key.into(), json!({"enabled":false}))?;
    assert_eq!(app.invoke("sales", "a")?, "1");
    assert_eq!(app.preview_edit(&draft)?["after"]["enabled"], false);
    app.publish_edit(&actor, &draft.id)?;
    assert!(app.publish_edit(&actor, &stale.id).is_err());
    assert_eq!(app.invoke("sales", "a")?, "0");
    assert_eq!(app.invoke("hr", "a")?, "1");
    let pinned = app.run_workflow("review", "pinned", json!("a"), Invocation::default())?;
    assert_eq!(pinned.status, RunStatus::WaitingForApproval);
    let enable = app.save_edit(&actor, 2, key.into(), json!({"enabled":true}))?;
    assert_eq!(app.invoke("sales", "a")?, "0");
    app.publish_edit(&actor, &enable.id)?;
    assert_eq!(app.invoke("sales", "a")?, "1");
    app.decide("pinned", "main/0:reply", &actor, true)?;
    assert_eq!(app.resume_workflow("pinned")?.output, Some(json!("0")));
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn agent_review_keeps_unrelated_changes_and_rejects_changed_tools() -> Result<()> {
    let name = agent360_core::telemetry::TraceContext::fresh().trace_id;
    let create = |with_tool: bool| -> Result<_> {
        let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
        let mut config = ApplicationConfig::new(db);
        config.runtime.application = name.clone();
        config
            .runtime
            .studio_tests
            .insert("agent/sales".into(), json!("example"));
        for agent in ["sales", "hr"] {
            let builder = AgentBuilder::new(agent)
                .model(Model::new(Fixture, "fixture"))
                .instructions("original");
            let builder = if agent == "sales" && with_tool {
                builder.tool(echo::register())
            } else {
                builder
            };
            config.agents.push(builder.build()?.registration());
        }
        Application::from_config(config)
    };
    let app = create(false)?;
    let actor = VerifiedCaller::new("publisher")?;
    for (base, key) in [(1, "prompt/sales"), (2, "prompt/hr")] {
        let draft = app.save_edit(&actor, base, key.into(), json!({"text":"edited"}))?;
        app.publish_edit(&actor, &draft.id)?;
    }
    assert!(
        app.studio_test_report("agent/sales", json!("hello"), 2)
            .is_err()
    );
    let report = app.studio_test_report("agent/sales", json!("hello"), 3)?;
    assert_eq!(report["tested_generation"], 3);
    let restored = app.restore_agent(&actor, "sales", 3, 1, |_| true)?;
    assert_eq!(
        restored.components["prompt/sales"].config["text"],
        "original"
    );
    assert_eq!(restored.components["prompt/hr"].config["text"], "edited");
    let generations: Vec<_> = app
        .agent_history("sales")?
        .iter()
        .map(|v| v.generation)
        .collect();
    let publications = app.studio_publications(&actor, &generations)?;
    assert_eq!(publications.keys().copied().collect::<Vec<_>>(), vec![2, 4]);
    assert!(publications[&4].by_viewer && publications[&4].published_ms > 0);
    let other = app.studio_publications(&VerifiedCaller::new("reader")?, &generations)?;
    assert!(!other[&2].by_viewer);
    let changed = create(true)?;
    let before = changed.snapshot(None)?;
    assert!(
        before
            .components
            .contains_key(r#"agent-tool/["sales","echo"]"#)
    );
    assert!(
        changed
            .restore_agent(&actor, "sales", before.generation, 2, |_| true)
            .is_err()
    );
    assert_eq!(changed.snapshot(None)?.generation, before.generation);
    Ok(())
}
