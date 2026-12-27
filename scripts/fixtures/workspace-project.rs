use agent360_sdk::{
    AgentWorkspace, Configured, Project, ProjectSource, Result, Sandbox, mounted::*,
};

#[agent360_sdk::workspace(name = "code")]
fn code() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .mount("/repo", LocalFilesystem::binding("checkout"))
        .mount("/tmp", MemoryFilesystem::per_run())
        .mount("/reports", Filesystem::binding("reports").review_writes())
        .tools([Files::List, Files::Read, Files::ProposeWrite])
        .skills(Skills::from("/repo/skills").allow(["lint-guide"]))
        .search(Search::keyword().under("/repo/docs"))
        .build()
}
#[agent360_sdk::sandbox(name = "checks")]
fn checks() -> Result<Configured<Sandbox>> {
    Sandbox::builder(LocalSandbox::trusted().command("format-check"))
        .workspace("code")
        .stage_input("/repo/lib.rs", "lib.rs")
        .capture_output("result.json", "/reports/result.json")
        .build()
}

pub fn run() -> Result<()> {
    let p = agent360_sdk::project! {"coding";workspace(code);sandbox(checks); model_profile(offline); agent(reviewer);step(review);workflow(review_change);}.build()?;
    let manual = Project::builder(
        "coding",
        ProjectSource::new("src/agent360_src/project.rs", include_str!("project.rs")),
    )
    .mounted_workspace("code", code()?, code::source())
    .execution_sandbox("checks", checks()?, checks::source())
    .build()?;
    assert_eq!(p.workspace_spec("code")?, manual.workspace_spec("code")?);
    assert_eq!(p.sandbox_spec("checks")?, manual.sandbox_spec("checks")?);
    exercise(&p)
}
use agent360_sdk::{
    Effect, LlmAgent, Model, ModelProfile, Workflow, WorkflowBuilder, isolation::Grant,
    prelude::EchoProvider, unix_time_ms,
};
use std::{collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, sync::Arc};

