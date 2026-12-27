use agent360_sdk::{builtins::SLACK_MESSAGE, prelude::EchoProvider, *};
use std::collections::BTreeSet;
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "fixture");
const PROMPT: ProjectSource = ProjectSource::new("src/agent360_src/agents/prompts/help.md", "help");
#[derive(serde::Deserialize, JsonSchema)]
struct Echo {
    text: String,
}
fn echo() -> (String, std::sync::Arc<dyn Tool>) {
    inferred_tool("echo", "Repeat", |v: Echo| Ok(v.text))
}
fn agent(id: &str, flow: &str) -> ProjectAgent {
    ProjectAgent::new(id, SRC, PROMPT, "offline")
        .tool("echo")
        .surface("slack")
        .message_flow(flow)
}
fn flow(id: &str, target: &str) -> Result<Graph> {
    WorkflowBuilder::new(id)
        .then(TypedStep::agent_key("answer", target, Effect::Reconcile))
        .build()
}
fn explicit() -> Result<Project> {
    Project::builder("example", SRC)
        .channel_event(SLACK_MESSAGE, SRC)
        .tool(echo(), SRC)
        .model("offline", Model::new(EchoProvider, "fixture/echo"), SRC)
        .surface("slack", ChatSurface::Slack, SRC)
        .agent(agent("one", "first"))
        .agent(agent("two", "second"))
        .workflow(flow("first", "one")?, SRC)
        .workflow(flow("second", "two")?, SRC)
        .bind_message(SLACK_MESSAGE, "one", "slack")
        .bind_message(SLACK_MESSAGE, "two", "slack")
        .build()
}
#[test]
fn two_routes_one_reusable_trigger() -> Result<()> {
    let base = project! {"example",SRC;
    channel_event(SLACK_MESSAGE,SRC);
    tool(echo(),SRC);model("offline",Model::new(EchoProvider,"fixture/echo"),SRC);
    surface("slack",ChatSurface::Slack,SRC);
    agent(agent("one","first"));agent(agent("two","second"));
    workflow(flow("first","one")?,SRC);workflow(flow("second","two")?,SRC);
    };
    let concise = register! {base;
    bind_message(SLACK_MESSAGE,"one","slack");bind_message(SLACK_MESSAGE,"two","slack");
    }
    .build()?;
    let original = explicit()?;
    assert_eq!(
        serde_json::to_value(concise.source_index()?).unwrap(),
        serde_json::to_value(original.source_index()?).unwrap()
    );
    let host = concise.host()?;
    let app = host.application();
    let full = app.composition_inventory()?;
    assert_eq!(
        full,
        original.host()?.application().composition_inventory()?
    );
    assert!(full.definitions.keys().all(|k| matches!(
        k.split_once('/').unwrap().0,
        "agent" | "workflow" | "trigger-preset" | "tool"
    )));
    let key = "trigger-preset/slack-message".to_string();
    let q = inventory::Browse {
        key: Some(key.clone()),
        ..Default::default()
    };
    let visible = app.browse_registry(DiscoveryScope::All, false, &q)?;
    assert_eq!(visible["items"].as_array().unwrap().len(), 2);
    let allowed = BTreeSet::from([
        key,
        "workflow/first".into(),
        "workflow/second".into(),
        "route/[\"user-message\",\"one\"]".into(),
    ]);
    let restricted = app.browse_registry(DiscoveryScope::Only(&allowed), false, &q)?;
    assert_eq!(restricted["items"].as_array().unwrap().len(), 1);
    assert!(!restricted.to_string().contains("second"));
    let only = project! {"empty",SRC;channel_event(SLACK_MESSAGE,SRC);}
        .build()?
        .host()?;
    assert!(
        only.application()
            .definitions()
            .values()
            .all(|d| d.kind != "route")
    );
    assert!(only.application().composition_inventory()?.uses.is_empty());
    assert!(
        project! {"empty",SRC;bind_message(SLACK_MESSAGE,"one","slack");}
            .build()
            .is_err()
    );
    Ok(())
}

