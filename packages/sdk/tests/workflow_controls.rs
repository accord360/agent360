//! Durable controls use real SDK selection and the same runtime as custom steps.
use agent360_sdk::{authoring::Named, *};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "test");
fn selected() -> Result<ProjectBuilder> {
    Ok(register! {Project::builder("orders",SRC);
        step(builtins::START);
        step(builtins::END);
        step(builtins::CONDITIONAL);
        step(builtins::PARALLEL);
        step(builtins::COLLECT);
        step(builtins::FOR_EACH);
        step(builtins::ITERATE);
    })
}
fn run(project: &Project, input: Value) -> Result<Value> {
    let host = project.host()?;
    let run = host
        .application()
        .run_workflow("test", "fixture", input, Invocation::default())?;
    run.output
        .ok_or_else(|| Error(run.error.unwrap_or_default()))
}
#[test]
fn paths_require_selection_and_reduce_in_declared_order() -> Result<()> {
    let branches = |explicit: bool| {
        Named::new(
            "test",
            SRC,
            Workflow::<i32, String>::deferred(move |b| {
                let builder = WorkflowBuilder::new("test");
                let check = map("check", Ok::<i32, Error>);
                let yes = map("yes", |_: i32| Ok("one".to_string()));
                let no = Branch::from(map("no", |n: i32| Ok(-n)))
                    .then(map("why", |n: i32| Ok(n.to_string())));
                if explicit {
                    builder
                        .start(builtins::START)
                        .then(check)
                        .conditional_paths(b, |n| *n > 0, yes, no)?
                        .end(builtins::END)
                } else {
                    builder.then(check).conditional(b, |n| *n > 0, yes, no)
                }
            }),
        )
    };
    assert!(
        branches(true)
            .select_workflow(Project::builder("orders", SRC))?
            .build()
            .is_err()
    );
    let original = branches(false).select_workflow(selected()?)?.build()?;
    for (input, output) in [(1, "one"), (-5, "5")] {
        let project = branches(true).select_workflow(selected()?)?.build()?;
        let graph = project.workflow("test")?;
        assert_eq!(graph.compile()?, original.workflow("test")?.compile()?);
        assert_eq!(graph.boundaries().exits, ["why", "yes"]);
        assert_eq!(run(&project, json!(input))?, json!(output));
    }
    let pair = |a, b| {
        Named::new(
            "test",
            SRC,
            Workflow::<i32, Vec<i32>>::deferred(move |ctx| {
                WorkflowBuilder::new("test")
                    .then(map("seed", Ok::<i32, Error>))
                    .parallel(
                        ctx,
                        [
                            (a, map("increment", |v: i32| Ok(v + 1))),
                            (b, map("double", |v: i32| Ok(v * 2))),
                        ],
                        "ordered",
                        Ok,
                    )?
                    .build()
            }),
        )
    };
    let no_join = register! {Project::builder("orders",SRC);step(builtins::PARALLEL);};
    assert!(pair("z", "a").select_workflow(no_join)?.build().is_err());
    assert!(
        pair("a", "a")
            .select_workflow(selected()?)?
            .build()
            .is_err()
    );
    let p = pair("z", "a").select_workflow(selected()?)?.build()?;
    assert_eq!(run(&p, json!(3))?, json!([4, 6]));
    Ok(())
}
#[test]
fn typed_lists_bound_concurrency_and_keep_positions() -> Result<()> {
    let list = |max, threads| {
        Named::new(
            "test",
            SRC,
            Workflow::<Vec<i32>, Value>::deferred(move |b| {
                WorkflowBuilder::new("test")
                    .then(map("input", Ok::<Vec<i32>, Error>))
                    .for_each_collect_errors(
                        b,
                        Each::max_items(max).concurrency(threads),
                        map("process", |v: i32| {
                            if v < 0 {
                                Err(Error("negative".into()))
                            } else {
                                Ok(v)
                            }
                        }),
                        map("list", |values: Vec<Indexed<i32>>| Ok(json!(values))),
                    )?
                    .build()
            }),
        )
    };
    for (n, threads) in [(0, 1), (3, 0), (3, 33), (usize::MAX, 1)] {
        assert!(
            list(n, threads)
                .select_workflow(selected()?)?
                .build()
                .is_err()
        );
    }
    let p = || list(3, 2).select_workflow(selected()?)?.build();
    assert_eq!(run(&p()?, json!([]))?, json!([]));
    assert_eq!(
        run(&p()?, json!([8, -1, 1]))?,
        json!([{"index":0,"output":8},{"index":1,"error":"negative"},{"index":2,"output":1}])
    );
    assert!(run(&p()?, json!([0, 1, 2, 3])).is_err());
    Ok(())
}
#[test]
fn guarded_repeat_checks_seed_and_bound_and_replays_only_decisions() -> Result<()> {
    let calls = Arc::new(AtomicUsize::new(0));
    let checks = Arc::new(AtomicUsize::new(0));
    let example = |limit, review| {
        let count = calls.clone();
        let predicates = checks.clone();
        Named::new(
            "test",
            SRC,
            Workflow::<i32, i32>::deferred(move |b| {
                WorkflowBuilder::new("test")
                    .then(map("initial", Ok::<i32, Error>))
                    .iterate(
                        b,
                        "more",
                        limit,
                        move |v| {
                            predicates.fetch_add(1, SeqCst);
                            *v < 2
                        },
                        map("add", move |v: i32| {
                            count.fetch_add(1, SeqCst);
                            Ok(v + 1)
                        })
                        .review_if(review, "owner"),
                        map("return", Ok::<i32, Error>),
                    )?
                    .build()
            }),
        )
    };
    assert!(
        example(0, false)
            .select_workflow(selected()?)?
            .build()
            .is_err()
    );
    assert_eq!(
        run(
            &example(2, false).select_workflow(selected()?)?.build()?,
            json!(2)
        )?,
        json!(2)
    );
    assert_eq!(calls.load(SeqCst), 0);
    let error = run(
        &example(1, false).select_workflow(selected()?)?.build()?,
        json!(0),
    )
    .unwrap_err();
    assert!(error.0.contains("iteration limit"), "{error}");
    assert_eq!(calls.load(SeqCst), 1);
    calls.store(0, SeqCst);
    checks.store(0, SeqCst);
    let project = example(2, true).select_workflow(selected()?)?.build()?;
    let host = project.host()?;
    let app = host.application();
    let mut run = app.run_workflow("test", "loop", json!(0), Invocation::default())?;
    for (i, path) in ["main/2:add", "main/4:add"].into_iter().enumerate() {
        assert_eq!(run.status, RunStatus::WaitingForApproval, "{:?}", run.error);
        assert_eq!(calls.load(SeqCst), i);
        app.decide("loop", path, &VerifiedCaller::new("owner")?, true)?;
        run = app.resume_workflow("loop")?;
    }
    assert_eq!(run.output, Some(json!(2)), "{:?}", run.error);
    assert_eq!(app.resume_workflow("loop")?.output, run.output);
    assert_eq!(calls.load(SeqCst), 2);
    assert_eq!(checks.load(SeqCst), 3);
    Ok(())
}