#[agent360_sdk::model_profile(name = "offline")]
fn offline() -> ModelProfile {
    ModelProfile::from_binding(|_| Model::new(EchoProvider, "fixture/echo"))
}
#[agent360_sdk::agent(name = "reviewer")]
fn reviewer() -> LlmAgent {
    LlmAgent::new("Reviewer")
        .model_profile("offline")
        .instructions(ProjectSource::new(
            "src/agent360_src/agents/prompts/reviewer.md",
            "Inspect only.",
        ))
        .workspace("code", |r| {
            r.mount("/repo")
                .files([Files::List, Files::Read])
                .skill("lint-guide")
                .search(SearchMode::Keyword)
        })
}
#[agent360_sdk::step(name = "review")]
fn review(input: String) -> Result<String> {
    Ok(input)
}
#[agent360_sdk::workflow(name = "review-change")]
fn review_change() -> Workflow<String, String> {
    Workflow::deferred(|bindings| {
        bindings.files_for("review", "code", editor())?;
        bindings.command_for("review", "checks", "code", "format-check")?;
        WorkflowBuilder::new("review-change")
            .then(review::definition().placement(Effect::Reconcile))
            .build()
    })
}
fn editor() -> Requested {
    Requested::default()
        .files([Files::List, Files::Read, Files::ProposeWrite])
        .mount("/repo")
        .mount("/reports")
}
struct Reports;
impl WorkspaceFilesystem for Reports {
    fn backend(&self) -> Backend {
        Backend::Custom
    }
    fn namespace(&self) -> Result<String> {
        Ok("synthetic-reports".into())
    }
    fn revision(&self) -> Result<String> {
        Ok("v1".into())
    }
    fn open(&self, _: &str, _: &Filesystem) -> Result<Box<dyn Partition>> {
        Ok(Box::<MemoryTree>::default())
    }
}
fn exercise(p: &Project) -> Result<()> {
    let root = std::env::current_dir().unwrap();
    let repo = root.join("src-snapshot");
    fs::create_dir_all(repo.join("skills/lint-guide")).unwrap();
    fs::create_dir_all(repo.join("docs")).unwrap();
    fs::write(repo.join("lib.rs"), "{}").unwrap();
    fs::write(repo.join("docs/notes.md"), "format code").unwrap();
    fs::write(
        repo.join("skills/lint-guide/SKILL.md"),
        "---\nname: lint-guide\n---\nReview formatting.",
    )
    .unwrap();
    let w = p.workspace_spec("code")?;
    let s = Scope {
        tenant: "sample".into(),
        project: "coding".into(),
        deployment: "fixture".into(),
        subject: "one".into(),
        system: false,
        consumer: "agent/reviewer".into(),
        run: "demo".into(),
        thread: None,
    };
    let open = |s: &Scope, access: Requested, extra: &[&str]| -> Result<Lease> {
        let mut bindings = Bindings::new();
        bindings.insert(
            "checkout".into(),
            LocalFilesystem::rooted(s, "code", &w, "/repo", &repo, "rev")?,
        );
        bindings.insert("reports".into(), Arc::new(Reports));
        let mut ops = vec!["open", "mount:/repo", "list", "read"];
        ops.extend(extra);
        let g = Grant::issue(
            &s.authority("code", &w, &access)?,
            unix_time_ms() + 60000,
            &ops,
        )?;
        Lease::open(s, "code", &w, access, g, &bindings, None)
    };
    p.agent("reviewer")?;
    let read = p.agent_files("reviewer", "code")?;
    let agent = open(&s, read.clone(), &["skill", "search"])?;
    check_filesystem(&agent, &s, "/repo/lib.rs", b"{}")?;
    let skill = agent.resolve_skill(&s, "lint-guide", &[])?;
    let g = Grant::issue(&skill.revision, unix_time_ms() + 60000, &["activate"])?;
    assert!(
        agent
            .activate_skill(&s, &skill, &g)?
            .instructions
            .contains("formatting")
    );
    assert_eq!(agent.index(&s, None)?.query(&s, "format", 1)?.len(), 1);
    assert!(
        agent
            .propose(&s, "op", "/reports/r", Some(vec![1]))
            .is_err()
    );
    let no_index = open(&s, read, &["skill"])?;
    assert!(no_index.index(&s, None).is_err());
    let worker = Scope {
        consumer: "workflow/review-change/review".into(),
        ..s.clone()
    };
    let r = p.step_access("review-change", "review", "code", Some("checks"))?;
    assert!(
        p.step_access("review-change", "unselected", "code", Some("checks"))
            .is_err()
    );
    assert!(
        p.step_access("review-change", "review", "code", None)?
            .commands
            .is_empty()
    );
    let rights = ["mount:/reports", "write", "execute"];
    let step = open(&worker, r.clone(), &rights)?;
    let other = Scope {
        subject: "two".into(),
        ..worker.clone()
    };
    let second = open(&other, r.clone(), &rights)?;
    let scratch = root.join("scratch");
    fs::DirBuilder::new().mode(0o700).create(&scratch).unwrap();
    let template = CommandTemplate::pin(
        &fs::canonicalize("/bin/cp").unwrap(),
        vec![
            Argument::Literal("lib.rs".into()),
            Argument::Literal("result.json".into()),
        ],
    )?;
    let backend = LocalSandbox::enable(
        Trust::SingleOperator,
        &scratch,
        BTreeMap::from([("format-check".into(), template)]),
    )?;
    let d = p.sandbox_spec("checks")?;
    let call = Call::new("run-check", "format-check");
    assert!(agent.prepare(&s, &d, &backend, call.clone()).is_err());
    assert!(
        open(&worker, r, &rights[..2])?
            .prepare(&worker, &d, &backend, call.clone())
            .is_err()
    );
    let j = step.prepare(&worker, &d, &backend, call)?;
    let journal = PrivateReceipts::open(&root.join("journal"))?;
    let g = Grant::issue(j.digest(), unix_time_ms() + 60000, &["launch"])?;
    let out = j.run(&worker, &g, &journal, |_, _| {})?;
    assert_eq!(out.candidates["result.json"], b"{}");
    let path = "/reports/result.json";
    assert!(step.read(&worker, path).is_err());
    let patch = j
        .export(&worker, &g, &journal, "result.json", "accept")?
        .review(|patch| patch.target() == path && patch.proposed() == Some(&b"{}"[..]))?;
    let receipt = step.apply(&worker, &patch)?;
    assert_eq!(step.apply(&worker, &patch)?, receipt);
    check_filesystem(&step, &worker, path, b"{}")?;
    assert!(second.read(&other, path).is_err());
    assert!(second.apply(&other, &patch).is_err());
    assert!(step.index(&worker, None).is_err());
    let index = p.source_index()?;
    let consumers = &index.resources["workspace/code"].schema["properties"]["consumers"]["const"];
    assert!(consumers.get("agent/reviewer").is_some());
    assert!(consumers.get("workflow/review-change").is_some());
    println!("reviewer scoped to repo, review step owns staged result, sibling isolated");
    Ok(())
}
