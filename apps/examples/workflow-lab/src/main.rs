//! Separate processes demonstrate saved parallel outputs and approval continuation.
use agent360_sdk::{
    Application, ApplicationConfig, Contract, Effect, Error, Graph, GraphTask, Input, Invocation,
    Node, Result, Transition, TypedTask, VerifiedCaller, tasks::PythonFunction,
};
use agent360_storage::SqliteStore;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};
mod constants;
fn node(id: &str, task: impl GraphTask + 'static, next: Transition) -> Node {
    Node {
        id: id.into(),
        version: "1".into(),
        task: Arc::new(task),
        input: Input::Previous,
        output: Contract::typed::<Value>(),
        next,
        effect: Effect::Pure,
        reviewer: None,
    }
}
fn main() -> Result<()> {
    agent360_sdk::observability::init_from_env()?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("help");
    if matches!(mode, "help" | "--help") {
        println!(
            "workflow-lab <run|approve|resume|inspect|loop|digest|digest-retry|digest-inspect> [sqlite-path]\nrun pauses before finalization; approve continues the exact saved action in a new process."
        );
        return Ok(());
    }
    let store = SqliteStore::open(
        args.get(1)
            .map(String::as_str)
            .unwrap_or(constants::DATABASE),
    )?;
    if mode.starts_with("digest") {
        use agent360_sdk::StateStore;
        let store = Arc::new(store);
        let (app, sink) = agent360_workflow_lab::digest_app(store.clone(), true)?;
        let operator = VerifiedCaller::new("local-operator")?;
        if !matches!(mode, "digest" | "digest-retry" | "digest-inspect") {
            return Err(Error("unknown digest command".into()));
        }
        if mode == "digest" {
            app.tick(0)?;
        }
        let parent = store
            .list("execution:digest-lab")?
            .into_iter()
            .find(|(_, saved)| {
                saved.value["workflow"] == "daily-digest"
                    && saved.value["input"]["scheduled_at"] == 0
            })
            .map(|(id, _)| id)
            .ok_or_else(|| Error("fixture parent missing; run digest first".into()))?;
        if mode != "digest-inspect" {
            app.resume_pending()?;
        }
        if mode == "digest-retry" {
            for child in app.child_runs(&parent, &operator, 0, 128)?.children {
                if child.status == agent360_sdk::RunStatus::Failed {
                    app.retry_child(&parent, &child.run_id, &operator)?;
                }
            }
        }
        println!("{}",serde_json::to_string_pretty(&json!({"parent":app.inspect_run(&parent,&operator)?,"children":app.child_runs(&parent,&operator,0,128)?,"captures":sink.captures()?})).map_err(|e| Error(e.to_string()))?);
        return Ok(());
    }
    let mut config = ApplicationConfig::new(store);
    config.runtime.application = "workflow-lab".into();
    config.runtime.release = "offline-v1".into();
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("python");
    let python = PythonFunction {
        interpreter: std::env::var("AGENT360_PYTHON")
            .unwrap_or_else(|_| constants::PYTHON.into())
            .into(),
        python_version: std::env::var("AGENT360_PYTHON_VERSION")
            .unwrap_or_else(|_| constants::PYTHON_VERSION.into()),
        package_root: package.clone(),
        requirements_lock: package.join("requirements.lock"),
        module: "pricing".into(),
        function: "estimate".into(),
        timeout: Duration::from_secs(10),
        environment: BTreeMap::new(),
        input: Contract::typed::<u64>(),
        output: Contract::typed::<u64>(),
    };
    let start = node(
        "start",
        TypedTask::new(|seats: u64| Ok(seats)),
        Transition::Parallel {
            branches: BTreeMap::from([
                ("price".into(), "price".into()),
                ("budget".into(), "budget".into()),
            ]),
            join: "join".into(),
        },
    );
    let price = node("price", python, Transition::End);
    let budget = node(
        "budget",
        TypedTask::new(|_: u64| Ok(1200_u64)),
        Transition::End,
    );
    let mut join = node(
        "join",
        TypedTask::new(|named: Value| {
            Ok(json!({"estimate": named["estimate"], "budget": named["budget"]}))
        }),
        Transition::Next("finalize".into()),
    );
    join.input = Input::Named(BTreeMap::from([
        ("estimate".into(), "price".into()),
        ("budget".into(), "budget".into()),
    ]));
    let mut finish = node(
        "finalize",
        TypedTask::new(|quote: Value| Ok(json!({"approved_quote":quote,"external_effect":false}))),
        Transition::End,
    );
    finish.reviewer = Some("local-reviewer".into());
    config.workflows.push((
        "quote".into(),
        Graph {
            id: "quote".into(),
            version: "1".into(),
            start: "start".into(),
            nodes: [start, price, budget, join, finish]
                .into_iter()
                .map(|n| (n.id.clone(), n))
                .collect(),
            input: Contract::typed::<u64>(),
            output: Contract::typed::<Value>(),
            max_steps: 8,
        },
    ));
    let mut count = node(
        "count",
        TypedTask::new(|n: u64| Ok(n + 1)),
        Transition::Route {
            allowed: vec!["count".into()],
            select: Arc::new(|output| {
                Ok((output.as_u64().unwrap_or(3) < 3).then(|| "count".into()))
            }),
        },
    );
    count.output = Contract::typed::<u64>();
    config.workflows.push((
        "bounded-loop".into(),
        Graph {
            id: "bounded-loop".into(),
            version: "1".into(),
            start: "count".into(),
            nodes: BTreeMap::from([("count".into(), count)]),
            input: Contract::typed::<u64>(),
            output: Contract::typed::<u64>(),
            max_steps: 4,
        },
    ));
    let app = Application::from_config(config)?;
    let caller = VerifiedCaller::new("local-reviewer")?;
    let context = Invocation {
        caller: caller.id().into(),
        ..Invocation::default()
    };
    let run = match mode {
        "run" => app.run_workflow("quote", constants::RUN, json!(30), context)?,
        "resume" => app.resume_workflow(constants::RUN)?,
        "inspect" => app.graph_run(constants::RUN)?,
        "approve" => {
            let pending = app.graph_run(constants::RUN)?;
            let step = pending
                .steps
                .iter()
                .find(|(_, s)| s.approval.as_ref().is_some_and(|a| a.decision.is_none()))
                .map(|(key, _)| key.clone())
                .ok_or_else(|| Error("no pending approval".into()))?;
            app.decide(constants::RUN, &step, &caller, true)?;
            app.resume_workflow(constants::RUN)?
        }
        "loop" => app.run_workflow("bounded-loop", "loop-1", json!(0), context)?,
        _ => return Err(Error("unknown mode; use help".into())),
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&run).map_err(|e| Error(e.to_string()))?
    );
    Ok(())
}
