use agent360_sdk::{prelude::EchoProvider, *};
use serde::{Deserialize, Serialize};
use serde_json::json;
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "example");
const PROMPT: ProjectSource =
    ProjectSource::new("src/agent360_src/agents/prompts/helper.md", "help");
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Text {
    text: String,
}
struct Local;
impl ModelProvider for Local {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        Ok(ModelResponse::text(
            &r.model,
            format!("result:{}", r.messages.last().unwrap().text_content()),
        ))
    }
}
fn selected(kind: &str) -> Callable<Text, String> {
    match kind {
        "tool" => Callable::tool("read"),
        "body" => Callable::step("step"),
        "function" => Callable::function("function"),
        "agent" => Callable::<String, String>::agent("writer").map(|i: Text| Ok(i.text), Ok),
        "workflow" => Callable::workflow("nested"),
        _ => unreachable!(),
    }
}
fn make(kind: &str) -> Result<Project> {
    let f = |t: Text| Ok(format!("result:{}", t.text));
    project!{"composed",SRC;
 model("echo-model",Model::new(EchoProvider,"fixture/echo"),SRC);
 model("local",Model::new(Local,"fixture/text"),SRC);
 function(Function::new("function","Format",f),SRC);
 step_body(Function::new("step","Format",f),SRC);
 tool(inferred_tool("read","Format",f),SRC);
 agent(ProjectAgent::new("writer",SRC,PROMPT,"local"));
 workflow(WorkflowBuilder::new("nested").then(Callable::<Text,String>::function("function").as_step("leaf",Effect::Pure)).build()?,SRC);
 workflow(WorkflowBuilder::new("parent").then(selected(kind).as_step("format",if kind=="agent"{Effect::Reconcile}else{Effect::Pure})).build()?,SRC);
 tool(selected(kind).as_tool("echo","Format"),SRC);
 agent(ProjectAgent::new("ask",SRC,PROMPT,"echo-model").tool("echo"));
 }.build()
}
#[test]
fn one_selection_two_roles() -> Result<()> {
    for kind in ["tool", "body", "function", "agent", "workflow"] {
        let project = make(kind)?;
        let host = project.host()?;
        let app = host.application();
        let run = app.run_workflow(
            "parent",
            "test",
            json!({"text":"safe"}),
            Invocation::default(),
        )?;
        assert_eq!(
            run.output,
            Some(json!("result:safe")),
            "{kind} {:?}",
            run.error
        );
        let answer = project.agent("ask")?.bind(app)?.execute("safe")?;
        assert!(answer.contains("result:safe"), "{kind} {answer}");
        assert!(app.tool("echo")?.invoke(json!({"text":"private"})).is_err());
    }
    Ok(())
}
#[test]
fn invalid_bindings_do_not_install() {
    for target in [
        Callable::<u32, String>::workflow("missing"),
        Callable::<u32, String>::function("function"),
        Callable::<u32, String>::agent("writer").max_depth(0),
    ] {
        assert!(
            project! {"broken",SRC;
            function(Function::new("function","Format",|s:String|Ok(s)),SRC);
            model("local",Model::new(Local,"fixture/text"),SRC);
            agent(ProjectAgent::new("writer",SRC,PROMPT,"local"));
            tool(target.as_tool("alias","Use"),SRC);
            }
            .build()
            .is_err()
        );
    }
}

#[test]
fn conflicting_alias_or_invalid_projection_is_rejected() -> Result<()> {
    assert!(
        project! {"duplicate",SRC;
        tool(inferred_tool("same","One",|n:u32|Ok(n)),SRC);
        tool(inferred_tool("same","Two",|n:u32|Ok(n)),SRC);
        }
        .build()
        .is_err()
    );
    let target = Callable::<Text, String>::function("formatter").map(
        |i: Text| {
            if i.text.is_empty() {
                Err(Error("missing text".into()))
            } else {
                Ok(i)
            }
        },
        Ok,
    );
    let project = project! {"example",SRC;
    resumable_streams(false);
    function(Function::new("formatter","Format",|i:Text|Ok(i.text)),SRC);
    tool(target.as_tool("print","Print"),SRC);
    }
    .build()?;
    assert!(
        !project
            .config(std::sync::Arc::new(MemoryRunStore::default()))?
            .runtime
            .resumable_streams
    );
    assert!(project.tool("print")?.validate_input(&json!({})).is_err());
    assert!(
        project
            .tool("print")?
            .validate_input(&json!({"text":""}))
            .is_err()
    );
    Ok(())
}

