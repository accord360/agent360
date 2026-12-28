use agent360_sdk::prelude::EchoProvider;
use agent360_sdk::{
    GenerationOptions, Model, ModelProfile, ProfileDefaults, Thinking, ThinkingLevel,
};

fn defaults() -> ProfileDefaults {
    ProfileDefaults::default()
        .binding("demo")
        .call_ceiling(4)
        .options(GenerationOptions {
            max_output_tokens: Some(1024),
            thinking: Some(Thinking::Level(ThinkingLevel::Minimal)),
            ..Default::default()
        })
}

#[agent360_sdk::model_profile(name = "fast")]
fn fast() -> ModelProfile {
    ModelProfile::from_binding(|_| Model::new(EchoProvider, "fixture/echo"))
        .defaults(defaults().thinking(None))
}

use agent360_sdk::{Project, ProjectAgent, ProjectSource, Result, authoring::Named};
const ROOT: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "def");
const AGENT: ProjectSource = ProjectSource::new("src/agent360_src/agents/demo.rs", "agent");
const PROMPT: ProjectSource =
    ProjectSource::new("src/agent360_src/agents/prompts/demo.md", "hello");
fn demo(profile: &str) -> ProjectAgent {
    ProjectAgent::new("demo", AGENT, PROMPT, profile).max_model_calls(8)
}

#[test]
fn independent_defaults_and_explicit_bindings() -> Result<()> {
    let base = defaults();
    let model = || Model::new(EchoProvider, "fixture/echo");
    let original = ModelProfile::from_binding(|_: &()| Model::new(EchoProvider, "fixture/echo"))
        .defaults(base.clone());
    let project = Named::new("fast", ROOT, fast())
        .select_model_profile(Project::builder("profiles", ROOT))?
        .agent(demo("fast"))
        .build()?;
    let a = project.agent("demo")?;
    assert_eq!(a.definition().model_options.thinking, None);
    assert_eq!(a.definition().model_options.max_output_tokens, Some(1024));
    assert_eq!(a.definition().max_model_calls, 4);
    let legacy = Project::builder("profiles", ROOT)
        .model("legacy", model(), ROOT)
        .agent(demo("legacy"))
        .build()?;
    assert_eq!(legacy.agent("demo")?.definition().max_model_calls, 8);
    let inherited = original.resolve(&());
    assert_eq!(inherited.capabilities().model, "fixture/echo");
    assert!(
        Project::builder("profiles", ROOT)
            .agent(demo("absent"))
            .build()
            .is_err()
    );
    let b = || Project::builder("profiles", ROOT);
    assert!(
        b().model("fast", fast().resolve(&()), ROOT)
            .model("fast", model(), ROOT)
            .build()
            .is_err()
    );
    for bad in [base.clone().call_ceiling(0), base.clone().output_limit(100)] {
        assert!(
            b().model("bad", fast().defaults(bad).resolve(&()), ROOT)
                .agent(demo("bad"))
                .build()
                .is_err()
        );
    }
    Ok(())
}
use agent360_sdk::{
    Media, ModelNeeds, ModelOperation, ModelProvider, ModelRequest, ModelResponse, ModelResult,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
#[derive(Default)]
struct Spy {
    invocations: AtomicUsize,
    revoked: AtomicBool,
}
impl ModelProvider for Spy {
    fn capabilities(&self, model: &str) -> agent360_sdk::ModelCapabilities {
        let mut c = agent360_sdk::ModelCapabilities::declared(self.descriptor(), "1", model);
        if self.revoked.load(Ordering::SeqCst) {
            c.text = agent360_sdk::ModelSupport::Unsupported
        }
        c
    }
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        self.invocations.fetch_add(1, Ordering::SeqCst);
        Ok(ModelResponse::text(
            &r.model,
            format!("limit={}", r.options.max_output_tokens.unwrap()),
        ))
    }
}
fn named(spy: &Arc<Spy>, tokens: u32) -> Model {
    ModelProfile::from_binding(|p: &Arc<Spy>| Model::shared(p.clone(), "same"))
        .defaults(
            ProfileDefaults::default()
                .binding("test")
                .options(GenerationOptions {
                    max_output_tokens: Some(tokens),
                    ..Default::default()
                }),
        )
        .resolve(spy)
}
#[test]
fn preferred_agent_profile_requires_approval_and_keeps_the_registered_base() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let build = |preferred: &str| {
        let profiles = Project::builder("profiles", ROOT)
            .model("fast", named(&spy, 128), ROOT)
            .model("careful", named(&spy, 512), ROOT)
            .model("other", named(&spy, 256), ROOT);
        let builder = agent360_sdk::LlmAgent::new("Demo")
            .instructions(PROMPT)
            .model_profile("fast")
            .prefer_profile(preferred)
            .approve_profile("careful")
            .limits(3);
        Named::new("demo", AGENT, builder)
            .select_agent(profiles)?
            .build()
    };
    let project = build("careful")?;
    let agent = project.agent("demo")?;
    let definition = agent.definition();
    assert_eq!(definition.model_options.max_output_tokens, Some(512));
    assert_eq!(definition.policy.execution.profiles.default, "careful");
    assert!(
        definition
            .policy
            .execution
            .profiles
            .entries
            .contains_key("fast")
    );
    assert_eq!(
        build("fast")?
            .agent("demo")?
            .definition()
            .model_options
            .max_output_tokens,
        Some(128)
    );
    assert!(build("other").is_err());
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    Ok(())
}