#[test]
fn ranges_and_fail_fast_lists_preserve_types_and_budget() -> Result<()> {
    let ranged = Named::new(
        "test",
        SRC,
        Workflow::<String, Vec<i64>>::deferred(|ctx| {
            WorkflowBuilder::new("test")
                .then(map("schedule", Ok::<String, Error>))
                .range(
                    ctx,
                    1..4,
                    map("square", |day: i64| Ok(day * day)),
                    map("all", Ok::<Vec<i64>, Error>),
                )?
                .build()
        }),
    )
    .select_workflow(selected()?)?
    .build()?;
    assert_eq!(run(&ranged, json!("go"))?, json!([1, 4, 9]));
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let list = Named::new(
        "test",
        SRC,
        Workflow::<Vec<i64>, Vec<i64>>::deferred(move |ctx| {
            WorkflowBuilder::new("test")
                .then(map("input", Ok::<Vec<i64>, Error>))
                .for_each(
                    ctx,
                    Each::max_items(4),
                    map("positive", move |n: i64| {
                        calls.fetch_add(1, SeqCst);
                        if n < 0 {
                            Err(Error("negative".into()))
                        } else {
                            Ok(n)
                        }
                    }),
                    map("results", Ok::<Vec<i64>, Error>),
                )?
                .build()
        }),
    )
    .select_workflow(selected()?)?
    .build()?;
    assert!(run(&list, json!([1, -1, 2])).is_err());
    assert_eq!(count.load(SeqCst), 2);
    Ok(())
}
