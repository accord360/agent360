//! A persisted v2 approval created with the original positional answer handler.
use super::*;
use agent360_sdk::{
    Application, ApplicationConfig, ComponentCall, Effect, Input, Invocation, RunStatus,
    SqliteStore, StateStore, StepContext, StepOptions, StorageServices, Transition,
    WorkflowOptions,
};
use serde_json::json;

// Exercise the original public entry macro only in the historical fixture.
#[agent360_sdk::workflow(name = GTM_FLOW)]
fn legacy_entry(input: String) -> Result<String> {
    workflows::gtm_flow::validate_message(input)
}

#[agent360_sdk::step(name = ANSWER_STEP)]
fn legacy_answer(input: String, context: &StepContext<'_>) -> Result<String> {
    context.call(0, input)
}

#[test]
fn positional_checkpoint_resumes_with_named_agent_step() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "agent360-gtm-upgrade-{}-{}.sqlite",
        std::process::id(),
        agent360_sdk::unix_time_ms()
    ));
    let open = || -> Result<LaunchConfig> {
        let services = StorageServices::shared(Arc::new(SqliteStore::open(&path)?), true);
        let mut config = ApplicationConfig::new(services.run_store);
        config.conversation_store = services.conversation_store;
        config.memory_store = services.memory_store;
        configure(&mut config, true, ModelBinding::Fixture)?;
        Ok(config)
    };
    let answer = "main/1:answer";
    let run_id = "gtm-upgrade";
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    let original = {
        let mut config = open()?;
        super::use_previous_release(&mut config);
        let options = |input, next, reviewer, references| StepOptions {
            version: "1".into(),
            input,
            next,
            effect: Effect::Pure,
            reviewer,
            references,
        };
        let legacy = legacy_entry::register(WorkflowOptions {
            version: "2".into(),
            entry: options(
                Input::Root,
                Transition::Next(ANSWER_STEP.into()),
                None,
                vec![],
            ),
            nodes: vec![legacy_answer::register(options(
                Input::Previous,
                Transition::End,
                Some(DEMO_OWNER.into()),
                vec![ComponentCall::Agent { key: GTM.into() }],
            ))],
            max_steps: 8,
        })?;
        *config
            .workflows
            .iter_mut()
            .find(|(id, _)| id == GTM_FLOW)
            .unwrap() = legacy;
        let app = Application::from_config(config)?;
        let run = app.run_workflow(
            GTM_FLOW,
            run_id,
            json!("Qualify Acme: 12 seats and USD 600 monthly budget."),
            Invocation {
                caller: owner.id().into(),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::WaitingForApproval);
        run
    };
    {
        // New admissions must reject a different step definition, even under
        // the same release and graph version. A rejected resume writes nothing.
        let db = SqliteStore::open(&path)?;
        let scope = format!("execution:{}", original.context.application);
        let mut saved = db.load(&scope, run_id)?.unwrap();
        let app = Application::from_config(open()?)?;
        assert!(matches!(app.resume_workflow(run_id), Err(e) if e.0 == "workflow plan changed"));
        assert_eq!(db.load(&scope, run_id)?.unwrap().revision, saved.revision);

        // Reconstruct the wire format actually persisted by the legacy runtime.
        // Its positional checkpoint predates structural plan pinning.
        assert!(
            saved
                .value
                .as_object_mut()
                .unwrap()
                .remove("plan")
                .is_some()
        );
        db.compare_exchange(&scope, run_id, Some(saved.revision), saved.value)?;
    }
    {
        let app = Application::from_config(open()?)?;
        assert!(
            app.decide(run_id, answer, &VerifiedCaller::new("other")?, true)
                .is_err()
        );
        app.decide(run_id, answer, &owner, true)?;
        let resumed = app.resume_workflow(run_id)?;
        assert_eq!(resumed.status, RunStatus::Succeeded, "{:?}", resumed.error);
        assert!(resumed.output.unwrap().as_str().unwrap().contains("300"));
        let entry = "main/0:gtm-flow";
        assert_eq!(
            resumed.steps[entry].attempts,
            original.steps[entry].attempts
        );
        assert_eq!(resumed.steps[answer].action, original.steps[answer].action);
    }
    std::fs::remove_file(path).unwrap();
    Ok(())
}