fn catalog(spy: &Arc<Spy>) -> agent360_sdk::ProjectBuilder {
    let other = ProjectAgent::new("reader", AGENT, PROMPT, "fast").max_model_calls(3);
    Project::builder("profiles", ROOT)
        .model("fast", named(spy, 128), ROOT)
        .model("careful", named(spy, 512), ROOT)
        .model(
            "unsupported",
            named(spy, 512).thinking(Thinking::Adaptive),
            ROOT,
        )
        .model(
            "typed",
            named(spy, 128).require(ModelOperation::StructuredOutput),
            ROOT,
        )
        .model(
            "calls",
            named(spy, 128).require(ModelOperation::ToolCalls),
            ROOT,
        )
        .agent(
            demo("fast")
                .test_model()
                .approve_profile("careful")
                .approve_profile("unsupported")
                .approve_profile("typed")
                .approve_profile("calls"),
        )
        .agent(other)
}
#[test]
fn catalog_filters_per_agent_with_one_id_and_authorized_reasons() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let host = catalog(&spy).build()?.host()?;
    let app = host.application();
    let choices = app.model_profiles("demo");
    let allowed = choices["eligible"].as_array().unwrap();
    assert_eq!(allowed.len(), 2);
    assert_eq!(allowed[0]["model"], allowed[1]["model"]);
    assert_ne!(allowed[0]["value"], allowed[1]["value"]);
    assert_ne!(
        allowed[0]["max_output_tokens"],
        allowed[1]["max_output_tokens"]
    );
    assert_eq!(choices["excluded"][0]["reason"], "tool_calls");
    assert_eq!(choices["excluded"][1]["reason"], "structured_output");
    assert_eq!(choices["excluded"][2]["reason"], "thinking");
    assert_eq!(app.studio_models("reader").len(), 1);
    assert!(!app.model_profiles("reader").to_string().contains("careful"));
    assert_eq!(
        app.snapshot(None)?.components["model/demo"].schema["profiles"],
        choices
    );
    let plan = app.test_plan("demo")?;
    assert_eq!(plan.identity["profiles"], choices);
    assert_eq!(plan.models, app.studio_models("demo"));
    assert!(
        Project::builder("profiles", ROOT)
            .model("fast", named(&spy, 128), ROOT)
            .agent(demo("fast").require_model(ModelNeeds {
                output: vec![Media::Image],
                ..Default::default()
            }))
            .build()
            .is_err()
    );
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    Ok(())
}

