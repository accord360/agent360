use agent360_sdk::{
    AgentWorkspace, Configured, Project, ProjectSource, Result, Sandbox, mounted::*,
};

#[agent360_sdk::workspace(name = "code")]
fn code() -> Result<agent360_sdk::WorkspaceDefinition> {
    let root = std::env::current_dir().unwrap();
    let runtime = agent360_sdk::WorkspaceRuntime::new("sample", "fixture")
        .local_files("checkout", root.join("src-snapshot"), "rev")
        .trusted_local(
            &root.join("private-state"),
            BTreeMap::from([("format-check".into(), copy_template()?)]),
            |call, _| call.operation == "verify",
        )?;
    Ok(agent360_sdk::WorkspaceDefinition::new(files()?)
        .sandbox("checks", checks())
        .runtime(runtime))
}
fn files() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .mount("/repo", LocalFilesystem::binding("checkout"))
        .mount("/tmp", MemoryFilesystem::per_run())
        .mount("/reports", Filesystem::binding("reports").review_writes())
        .tools([Files::List, Files::Read, Files::ProposeWrite])
        .skills(Skills::from("/repo/skills").allow(["lint-guide"]))
        .search(Search::keyword().under("/repo/docs"))
        .build()
}
fn checks() -> agent360_sdk::SandboxBuilder {
    Sandbox::builder(LocalSandbox::trusted().command("format-check"))
        .stage_input("/repo/lib.rs", "lib.rs")
        .capture_output("result.json", "/reports/result.json")
}

#[agent360_sdk::agent(name = "checker")]
fn checker() -> LlmAgent {
    LlmAgent::new("Checker")
        .model_profile("offline")
        .instructions(ProjectSource::new(
            "src/agent360_src/agents/prompts/checker.md",
            "Check files.",
        ))
        .workspace("code", |r| {
            r.mount("/repo")
                .files([Files::Read])
                .command("format-check")
        })
        .channels(["web"])
        .on_message("review-change")
        .handle_workspace(check)
}
fn check(
    input: String,
    _: &agent360_sdk::AgentContext<'_>,
    workspace: &agent360_sdk::RuntimeWorkspaceView<'_>,
) -> Result<String> {
    let files = workspace.filesystem();
    assert_eq!(files.read_file("/repo/lib.rs")?.data, b"{}");
    assert!(files.read_file("/reports/result.json").is_err());
    let sandbox = workspace.sandbox()?;
    assert!(
        sandbox
            .execute_command(Call::new("unexpected", "undeclared"))
            .is_err()
    );
    let call = Call::new(&input, "format-check");
    let result = sandbox.execute_command(call.clone())?;
    assert_eq!(result.candidates["result.json"], b"{}");
    assert_eq!(sandbox.execute_command(call)?.candidates, result.candidates);
    Ok("checked".into())
}
pub fn run() -> Result<()> {
    let p = agent360_sdk::project! {"coding";channel(web);workspace(code); model_profile(offline); agent(reviewer);agent(checker);step(review);workflow(review_change);}.build()?;
    let manual = Project::builder(
        "coding",
        ProjectSource::new("src/agent360_src/project.rs", include_str!("project.rs")),
    )
    .mounted_workspace("code", files()?, code::source())
    .execution_sandbox(
        "checks",
        checks().workspace("code").build()?,
        code::source(),
    )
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
        .channels(["web"])
        .on_message("review-change")
        .handle_workspace(|_, _, workspace| {
            assert_eq!(
                workspace.filesystem().read_file("/repo/lib.rs")?.data,
                b"{}"
            );
            assert!(workspace.filesystem().read_dir("/tmp").is_err());
            assert!(workspace.sandbox().is_err());
            Ok("read only".into())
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
    let config = p.config(Arc::new(agent360_sdk::MemoryRunStore::default()))?;
    let executor = config
        .agents
        .iter()
        .find_map(|a| match a {
            agent360_sdk::AgentRegistration::Handler { key, executor, .. } if key == "checker" => {
                Some(executor)
            }
            _ => None,
        })
        .unwrap();
    let mut invocation = agent360_sdk::Invocation {
        run_id: "direct".into(),
        ..Default::default()
    };
    assert!(
        executor
            .execute_with_context("verify", &invocation)
            .is_err()
    );
    invocation.user_id = Some("one".into());
    assert!(
        executor
            .execute_with_context("denied", &invocation)
            .is_err()
    );
    assert_eq!(
        executor.execute_with_context("verify", &invocation)?,
        "checked"
    );
    let reviewer = config
        .agents
        .iter()
        .find_map(|a| match a {
            agent360_sdk::AgentRegistration::Handler { key, executor, .. } if key == "reviewer" => {
                Some(executor)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        reviewer.execute_with_context("inspect", &invocation)?,
        "read only"
    );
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
    let files_only = agent.workspace(&s)?;
    assert!(files_only.sandbox().is_err());
    assert_eq!(
        files_only.filesystem().read_file("/repo/lib.rs")?.data,
        b"{}"
    );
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
    let template = copy_template()?;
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
    let journal = PrivateReceipts::open(&root.join("journal"))?;
    let workspace = step
        .workspace(&worker)?
        .with_sandbox(d, &backend, &journal)?;
    let files = workspace.filesystem();
    let j = workspace.sandbox()?.prepare(call)?;
    let g = Grant::issue(j.digest(), unix_time_ms() + 60000, &["launch"])?;
    let out = j.run(&g)?;
    assert_eq!(out.candidates["result.json"], b"{}");
    let path = "/reports/result.json";
    assert!(files.read_file(path).is_err());
    let patch = j
        .export(&g, "result.json", "accept")?
        .review(|patch| patch.target() == path && patch.proposed() == Some(&b"{}"[..]))?;
    let receipt = files.apply(&patch)?;
    assert_eq!(files.apply(&patch)?, receipt);
    assert_eq!(files.read_file(path)?.data, b"{}");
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

fn copy_template() -> Result<CommandTemplate> {
    CommandTemplate::pin(
        &fs::canonicalize("/bin/cp").unwrap(),
        vec![
            Argument::Literal("lib.rs".into()),
            Argument::Literal("result.json".into()),
        ],
    )
}

#[agent360_sdk::channel(name = "web")]
fn web() -> agent360_sdk::AgentChannel {
    agent360_sdk::AgentChannel::web()
}
