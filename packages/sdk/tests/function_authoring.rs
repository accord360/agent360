use agent360_sdk::{
    Agent, AgentContext, AgentOptions, Application, ApplicationConfig, ComponentCall, Effect,
    Error, Input, Invocation, JsonSchema, MemoryRunStore, ModelProvider, ModelRequest,
    ModelResponse, Result, RunStatus, StepContext, StepOptions, Transition, WorkflowOptions,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
#[serde(deny_unknown_fields)]
struct Request {
    value: u32,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[schemars(crate = "agent360_sdk::schema")]
struct Response {
    doubled: u32,
}

/// Double a positive number.
#[agent360_sdk::tool]
fn double(input: Request) -> Result<Response> {
    if input.value == 0 {
        return Err(Error("positive input required".into()));
    }
    Ok(Response {
        doubled: input.value * 2,
    })
}

/// Prepare the workflow request.
#[agent360_sdk::workflow(name = "pipeline", description = "Explicit typed pipeline")]
fn pipeline(input: Request) -> Result<Response> {
    ENTRY_CALLS.fetch_add(1, Ordering::SeqCst);
    double(input)
}
static ENTRY_CALLS: AtomicUsize = AtomicUsize::new(0);

#[agent360_sdk::step]
fn increment(input: Response) -> Result<Response> {
    Ok(Response {
        doubled: input.doubled + 1,
    })
}
#[agent360_sdk::step]
fn call_tool(input: Request, context: &StepContext<'_>) -> Result<Response> {
    context.call(0, input)
}

struct Provider;
impl ModelProvider for Provider {
    fn complete(&self, request: &ModelRequest) -> agent360_sdk::ModelResult<ModelResponse> {
        let message = request.messages.last().unwrap();
        if matches!(message.role, agent360_sdk::Role::User) {
            Ok(ModelResponse::tool_call(
                "fixture",
                "call-1",
                "double",
                json!({"value":3}),
            ))
        } else {
            Ok(ModelResponse::text(
                "fixture",
                format!("result: {}", message.text_content()),
            ))
        }
    }
}
/// An explicitly configured model and tool loop.
#[agent360_sdk::agent(name = "assistant")]
fn assistant(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&format!("prepared: {input}"))
}

fn options(next: Transition) -> StepOptions {
    StepOptions {
        version: "1".into(),
        input: Input::Root,
        next,
        effect: Effect::Pure,
        reviewer: None,
        references: vec![],
    }
}
fn agent_options() -> AgentOptions {
    AgentOptions {
        instructions: "Double using a tool".into(),
        model: "fixture".into(),
        provider: Arc::new(Provider),
        tools: vec![double::register().1],
        max_model_calls: 3,
        model_options: Default::default(),
        policy: agent360_sdk::AgentPolicy::default(),
    }
}

#[test]
fn tool_infers_both_schemas_keeps_function_callable_and_rejects_bad_input() {
    assert_eq!(double(Request { value: 2 }).unwrap().doubled, 4);
    let metadata = double::metadata();
    assert_eq!(metadata.name, "double");
    assert_eq!(metadata.description, "Double a positive number.");
    assert_eq!(metadata.input_schema["additionalProperties"], false);
    assert_eq!(
        metadata.output_schema["properties"]["doubled"]["type"],
        "integer"
    );
    let (key, tool) = double::register();
    assert_eq!(key, "double");
    assert_eq!(
        tool.invoke(json!({"value":4})).unwrap(),
        json!({"doubled":8})
    );
    assert!(tool.invoke(json!({"value":"wrong"})).is_err());
    assert!(tool.invoke(json!({"value":2,"extra":true})).is_err());
    assert!(tool.invoke(json!({"value":0})).is_err());
    assert_eq!(tool.output_schema(), Some(metadata.output_schema));
}

#[test]
fn workflow_executes_annotated_entry_then_explicit_approved_node_once() {
    ENTRY_CALLS.store(0, Ordering::SeqCst);
    let mut step = options(Transition::End);
    step.input = Input::Previous;
    step.reviewer = Some("reviewer".into());
    let workflow = pipeline::register(WorkflowOptions {
        version: "v2".into(),
        entry: options(Transition::Next("increment".into())),
        nodes: vec![increment::register(step)],
        max_steps: 3,
    })
    .unwrap();
    assert_eq!(pipeline::metadata().description, "Explicit typed pipeline");
    assert!(workflow.1.input.validate(&json!({"value":"bad"})).is_err());
    assert!(workflow.1.output.validate(&json!({"wrong":1})).is_err());
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.workflows.push(workflow);
    let app = Application::from_config(config).unwrap();
    let caller = agent360_sdk::VerifiedCaller::new("reviewer").unwrap();
    let run = app
        .run_workflow("pipeline", "run", json!({"value":5}), Invocation::default())
        .unwrap();
    assert_eq!(run.status, RunStatus::WaitingForApproval);
    assert_eq!(ENTRY_CALLS.load(Ordering::SeqCst), 1);
    let step_key = "main/1:increment";
    app.decide("run", step_key, &caller, true).unwrap();
    let run = app.resume_workflow("run").unwrap();
    assert_eq!(run.status, RunStatus::Succeeded);
    assert_eq!(run.output, Some(json!({"doubled":11})));
    assert_eq!(ENTRY_CALLS.load(Ordering::SeqCst), 1);
}

#[test]
fn declared_step_calls_validate_references_and_use_shared_registered_tools() {
    let make = |reference: &str| {
        let mut step = options(Transition::End);
        step.references = vec![ComponentCall::Tool {
            key: reference.into(),
        }];
        let graph = agent360_sdk::Graph {
            id: "call".into(),
            version: "1".into(),
            start: "call_tool".into(),
            nodes: std::collections::BTreeMap::from([(
                "call_tool".into(),
                call_tool::register(step),
            )]),
            input: agent360_sdk::Contract::typed::<Request>(),
            output: agent360_sdk::Contract::typed::<Response>(),
            max_steps: 1,
        };
        let mut config = ApplicationConfig::new(MemoryRunStore::default());
        config.tools.push(double::register());
        config.workflows.push(("call".into(), graph));
        config
    };
    assert!(Application::from_config(make("missing")).is_err());
    let app = Application::from_config(make("double")).unwrap();
    let run = app
        .run_workflow(
            "call",
            "tool-run",
            json!({"value":6}),
            Invocation::default(),
        )
        .unwrap();
    assert_eq!(run.output, Some(json!({"doubled":12})));
}

#[test]
fn agent_handler_preserves_metadata_model_settings_and_tool_reports() {
    let options = agent_options();
    let agent = Agent::new("assistant", &options.instructions, &options.model);
    let invocation = Invocation::default();
    let context = AgentContext::new(&agent, &options, &invocation);
    assert!(assistant("direct".into(), &context).unwrap().contains("6"));
    let registration = assistant::register(agent_options());
    let agent360_sdk::AgentRegistration::Handler {
        agent, executor, ..
    } = &registration
    else {
        panic!("wrong registration")
    };
    assert_eq!(agent.model, "fixture");
    assert_eq!(agent.max_model_calls, 3);
    let report = executor.execute_report("test", &Invocation::default());
    assert!(report.result.unwrap().contains("6"));
    assert_eq!(report.tools.len(), 1);
    assert_eq!(report.tools[0].tool, "double");
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.agents.push(registration);
    let app = Application::from_config(config).unwrap();
    assert_eq!(app.components()[0].kind, agent360_sdk::ComponentKind::Agent);
    assert!(app.invoke("assistant", "test").unwrap().contains("6"));
}

#[test]
fn workflow_registration_rejects_duplicate_nodes_and_unknown_edges() {
    assert!(
        pipeline::register(WorkflowOptions {
            version: "1".into(),
            entry: options(Transition::Next("missing".into())),
            nodes: vec![],
            max_steps: 2
        })
        .is_err()
    );
    let mut node = increment::register(options(Transition::End));
    node.id = "pipeline".into();
    let error = pipeline::register(WorkflowOptions {
        version: "1".into(),
        entry: options(Transition::End),
        nodes: vec![node],
        max_steps: 2,
    })
    .err()
    .unwrap();
    assert!(error.0.contains("duplicate"));
}

#[test]
fn legacy_function_like_macros_still_register_through_the_sdk() {
    let tool = agent360_sdk::typed_tool!("legacy", "compatibility", |input: u32| Ok(input + 1));
    assert_eq!(tool.1.invoke(json!(1)).unwrap(), json!(2));
    let registration = agent360_sdk::agent_registration!(
        "legacy",
        "instructions",
        "fixture",
        Arc::new(Provider),
        [tool.1],
        description = "Legacy agent"
    );
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.agents.push(registration);
    assert!(Application::from_config(config).is_ok());
}

use agent360_sdk as renamed_sdk;

#[renamed_sdk::tool(sdk = renamed_sdk, name = "aliased", description = "Explicit metadata")]
fn aliased_tool(input: u32) -> renamed_sdk::Result<u32> {
    Ok(input + 2)
}

#[test]
fn renamed_sdk_path_and_explicit_metadata_are_supported() {
    let metadata = aliased_tool::metadata();
    assert_eq!(metadata.name, "aliased");
    assert_eq!(metadata.description, "Explicit metadata");
    assert_eq!(
        aliased_tool::register().1.invoke(json!(2)).unwrap(),
        json!(4)
    );
}

#[agent360_sdk::agent]
fn failing_agent(input: String, context: &AgentContext<'_>) -> Result<String> {
    context.complete(&input)?;
    Err(Error("handler rejected the completed result".into()))
}

#[test]
fn handler_failure_preserves_completed_tool_exchanges() {
    let agent360_sdk::AgentRegistration::Handler { executor, .. } =
        failing_agent::register(agent_options())
    else {
        panic!("wrong registration")
    };
    let report = executor.execute_report("test", &Invocation::default());
    assert!(report.result.unwrap_err().0.contains("handler rejected"));
    assert_eq!(report.tools.len(), 1);
    assert_eq!(report.tools[0].tool, "double");
}

#[test]
fn annotated_agents_own_policy_and_validate_all_policy_references() {
    let mut options = agent_options();
    options.policy.surfaces.insert("missing-surface".into());
    let registration = assistant::register(options);
    assert!(
        registration
            .agent()
            .policy
            .surfaces
            .contains("missing-surface")
    );
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.agents.push(registration);
    assert!(
        Application::from_config(config)
            .err()
            .unwrap()
            .0
            .contains("policy")
    );

    let mut options = agent_options();
    options
        .policy
        .allowed_subagents
        .insert("missing-child".into());
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.agents.push(assistant::register(options));
    assert!(
        Application::from_config(config)
            .err()
            .unwrap()
            .0
            .contains("policy")
    );
}

#[test]
fn constructor_and_compatibility_macro_keep_policy_on_the_agent() {
    let policy = agent360_sdk::AgentPolicy {
        short_term_messages: 7,
        ..Default::default()
    };
    let registration = agent360_sdk::agent_registration!(
        "owned-policy",
        "instructions",
        "fixture",
        Arc::new(Provider),
        [],
        policy = policy.clone()
    );
    assert_eq!(registration.agent().policy.short_term_messages, 7);
    let agent = Agent::new("constructor", "instructions", "fixture").with_policy(policy);
    assert_eq!(agent.policy.short_term_messages, 7);
    assert!(
        Agent::new("default", "instructions", "fixture")
            .policy
            .surfaces
            .is_empty()
    );
}

#[test]
fn registry_schema_matches_builder_and_macro_and_round_trips() -> Result<()> {
    use agent360_sdk::{ComponentDescriptor, ComponentMetadata, DiscoveryScope, inferred_tool};
    let metadata = double::metadata();
    let round_trip: ComponentMetadata =
        serde_json::from_value(serde_json::to_value(&metadata).unwrap()).unwrap();
    assert_eq!(round_trip, metadata);
    let builder = inferred_tool("double", &metadata.description, double);
    let declaration = double::register();
    for (_, tool) in [&builder, &declaration] {
        assert_eq!(tool.definition().input_schema, metadata.input_schema);
        assert_eq!(tool.output_schema().as_ref(), Some(&metadata.output_schema));
    }
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config.agents.push(assistant::register(agent_options()));
    config.tools.push(builder);
    assert!(config.validate_manifest().is_empty());
    let app = Application::from_config(config)?;
    let view = app.registry(DiscoveryScope::All);
    let descriptor = view.resolve("tool/double")?;
    assert_eq!(view.list().filter(|entry| entry.id == "double").count(), 1);
    assert_eq!(
        descriptor.input_schema.as_ref().unwrap()["properties"]["value"]["type"],
        "integer"
    );
    assert_eq!(
        descriptor.output_schema.as_ref().unwrap()["properties"]["doubled"]["type"],
        "integer"
    );
    let round_trip: ComponentDescriptor =
        serde_json::from_value(serde_json::to_value(descriptor).unwrap()).unwrap();
    assert_eq!(&round_trip, descriptor);
    Ok(())
}

#[test]
fn registry_rejects_duplicate_manifest_and_conflicting_contracts_without_partial_registration()
-> Result<()> {
    use agent360_sdk::{DiscoveryScope, inferred_tool};
    let mut config = ApplicationConfig::new(MemoryRunStore::default());
    config
        .tools
        .extend([double::register(), double::register()]);
    config.agents.extend([
        assistant::register(agent_options()),
        assistant::register(agent_options()),
    ]);
    let errors = config.validate_manifest();
    assert_eq!(errors.len(), 2);
    assert!(errors[0].0.contains("agent/assistant"));
    assert!(errors[1].0.contains("tool/double"));
    assert!(Application::from_config(config).is_err());

    let mut app = Application::new(MemoryRunStore::default());
    app.register_tool("double", double::register().1)?;
    let conflicting = inferred_tool("double", "different output", |_: Request| Ok(false));
    let first = inferred_tool("first", "staged", |x: u32| Ok(x));
    assert!(
        app.register_owned_agent(
            "failed",
            Agent::new("failed", "test", "fixture"),
            Arc::new(Provider),
            vec![first.1, conflicting.1]
        )
        .is_err()
    );
    let view = app.registry(DiscoveryScope::All);
    assert_eq!(view.list().len(), 1);
    assert!(view.resolve("agent/failed").is_err());
    assert!(view.resolve("tool/first").is_err());
    assert_eq!(
        app.tool("double")?.invoke(json!({"value":3}))?,
        json!({"doubled":6})
    );
    Ok(())
}

#[test]
fn registry_exposes_only_structural_tool_metadata() -> Result<()> {
    use agent360_sdk::{DiscoveryScope, named_tool};
    let mut app = Application::new(MemoryRunStore::default());
    let (_, tool) = named_tool(
        "lookup",
        "private annotation",
        json!({
            "type":"object",
            "properties":{"field":{"type":"string","default":"private default","examples":["private example"]}},
            "required":["field"]
        }),
        |input: serde_json::Value| Ok(input),
    );
    app.register_tool("lookup", tool)?;
    let view = app.registry(DiscoveryScope::All);
    let descriptor = view.resolve("tool/lookup")?;
    assert_eq!(
        descriptor.input_schema,
        Some(json!({
            "type":"object","properties":{"field":{"type":"string"}},"required":["field"]
        }))
    );
    assert!(descriptor.output_schema.is_none());
    assert!(
        !serde_json::to_string(descriptor)
            .unwrap()
            .contains("private")
    );
    Ok(())
}

#[test]
fn direct_and_registered_function_share_logic_and_preserve_identity() -> Result<()> {
    use agent360_sdk::{DefinitionRef, Function, Occurrence, UseRef, UseRole};
    let f = Function::new("double", "Double a positive number", double);
    assert_eq!(f.call(Request { value: 4 })?.doubled, 8);
    let (alias, tool) = f.as_tool("twice");
    assert_eq!(tool.invoke(json!({"value":4}))?, json!({"doubled":8}));
    assert!(tool.invoke(json!({"value":0})).is_err());
    let reference = |key: &str| DefinitionRef {
        application: "starter".into(),
        key: key.into(),
        revision: "v1".into(),
    };
    let binding = UseRef {
        owner: reference("agent/reader"),
        target: reference("function/double"),
        placement: alias,
        role: UseRole::Tool,
        revision: "1".into(),
    };
    let mut call = Occurrence {
        release: "r1".into(),
        root: "r".into(),
        parent: "p".into(),
        binding,
        invocation: "first".into(),
        attempt: 1,
    };
    let key = call.effect_key()?;
    call.attempt += 1;
    assert_eq!(call.effect_key()?, key);
    call.invocation = "second".into();
    assert_ne!(call.effect_key()?, key);
    Ok(())
}