#[test]
fn live_named_access_is_project_scoped() -> Result<()> {
    let project = explicit()?;
    let foreign = explicit()?.host()?;
    let host = project.host()?;
    let app = host.application();
    assert_eq!(project.agents().count(), 2);
    assert_eq!(project.workflows().count(), 2);
    assert_eq!(app.agents().count(), 2);
    assert!(project.agent("first").is_err());
    assert!(project.workflow("one").is_err());
    assert!(project.tool("one").is_err());
    let agent = project.agent("one")?;
    assert!(agent.bind(foreign.application()).is_err());
    let live = agent.bind(app)?;
    assert_eq!(live.execute("hello")?, app.agent("one")?.execute("hello")?);
    assert_eq!(app.workflow("first")?.id, project.workflow("first")?.id);
    assert!(app.agent("first").is_err());
    let project = project! {"math",SRC;
     step_body(Function::new("double","Double",|n:u32|Ok(n*2)),SRC);
     tool(inferred_tool("triple","Triple",|n:u32|Ok(n*3)),SRC);
    }
    .build()?;
    let host = project.host()?;
    assert_eq!(project.step("double")?.invoke(4.into())?, 8);
    assert_eq!(host.application().step("double")?.invoke(4.into())?, 8);
    assert_eq!(project.tool("triple")?.invoke(4.into())?, 12);
    assert_eq!(host.application().tool("triple")?.invoke(4.into())?, 12);
    assert!(project.step("triple").is_err());
    assert!(project.tool("double").is_err());
    assert!(
        Project::builder("math", SRC)
            .resource_workflow(
                |p| {
                    p.reply()?;
                    flow("bad", "one")
                },
                SRC
            )
            .build()
            .is_err()
    );
    Ok(())
}

#[test]
fn selected_channels_own_default_or_custom_inbound_events() -> Result<()> {
    use authoring::Named;
    let base = || {
        Ok::<_, Error>(
            Project::builder("example", SRC)
                .tool(echo(), SRC)
                .model("offline", Model::new(EchoProvider, "fixture/echo"), SRC)
                .agent(agent("one", "first"))
                .workflow(flow("first", "one")?, SRC),
        )
    };
    let channel = |policy| Named::new("slack", SRC, policy);
    // Explicit USER_MESSAGE remains compatible, but channels need no type declaration.
    channel(AgentChannel::slack())
        .select_channel(base()?.trigger_type(builtins::USER_MESSAGE)?)?
        .build()?;
    let selected = base;
    let custom = TriggerPreset {
        id: "customer-message",
        label: "Customer message",
        surface: ChatSurfaceKind::Slack,
    };
    let wrong = TriggerPreset {
        surface: ChatSurfaceKind::Web,
        ..custom
    };
    assert!(
        channel(AgentChannel::slack().event(wrong))
            .select_channel(selected()?)?
            .build()
            .is_err()
    );
    for (settings, expected) in [
        (AgentChannel::slack(), SLACK_MESSAGE),
        (AgentChannel::slack().event(custom), custom),
    ] {
        let project = channel(settings).select_channel(selected()?)?.build()?;
        let host = project.host()?;
        let graph = host.application().composition_inventory()?;
        let keys = graph
            .definitions
            .keys()
            .filter(|k| k.starts_with("trigger-preset/"))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(keys, [format!("trigger-preset/{}", expected.id)]);
        let result = host.application().browse_registry(
            DiscoveryScope::All,
            false,
            &inventory::Browse {
                key: Some(keys[0].clone()),
                ..Default::default()
            },
        )?;
        assert!(result.to_string().contains("workflow/first"), "{result}");
    }
    let inert = channel(AgentChannel::slack())
        .select_channel(Project::builder("unbound", SRC).trigger_type(builtins::USER_MESSAGE)?)?
        .build()?;
    assert!(
        inert
            .host()?
            .application()
            .composition_inventory()?
            .uses
            .is_empty()
    );
    Ok(())
}