struct Shapes(bool);
impl ModelProvider for Shapes {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        let mut c = ModelCapabilities::declared(self.descriptor(), "v1", model);
        if self.0 {
            c.structured_output = ModelSupport::Tested(ModelEvidence {
                adapter: c.adapter,
                version: "v1",
                model: "fixture/shapes",
                operation: ModelOperation::StructuredOutput,
                suite: "shapes",
                environment: EvidenceEnvironment::Offline,
                passed: true,
            });
        }
        c
    }
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        assert!(self.0);
        let text = r.messages.last().unwrap().text_content();
        let result = if text == "malformed" {
            "wrong".into()
        } else if !r.options.required_operations.is_empty() {
            json!({"text":"typed"}).to_string()
        } else {
            text
        };
        Ok(ModelResponse::text(&r.model, result))
    }
}
#[test]
fn calls_keep_their_own_output_contract() -> Result<()> {
    for enabled in [false, true] {
        let project = project! {"demo",SRC;
        model("model",Model::new(Shapes(enabled),"fixture/shapes"),SRC);
        agent(ProjectAgent::new("writer",SRC,PROMPT,"model"));
        }
        .build()?;
        let host = project.host()?;
        let live = host.application().agent("writer")?;
        if !enabled {
            assert!(
                live.request::<Text>(AgentInput::Text("test".into()))
                    .is_err()
            );
            continue;
        }
        std::thread::scope(|s| {
            let text = s.spawn(|| {
                live.request::<String>(AgentInput::Messages(vec![Message::text(
                    Role::User,
                    "hello",
                )]))
            });
            let record =
                s.spawn(|| live.request::<Text>(AgentInput::Structured(json!({"data":2}))));
            assert_eq!(text.join().unwrap().unwrap(), "hello");
            assert_eq!(record.join().unwrap().unwrap().text, "typed");
        });
        assert!(
            live.request::<Text>(AgentInput::Text("malformed".into()))
                .is_err()
        );
        assert!(
            live.request::<String>(AgentInput::Messages(vec![Message::text(
                Role::System,
                "override"
            )]))
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn reviewed_nested_tool_recovers_the_same_occurrence() -> Result<()> {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let make = |depth| {
        let count = calls.clone();
        project!{"review",SRC;
 model("fixture",Model::new(EchoProvider,"fixture/echo"),SRC);
 function(Function::new("read","Read",move|v:Text|{count.fetch_add(1,SeqCst);Ok(v.text)}),SRC);
 function(Function::new("normalize","Trim approved output",|s:String|Ok(s.trim().to_owned())),SRC);
 workflow(WorkflowBuilder::new("delegate")
     .then(Callable::<Text,String>::function("read").as_step("effect",Effect::Reconcile).review_if(true,"owner"))
     .then(Callable::<String,String>::function("normalize").as_step("normalize",Effect::Pure))
     .build()?,SRC);
 tool(Callable::<Text,String>::workflow("delegate").as_tool("echo","Echo"),SRC);
 agent(ProjectAgent::new("writer",SRC,PROMPT,"fixture").tool("echo"));
 workflow(WorkflowBuilder::new("parent").then(Callable::<String,String>::agent("writer").max_depth(depth).as_step("ask",Effect::Reconcile)).build()?,SRC);
 }.build()
    };
    let project = make(9)?;
    let path = std::env::temp_dir().join(format!(
        "compose-review-{}-{}.db",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || Host::from_config(project.config(Arc::new(SqliteStore::open(&path)?))?);
    let wait = open()?.application().run_workflow(
        "parent",
        "root",
        json!("test"),
        Invocation {
            caller: "owner".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(
        wait.status,
        RunStatus::WaitingForApproval,
        "{:?}",
        wait.error
    );
    let child = wait.steps["main/0:ask"].pending_child.clone().unwrap();
    assert_eq!(calls.load(SeqCst), 0);
    let revised = make(8)?;
    let altered = Host::from_config(revised.config(Arc::new(SqliteStore::open(&path)?))?)?;
    assert!(altered.application().resume_workflow("root").is_err());
    drop(altered);
    let host = open()?;
    let app = host.application();
    let saved = app.graph_run(&child)?;
    assert_eq!(saved.context.caller, "owner");
    assert_eq!(saved.context.parent_run.as_deref(), Some("root"));
    assert!(
        saved
            .context
            .placement_path
            .iter()
            .any(|s| s.ends_with("/echo"))
    );
    assert!(
        app.decide(
            &child,
            "main/0:effect",
            &VerifiedCaller::new("stranger")?,
            true
        )
        .is_err()
    );
    app.decide(
        &child,
        "main/0:effect",
        &VerifiedCaller::new("owner")?,
        true,
    )?;
    let run = app.resume_workflow(&child)?;
    assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
    assert_eq!(run.id, "root");
    assert_eq!(app.graph_run(&child)?.steps["main/1:normalize"].attempts, 1);
    assert_eq!(app.resume_workflow("root")?.output, run.output);
    assert_eq!(calls.load(SeqCst), 1);
    let inventory = app.composition_inventory()?;
    let scope = app.workspace().scope(app.application_name())?;
    let store = SqliteStore::open(&path)?;
    let edge = inventory
        .uses
        .iter()
        .find(|edge| edge.owner.key == "workflow/delegate" && edge.target.key == "function/read")
        .unwrap();
    let rows = inventory.occurrences(&store, &scope, edge)?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].call.root, "root");
    drop(store);
    drop(host);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn nested_budget_deadline_and_cancellation_fail_closed() -> Result<()> {
    let project = make("workflow")?;
    let mut config = project.config(std::sync::Arc::new(MemoryRunStore::default()))?;
    config.runtime.composition_budget = 1;
    let app = Application::from_config(config)?;
    let input = json!({"text":"safe"});
    let run = app.run_workflow("parent", "bounded", input.clone(), Invocation::default())?;
    assert_eq!(run.status, RunStatus::Failed, "{:?}", run.error);
    let run = app.run_workflow(
        "parent",
        "depth",
        input.clone(),
        Invocation {
            depth_remaining: Some(0),
            ..Default::default()
        },
    )?;
    assert_eq!(run.status, RunStatus::Failed);
    let stop = ExecutionControl::default();
    stop.cancel();
    for ctx in [
        Invocation {
            control: Some(stop),
            ..Default::default()
        },
        Invocation {
            deadline_unix_ms: Some(1),
            ..Default::default()
        },
    ] {
        assert!(
            !app.execute_workflow("parent", input.clone(), ctx)
                .is_ok_and(|r| r.status == RunStatus::Succeeded)
        );
    }
    Ok(())
}

#[test]
fn fanout_capacity_and_dynamic_cycle() -> Result<()> {
    use std::sync::Arc;
    for cycle in [true, false] {
        let call = if cycle {
            ComponentCall::Workflow { key: "root".into() }
        } else {
            ComponentCall::FanOut {
                workflow: "child".into(),
                options: FanOutOptions::default(),
            }
        };
        let root = Graph {
            id: "root".into(),
            start: "batch".into(),
            version: "1".into(),
            input: Contract::typed::<serde_json::Value>(),
            output: Contract::typed::<serde_json::Value>(),
            max_steps: 3,
            nodes: [(
                "batch".into(),
                Node {
                    id: "batch".into(),
                    version: "1".into(),
                    task: Arc::new(tasks::CallTask(call)),
                    input: Input::Root,
                    output: Contract::typed::<serde_json::Value>(),
                    next: Transition::End,
                    effect: Effect::Idempotent,
                    reviewer: None,
                },
            )]
            .into(),
        };
        let project=project!{"demo",SRC;
 function(Function::new("pass","Pass",|s:String|Ok(s)),SRC);
 workflow(WorkflowBuilder::new("child").then(Callable::<String,String>::function("pass").as_step("one",Effect::Pure)).build()?,SRC);
 workflow(root,SRC);
 }.build()?;
        let mut config = project.config(Arc::new(MemoryRunStore::default()))?;
        config.runtime.composition_budget = 1;
        let app = Application::from_config(config)?;
        let input = json!({"items":[{"key":"one","input":"first"},{"key":"two","input":"second"}]});
        let r = app.run_workflow(
            "root",
            "parent",
            input,
            Invocation {
                caller: "caller".into(),
                ..Default::default()
            },
        )?;
        assert_eq!(r.status, RunStatus::Failed, "{:?}", r.error);
        assert!(
            app.child_runs("parent", &VerifiedCaller::new("caller")?, 0, 2)?
                .children
                .is_empty()
        );
    }
    Ok(())
}

#[test]
fn presets_process_only_validated_results() -> Result<()> {
    use builtins::*;
    let agent = || summary("brief", "fixture", SRC, PROMPT);
    assert!(
        Project::builder("demo", SRC)
            .agent(agent())
            .build()
            .is_err()
    );
    let base = || {
        Project::builder("demo", SRC)
            .model("fixture", Model::new(Shapes(true), "fixture/shapes"), SRC)
            .agent(agent())
    };
    assert!(base().agent(agent()).build().is_err());
    let active = base().build()?;
    assert_eq!(active.agents().count(), 1);
    assert!(active.agent("collect").is_err());
    let project = base()
        .agent(extractor("collect", "fixture", SRC, PROMPT))
        .bound_function("fixed", extract::<Text>("collect"), SRC)
        .workflow(
            WorkflowBuilder::new("extract-flow")
                .then(
                    Callable::<String, Text>::function("fixed")
                        .as_step("extract", Effect::Reconcile),
                )
                .build()?,
            SRC,
        )
        .workflow(
            WorkflowBuilder::new("summary-flow")
                .then(
                    Callable::<String, String>::agent("brief").as_step("brief", Effect::Reconcile),
                )
                .build()?,
            SRC,
        )
        .build()?;
    let host = project.host()?;
    let app = host.application();
    let run = |key: &str, s: &str| app.execute_workflow(key, json!(s), Invocation::default());
    let good = run("extract-flow", "text")?;
    assert_eq!(
        good.output,
        Some(json!({"text":"typed"})),
        "{:?}",
        good.error
    );
    assert_eq!(run("extract-flow", "malformed")?.status, RunStatus::Failed);
    assert_eq!(
        run("summary-flow", "example")?.output,
        Some(json!("example"))
    );
    Ok(())
}

#[test]
fn selected_step_is_an_authorized_agent_tool_only_for_its_consumer() -> Result<()> {
    use authoring::{Named, WorkflowStep};
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let choose = |policy: ToolPolicy| {
        let use_as_tool = Callable::<String, String>::step("draft")
            .map(
                |v: Text| {
                    if v.text.trim().is_empty() {
                        Err(Error("empty".into()))
                    } else {
                        Ok(v.text)
                    }
                },
                |value| Ok(format!("internal:{value}")),
            )
            .as_tool("echo", "Prepare a preview");
        let agent = LlmAgent::new("Reviewer")
            .model_profile("fixture")
            .instructions(PROMPT)
            .bind_tool(use_as_tool)
            .tool_policy(policy);
        let builder = Project::builder("drafts", SRC).model(
            "fixture",
            Model::new(EchoProvider, "fixture/echo"),
            SRC,
        );
        let builder = WorkflowStep::new("draft", "Draft", |v: String| {
            CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(v.to_uppercase())
        })
        .select(builder, SRC);
        Named::new("writer", SRC, agent).select_agent(builder)
    };
    assert!(
        choose(ToolPolicy::default().only(["other"]))?
            .build()
            .is_err()
    );
    assert!(
        choose(ToolPolicy::default())?
            .agent(ProjectAgent::new("sibling", SRC, PROMPT, "fixture").tool("echo"))
            .build()
            .is_err()
    );
    let project = choose(ToolPolicy::default().require_approval("echo"))?.build()?;
    let host = project.host()?;
    let _ = project
        .agent("writer")?
        .bind(host.application())?
        .execute("test");
    assert_eq!(CALLS.load(std::sync::atomic::Ordering::SeqCst), 0);
    let project = choose(ToolPolicy::default().only(["echo"]))?.build()?;
    let host = project.host()?;
    let app = host.application();
    assert!(
        project
            .tool("echo")?
            .validate_input(&json!({"text":"  "}))
            .is_err()
    );
    assert!(
        project
            .tool("echo")?
            .invoke(json!({"text":"test"}))
            .is_err()
    );
    assert!(
        project
            .agent("writer")?
            .bind(app)?
            .execute("safe")?
            .contains("internal:SAFE")
    );
    assert_eq!(CALLS.load(std::sync::atomic::Ordering::SeqCst), 1);
    let inventory = app.composition_inventory()?;
    let target = inventory.reference("step-definition/draft")?;
    assert!(
        inventory
            .uses
            .iter()
            .any(|u| u.target == target && u.owner.key == "tool/echo")
    );
    Ok(())
}

#[test]
fn aliases_and_mappings_preserve_review_effects_and_one_implementation() -> Result<()> {
    use authoring::Tool;
    let make = |effect, review| {
        let count = Tool::new("count", "Count", |n: u32| Ok(n + 1))
            .effect(Effect::Idempotent)
            .require_approval();
        let apply = Callable::<u32, u32>::tool("count")
            .map(
                |s: String| s.parse().map_err(|_| Error("expected an integer".into())),
                |v| Ok(v.to_string()),
            )
            .as_step("convert", effect)
            .review_if(review, "owner");
        let flow = WorkflowBuilder::new("transform").then(apply).build()?;
        Project::builder("counters", SRC)
            .tool(count.registration(), SRC)
            .workflow(flow, SRC)
            .build()
    };
    assert!(make(Effect::Pure, true).is_err());
    assert!(make(Effect::Idempotent, false).is_err());
    let project = make(Effect::Reconcile, true)?;
    let host = project.host()?;
    let app = host.application();
    let waiting = app.run_workflow("transform", "test", json!("7"), Invocation::default())?;
    assert_eq!(waiting.status, RunStatus::WaitingForApproval);
    let key = waiting.steps.keys().next().unwrap();
    assert!(
        app.decide("test", key, &VerifiedCaller::new("other")?, true)
            .is_err()
    );
    app.decide("test", key, &VerifiedCaller::new("owner")?, true)?;
    let done = app.resume_workflow("test")?;
    assert_eq!(done.output, Some(json!("8")));
    assert_eq!(done.steps[key].attempts, 1);
    let alias = |a, b| Callable::<String, String>::tool(a).as_tool(b, "alias");
    assert!(
        Project::builder("cyclic", SRC)
            .tool(alias("b", "a"), SRC)
            .tool(alias("a", "b"), SRC)
            .build()
            .is_err()
    );
    assert!(
        Project::builder("missing", SRC)
            .tool(alias("absent", "a"), SRC)
            .build()
            .is_err()
    );
    Ok(())
}

#[test]
fn call_agent_reopens_a_partial_batch_without_repeating_dispatch_or_delivery() -> Result<()> {
    use agent360_sdk::authoring::{Named, Workflow};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    struct Batch(Arc<AtomicUsize>);
    impl ModelProvider for Batch {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.fetch_add(1, SeqCst);
            if r.messages.last().unwrap().role == Role::Tool {
                return Ok(ModelResponse::text(&r.model, "done"));
            }
            let mut response =
                ModelResponse::tool_call(&r.model, "one", "record", json!({"text":"ok"}));
            response.content.push(ContentBlock::ToolCall {
                id: "two".into(),
                name: "review".into(),
                arguments: json!({"text":"ok"}),
            });
            Ok(response)
        }
    }
    let models = Arc::new(AtomicUsize::new(0));
    let direct = Arc::new(AtomicUsize::new(0));
    let child = Arc::new(AtomicUsize::new(0));
    let a = direct.clone();
    let b = child.clone();
    let record = authoring::Tool::new("record", "record", move |v: Text| {
        a.fetch_add(1, SeqCst);
        Ok(v.text)
    });
    let builder = register! {Project::builder("receipts",SRC);
        step(builtins::CALL_AGENT);
        model("fixture",Model::new(Batch(models.clone()),"fixture/batch"),SRC);
        function(Function::new("read","Read",move|v:Text|{b.fetch_add(1,SeqCst);Ok(v.text)}),SRC);
        workflow(WorkflowBuilder::new("delegate")
            .then(Callable::<Text,String>::function("read").as_step("effect",Effect::Reconcile).review_if(true,"owner"))
            .build()?,SRC);
        tool(record.registration(),SRC);
        tool(Callable::<Text,String>::workflow("delegate").as_tool("review","Review"),SRC);
        agent(ProjectAgent::new("writer",SRC,PROMPT,"fixture").tool("record").tool("review").max_model_calls(2));
    };
    let project = Named::new(
        "ask",
        SRC,
        Workflow::<String, String>::deferred(|b| {
            WorkflowBuilder::new("ask")
                .then(b.call_agent::<String, String>("writer")?)
                .build()
        }),
    )
    .select_workflow(builder)?
    .build()?;
    let path = std::env::temp_dir().join(format!(
        "sdk-batch-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || Host::from_config(project.config(Arc::new(SqliteStore::open(&path)?))?);
    let wait = open()?.application().run_workflow(
        "ask",
        "root",
        json!("go"),
        Invocation {
            caller: "owner".into(),
            ..Default::default()
        },
    )?;
    let counts = || [models.load(SeqCst), direct.load(SeqCst), child.load(SeqCst)];
    assert_eq!(
        wait.status,
        RunStatus::WaitingForApproval,
        "{:?}",
        wait.error
    );
    assert_eq!(counts(), [1, 1, 0]);
    let pending = wait.steps["main/0:generate-response"]
        .pending_child
        .as_ref()
        .unwrap();
    open()?.application().decide(
        pending,
        "main/0:effect",
        &VerifiedCaller::new("owner")?,
        true,
    )?;
    let done = open()?.application().resume_workflow(pending)?;
    assert_eq!(done.output, Some(json!("done")), "{:?}", done.error);
    assert_eq!(
        open()?.application().resume_workflow("root")?.output,
        done.output
    );
    assert_eq!(counts(), [2, 1, 1]);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn clarification_and_approval_survive_reopen() -> Result<()> {
    exercise_questions(false, true)?;
    exercise_questions(true, false)?;
    exercise_questions(true, true)
}
fn exercise_questions(program: bool, allow: bool) -> Result<()> {
    use agent360_sdk::authoring::{Named, Workflow};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    struct Script(bool);
    impl ModelProvider for Script {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            if r.messages.last().unwrap().role == Role::Tool {
                return Ok(ModelResponse::text(&r.model, "done"));
            }
            if self.0 {
                return Ok(ModelResponse::tool_call(
                    &r.model,
                    "batch",
                    "execute",
                    json!({"code":r#"const a = await tools.record({"text":"first"});const b = await tools.qualify({"text":"Acme"});return [a,b];"#}),
                ));
            }
            Ok(ModelResponse::tool_call(
                &r.model,
                "one",
                "qualify",
                json!({"text":"Acme"}),
            ))
        }
    }
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let tool = authoring::Tool::asking(
        "qualify",
        "qualify company",
        "How many seats?",
        move |v: Text, seats: u32, _| {
            count.fetch_add(1, SeqCst);
            Ok(format!("{} {seats}", v.text))
        },
    );
    let first = Arc::new(AtomicUsize::new(0));
    let seen = first.clone();
    let record = authoring::Tool::new("record", "record", move |v: Text| {
        seen.fetch_add(1, SeqCst);
        Ok(v.text)
    });
    let builder = register! {Project::builder("human",SRC);
        step(builtins::CALL_AGENT);
        model("fixture",Model::new(Script(program),"fixture/ask"),SRC);
        tool(tool.registration(),SRC);
        tool(record.registration(),SRC);
        tool(CodeMode::new("execute",["record","qualify"],2)?.registration(),SRC);
    };
    let builder = Named::new(
        "writer",
        SRC,
        LlmAgent::new("Writer")
            .instructions(PROMPT)
            .model_profile("fixture")
            .tool("qualify")
            .tool("record")
            .tool("execute")
            .tool_policy(ToolPolicy::default().ask_caller_when(|r| r.call.name == "qualify"))
            .limits(2),
    )
    .select_agent(builder)?;
    let project = Named::new(
        "ask",
        SRC,
        Workflow::<String, String>::deferred(|b| {
            WorkflowBuilder::new("ask")
                .then(b.call_agent::<String, String>("writer")?)
                .build()
        }),
    )
    .select_workflow(builder)?
    .build()?;
    let path = std::env::temp_dir().join(format!(
        "human-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || Host::from_config(project.config(Arc::new(SqliteStore::open(&path)?))?);
    let owner = VerifiedCaller::new("owner")?;
    let run = open()?.application().run_workflow(
        "ask",
        "root",
        json!("go"),
        Invocation {
            caller: "owner".into(),
            ..Default::default()
        },
    )?;
    assert_eq!(run.status, RunStatus::WaitingForInput, "{:?}", run.error);
    let handle = || Ok::<_, Error>(open()?.run_handle("root", owner.clone()));
    let q = handle()?.tool_questions()?.remove(0);
    assert!(!q.approval);
    assert_eq!(
        open()?.application().suspended_runs(&owner, 0, 10)?,
        ["root"]
    );
    assert!(
        open()?
            .application()
            .suspended_runs(&VerifiedCaller::new("other")?, 0, 10)?
            .is_empty()
    );
    let page = handle()?.output(None)?;
    assert!(page.idle());
    assert_eq!(page.pending, std::slice::from_ref(&q.id));
    assert!(
        handle()?
            .output(Some(page.cursor.clone()))?
            .frames
            .is_empty()
    );
    let answer = |value| ToolAnswer {
        id: q.id.clone(),
        value,
        reason: None,
    };
    assert!(
        open()?
            .run_handle("root", VerifiedCaller::new("other")?)
            .answer_tool(answer(json!(10)))
            .is_err()
    );
    assert!(handle()?.answer_tool(answer(json!("bad"))).is_err());
    assert!(handle()?.answer_tool(answer(json!(4294967296u64))).is_err());
    assert_eq!(
        handle()?.answer_tool(answer(json!(10)))?.status,
        RunStatus::WaitingForInput
    );
    assert!(handle()?.answer_tool(answer(json!(10))).is_err());
    assert_eq!(calls.load(SeqCst), 0);
    let approval = handle()?.tool_questions()?.remove(0);
    assert!(approval.approval);
    assert_eq!(approval.clarification, Some(json!(10)));
    assert_eq!(
        handle()?.output(Some(page.cursor))?.pending,
        std::slice::from_ref(&approval.id)
    );
    let approve = || ToolAnswer {
        id: approval.id.clone(),
        value: json!(allow),
        reason: (!allow).then(|| "declined".into()),
    };
    let done = handle()?.answer_tool(approve())?;
    if !allow {
        assert_eq!(calls.load(SeqCst), 0);
        assert_eq!(first.load(SeqCst), 1);
        assert!(handle()?.answer_tool(approve()).is_err());
        std::fs::remove_file(path).unwrap();
        return Ok(());
    }
    assert_eq!(done.output, Some(json!("done")), "{:?}", done.error);
    assert!(handle()?.answer_tool(approve()).is_err());
    assert_eq!(calls.load(SeqCst), 1);
    assert_eq!(first.load(SeqCst), usize::from(program));
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn incompatible_program_version_is_rejected_after_reopen() -> Result<()> {
    use agent360_core::StepHost;
    let path = std::env::temp_dir().join(format!(
        "program-pin-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || {
        Application::from_config(ApplicationConfig::new(std::sync::Arc::new(
            SqliteStore::open(&path)?,
        )))
    };
    let ctx = Invocation {
        run_id: "run".into(),
        step_id: "step".into(),
        caller: "owner".into(),
        durable: true,
        ..Default::default()
    };
    let request = ToolRequest {
        application: "test".into(),
        caller: ctx.caller.clone(),
        conversation: None,
        agent: "gtm".into(),
        run_id: ctx.run_id.clone(),
        step_id: ctx.step_id.clone(),
        attempt: 1,
        generation: None,
        turn_id: "turn".into(),
        call: ToolCall {
            id: "one".into(),
            name: "execute".into(),
            arguments: json!({}),
        },
    };
    open()?.pin_program(&ctx, &request, "first")?;
    open()?.pin_program(&ctx, &request, "first")?;
    assert!(open()?.pin_program(&ctx, &request, "different").is_err());
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[tokio::test]
async fn sibling_client_tools_survive_partial_answers() -> Result<()> {
    use agent360_sdk::authoring::{Named, Workflow};
    struct Browser;
    impl ModelProvider for Browser {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            if r.messages.last().unwrap().role == Role::Tool {
                let answers: Vec<_> = r
                    .messages
                    .iter()
                    .filter(|m| m.role == Role::Tool)
                    .map(Message::text_content)
                    .collect();
                assert_eq!(answers, ["11", "21"]);
                return Ok(ModelResponse::text(&r.model, "ready"));
            }
            let mut result =
                ModelResponse::tool_call(&r.model, "a", "select", json!({"text":"one"}));
            result.content.push(ContentBlock::ToolCall {
                id: "b".into(),
                name: "select".into(),
                arguments: json!({"text":"two"}),
            });
            Ok(result)
        }
    }
    let views = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let observed = views.clone();
    let hooks = TurnHooks::default()
        .model_output("select", |raw| Ok(json!(raw.as_u64().unwrap() + 1)))
        .ui_output("select", |raw| Ok(json!({"choice":raw})))
        .observe(move |event| {
            if let TurnEvent::ToolView {
                caller,
                run,
                tool,
                call_id,
                value,
            } = event
            {
                assert_eq!((caller, run, tool), ("owner", "root", "select"));
                observed
                    .lock()
                    .unwrap()
                    .push((call_id.to_owned(), value.clone()));
            }
        });
    let client = authoring::Tool::<Text, u32>::client("select", "select", "Which number?");
    let builder = register! {Project::builder("clients",SRC);
        step(builtins::CALL_AGENT);
        model("fixture",Model::new(Browser,"fixture/client"),SRC);
        tool(client.registration(),SRC);
    };
    let builder = Named::new(
        "writer",
        SRC,
        LlmAgent::new("Writer")
            .instructions(PROMPT)
            .model_profile("fixture")
            .tool("select")
            .hooks(hooks)
            .limits(2),
    )
    .select_agent(builder)?;
    let project = Named::new(
        "ask",
        SRC,
        Workflow::<String, String>::deferred(|b| {
            WorkflowBuilder::new("ask")
                .then(b.call_agent::<String, String>("writer")?)
                .build()
        }),
    )
    .select_workflow(builder)?
    .build()?;
    let path = std::env::temp_dir().join(format!(
        "clients-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open =
        || Host::from_config(project.config(std::sync::Arc::new(SqliteStore::open(&path)?))?);
    open()?.application().run_workflow(
        "ask",
        "root",
        json!("choose"),
        Invocation {
            caller: "owner".into(),
            ..Default::default()
        },
    )?;
    let handle = || Ok::<_, Error>(open()?.run_handle("root", VerifiedCaller::new("owner")?));
    let mut signals = Vec::new();
    let cursor = handle()?
        .follow_work(None, |signal| {
            signals.push(signal);
            true
        })
        .await?;
    assert!(matches!(&signals[..],[WorkSignal::Waiting{questions}] if questions.len()==2));
    let foreign = open()?.run_handle("root", VerifiedCaller::new("other")?);
    assert!(
        foreign
            .follow_work(None, |_| panic!("foreign notification"))
            .await
            .is_err()
    );
    let questions = handle()?.tool_questions()?;
    assert_eq!(questions.len(), 2);
    let answer = |id: &str, value: u32| ToolAnswer {
        id: questions
            .iter()
            .find(|q| q.call_id == id)
            .unwrap()
            .id
            .clone(),
        value: json!(value),
        reason: None,
    };
    assert_eq!(
        handle()?.answer_tool(answer("b", 20))?.status,
        RunStatus::WaitingForInput
    );
    assert_eq!(handle()?.tool_questions()?.len(), 1);
    assert!(handle()?.answer_tool(answer("b", 5)).is_err());
    assert!(views.lock().unwrap().is_empty());
    let done = handle()?.answer_tool(answer("a", 10))?;
    assert_eq!(
        *views.lock().unwrap(),
        vec![
            ("a".to_owned(), json!({"choice":10})),
            ("b".to_owned(), json!({"choice":20}))
        ]
    );
    assert_eq!(done.output, Some(json!("ready")), "{:?}", done.error);
    handle()?
        .follow_work(Some(cursor), |signal| {
            signals.push(signal);
            true
        })
        .await?;
    assert_eq!(signals.len(), 2);
    assert_eq!(signals.last(), Some(&WorkSignal::Completed));
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn supervisor_reviews_and_scheduler_redelivery_are_fenced() -> Result<()> {
    use std::sync::{Arc, Mutex};
    let effects = Arc::new(Mutex::new(Vec::new()));
    let log = effects.clone();
    let root = Graph {
        id: "supervisor".into(),
        start: "batch".into(),
        version: "1".into(),
        input: Contract::typed::<serde_json::Value>(),
        output: Contract::typed::<serde_json::Value>(),
        max_steps: 3,
        nodes: [(
            "batch".into(),
            Node {
                id: "batch".into(),
                version: "1".into(),
                task: Arc::new(tasks::CallTask(ComponentCall::FanOut {
                    workflow: "child".into(),
                    options: FanOutOptions::default(),
                })),
                input: Input::Root,
                output: Contract::typed::<serde_json::Value>(),
                next: Transition::End,
                effect: Effect::Idempotent,
                reviewer: None,
            },
        )]
        .into(),
    };
    let project=project!{"supervisor",SRC;
        function(Function::new("record","Record",move |s:String|{log.lock().unwrap().push(s.clone());Ok(s)}),SRC);
        workflow(WorkflowBuilder::new("child").then(Callable::<String,String>::function("record").as_step("effect",Effect::Reconcile).review_if(true,"owner")).build()?,SRC);
        workflow(root,SRC);
    }.build()?;
    let path = std::env::temp_dir().join(format!(
        "supervisor-{}-{}.sqlite",
        std::process::id(),
        unix_time_ms()
    ));
    let open = || Application::from_config(project.config(Arc::new(SqliteStore::open(&path)?))?);
    let caller = VerifiedCaller::new("owner")?;
    let other = VerifiedCaller::new("foreign")?;
    let input = json!({"items":[{"key":"one","input":"first"},{"key":"two","input":"second"}]});
    open()?.enqueue_workflow(
        "supervisor",
        "root",
        input,
        Invocation {
            caller: "owner".into(),
            ..Default::default()
        },
    )?;
    let stale = open()?.claim_delivery("root", &caller)?;
    let fresh = open()?.claim_delivery("root", &caller)?;
    assert!(open()?.dispatch_claim(&stale, &caller).is_err());
    assert!(open()?.dispatch_claim(&fresh, &other).is_err());
    assert!(open()?.acknowledge_delivery(&fresh, &caller).is_err());
    let parent = open()?.dispatch_claim(&fresh, &caller)?;
    assert_eq!(parent.status, RunStatus::Paused, "{:?}", parent.error);
    open()?.resume_pending()?;
    let pending = open()?.pending_reviews("root", &caller)?;
    assert_eq!(pending.len(), 2);
    assert!(open()?.pending_reviews("root", &other).is_err());
    let first = &pending[0];
    let old = open()?.claim_delivery(&first.run, &caller)?;
    let current = open()?.claim_delivery(&first.run, &caller)?;
    assert!(
        open()?
            .decide_delivery(&old, &caller, &first.step, true)
            .is_err()
    );
    assert!(
        open()?
            .decide_delivery(&current, &other, &first.step, true)
            .is_err()
    );
    open()?.decide_delivery(&current, &caller, &first.step, true)?;
    assert!(
        open()?
            .decide_delivery(&current, &caller, &first.step, true)
            .is_err()
    );
    open()?.resume_pending()?;
    let remaining = open()?.pending_reviews("root", &caller)?;
    assert_eq!(remaining, pending[1..]);
    assert_eq!(effects.lock().unwrap().len(), 1);
    let last = &remaining[0];
    let claim = open()?.claim_delivery(&last.run, &caller)?;
    open()?.decide_delivery(&claim, &caller, &last.step, false)?;
    open()?.resume_pending()?;
    assert!(open()?.pending_reviews("root", &caller)?.is_empty());
    // A declined required child fails the parent. Redelivery of the approved
    // sibling still returns its original result without repeating the effect.
    let parent = open()?.graph_run("root")?;
    assert_eq!(parent.status, RunStatus::Failed);
    assert_eq!(open()?.graph_run(&last.run)?.status, RunStatus::Failed);
    let done = open()?.graph_run(&first.run)?;
    assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
    assert!(done.output.is_some());
    let prior = open()?.claim_delivery(&first.run, &caller)?;
    let retry = open()?.claim_delivery(&first.run, &caller)?;
    assert!(open()?.acknowledge_delivery(&prior, &caller).is_err());
    assert_eq!(open()?.dispatch_claim(&retry, &caller)?.output, done.output);
    open()?.acknowledge_delivery(&retry, &caller)?;
    assert!(open()?.acknowledge_delivery(&retry, &caller).is_err());
    assert_eq!(effects.lock().unwrap().len(), 1);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[test]
fn project_network_routes_once_and_limits_specialists() -> Result<()> {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    };
    struct Router(Arc<AtomicUsize>, &'static str);
    impl ModelProvider for Router {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            self.0.fetch_add(1, SeqCst);
            assert!(r.tools.is_empty());
            if r.model == "router" {
                return Ok(ModelResponse::text(
                    &r.model,
                    json!({"target":self.1,"context":"scoped"}).to_string(),
                ));
            }
            assert_eq!(r.messages.last().unwrap().text_content(), "scoped");
            Ok(ModelResponse::text(&r.model, "specialist result"))
        }
    }
    for (target, budget, expected) in [("helper", 2, 2), ("helper", 1, 0), ("unselected", 2, 1)] {
        let count = Arc::new(AtomicUsize::new(0));
        let project=project!{"network",SRC;
            model("routing",Model::new(Router(count.clone(),target),"router"),SRC);
            model("worker",Model::new(Router(count.clone(),target),"worker"),SRC);
            agent(ProjectAgent::new("helper",SRC,PROMPT,"worker"));
            agent(ProjectAgent::new("manager",SRC,PROMPT,"routing").network(["helper"]).max_model_calls(budget));
            workflow(WorkflowBuilder::new("run").then(Callable::<String,String>::agent("manager").as_step("route",Effect::Reconcile)).build()?,SRC);
        }.build()?;
        let app = Application::from_config(project.config(Arc::new(MemoryRunStore::default()))?)?;
        let run = app.run_workflow(
            "run",
            "root",
            json!("private"),
            Invocation {
                caller: "owner".into(),
                ..Default::default()
            },
        )?;
        assert_eq!(count.load(SeqCst), expected, "{:?}", run.error);
        if expected == 2 {
            assert_eq!(run.output, Some(json!("specialist result")));
            assert_eq!(app.resume_workflow("root")?.output, run.output);
            assert_eq!(count.load(SeqCst), 2);
        } else {
            assert_eq!(run.status, RunStatus::Failed);
        }
    }
    Ok(())
}