use agent360_application::playground::{Plan, Request, Thread};
use agent360_sdk::{prelude::*, *};
use serde_json::json;
#[test]
fn test_compare_and_direct_invocation_validate_selection() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let host = catalog(&spy).build()?.host()?;
    let app = host.application();
    let plan = app.test_plan("demo")?;
    let mut raw = serde_json::to_value(&plan).unwrap();
    assert!(!raw.to_string().contains("credential"));
    raw["identity"] = json!({});
    raw["models"] = json!(["same"]);
    raw["settings"]["model"] = json!("same");
    let legacy: Plan = serde_json::from_value(raw).unwrap();
    assert_eq!(legacy.settings.model, "same");
    let other = plan
        .models
        .iter()
        .find(|v| **v != plan.settings.model)
        .unwrap();
    let req:Request=serde_json::from_value(json!({"mode":"compare","text":"demo","event":"test","revision":0,"external":true,"draft":{"model":other,"instructions":"draft"}})).unwrap();
    app.validate_test("demo", &plan, &req)?;
    assert!(app.validate_test("demo", &legacy, &req).is_err());
    for stale in ["same", "forged", "careful@old"] {
        let mut r = req.clone();
        stale.clone_into(&mut r.draft.as_mut().unwrap().model);
        assert!(app.validate_test("demo", &plan, &r).is_err());
        assert!(
            app.validate_edit(plan.generation, "model/demo", &json!({"model":stale}))
                .is_err()
        );
    }
    let mut thread = Thread {
        id: "t".into(),
        expires: u64::MAX,
        plan: plan.clone(),
        turns: vec![],
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    thread.admit(req.clone(), now, || "id".into())?;
    let turn = &thread.turns[0];
    let mut forged = turn.branches[0].clone();
    other.clone_into(&mut forged.settings.model);
    assert!(app.test_branch(&plan, turn, forged, |_, _| Ok(())).is_err());
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    for (branch, answer) in turn.branches.iter().zip(["limit=128", "limit=512"]) {
        let result = app.test_branch(&plan, turn, branch.clone(), |_, _| Ok(()))?;
        assert_eq!(result.answer.as_deref(), Some(answer));
    }
    assert_eq!(app.invoke("demo", "test")?, "limit=128");
    spy.revoked.store(true, Ordering::SeqCst);
    assert!(app.validate_test("demo", &plan, &req).is_err());
    assert!(app.invoke("demo", "stale").is_err());
    assert!(app.studio_models("demo").is_empty());
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 3);
    Ok(())
}
#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn profile_review_publish_pin_resume_and_restore() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let open = || -> Result<_> {
        let project = catalog(&spy).build()?;
        let db = PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())?;
        let mut config = project.config(Arc::new(db))?;
        let graph = WorkflowBuilder::new("approval")
            .then(
                TypedStep::agent(
                    "reply",
                    config.agents.iter().find(|a| a.key() == "demo").unwrap(),
                    Effect::Pure,
                )
                .review_if(true, "reviewer"),
            )
            .build()?;
        config.workflows.push(("approval".into(), graph));
        Application::from_config(config)
    };
    let app = open()?;
    let reviewer = VerifiedCaller::new("reviewer")?;
    let key = "model/demo";
    let before = app.snapshot(None)?;
    let plan = app.test_plan("demo")?;
    let value = plan
        .models
        .iter()
        .find(|v| **v != plan.settings.model)
        .unwrap();
    let old = app.run_workflow("approval", "pending", json!("test"), Invocation::default())?;
    assert_eq!(old.context.config_generation, Some(before.generation));
    assert_eq!(old.status, RunStatus::WaitingForApproval);
    let save =
        |m: &str| app.save_edit(&reviewer, before.generation, key.into(), json!({"model":m}));
    assert!(save("same").is_err());
    assert!(save("forged").is_err());
    let draft = save(value)?;
    assert_eq!(app.preview_edit(&draft)?["after"]["model"], *value);
    spy.revoked.store(true, Ordering::SeqCst);
    assert!(app.preview_edit(&draft).is_err());
    assert!(app.publish_edit(&reviewer, &draft.id).is_err());
    assert_eq!(app.snapshot(None)?.generation, before.generation);
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    spy.revoked.store(false, Ordering::SeqCst);
    assert_eq!(app.invoke("demo", "test")?, "limit=128");
    let after = app.publish_edit(&reviewer, &draft.id)?;
    assert!(save(value).is_err());
    assert_eq!(app.invoke("demo", "test")?, "limit=512");
    assert_eq!(app.invoke("reader", "test")?, "limit=128");
    drop(app);
    let app = open()?;
    assert_eq!(
        app.snapshot(Some(before.generation))?.components[key],
        before.components[key]
    );
    assert_eq!(app.invoke("demo", "test")?, "limit=512");
    app.decide("pending", "main/0:reply", &reviewer, true)?;
    assert_eq!(
        app.resume_workflow("pending")?.output,
        Some(json!("limit=128"))
    );
    app.restore_agent(
        &reviewer,
        "demo",
        after.generation,
        before.generation,
        |_| true,
    )?;
    assert_eq!(app.invoke("demo", "test")?, "limit=128");
    Ok(())
}

#[test]
fn shared_source_impact_and_historical_binding_checks() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let p = catalog(&spy).build()?;
    let index = p.source_index()?;
    let affected: Vec<_> = index
        .references
        .iter()
        .filter(|(_, deps)| deps.iter().any(|s| s == "model-choice/fast"))
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(affected, ["model/demo", "model/reader"]);
    let demo = p.agent("demo")?;
    let profiles = &demo.definition().policy.execution.profiles;
    let old = profiles.initial.clone();
    assert!(profiles.resolve("same", 8, false, true).is_err());
    let agent = p.agent("reader")?;
    let reader = &agent.definition().policy.execution.profiles;
    assert_eq!(
        reader.resolve("same", 3, false, true)?.selection(),
        reader.initial
    );
    let mut edited = profiles.clone();
    edited
        .entries
        .get_mut("fast")
        .unwrap()
        .options
        .max_output_tokens = Some(64);
    assert!(edited.resolve(&old, 8, false, false).is_err());
    for _attempt in 0..2 {
        assert_eq!(
            profiles
                .resolve(&old, 8, false, false)?
                .options
                .max_output_tokens,
            Some(128)
        );
    }
    edited.entries.remove("fast");
    assert!(edited.resolve(&old, 8, false, false).is_err());
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    Ok(())
}

#[test]
fn external_test_budget_is_never_raised_by_a_profile() -> Result<()> {
    let spy = Arc::new(Spy::default());
    let host = Project::builder("profile-test", ROOT)
        .model("large", named(&spy, 2048), ROOT)
        .agent(demo("large").test_model())
        .build()?
        .host()?;
    let app = host.application();
    let plan = app.test_plan("demo")?;
    let mut request: Request = serde_json::from_value(
        json!({"mode":"published","text":"synthetic","event":"e","revision":0,"external":true}),
    )
    .unwrap();
    assert!(app.validate_test("demo", &plan, &request).is_err());
    request.external = false;
    app.validate_test("demo", &plan, &request)?;
    assert_eq!(spy.invocations.load(Ordering::SeqCst), 0);
    Ok(())
}
