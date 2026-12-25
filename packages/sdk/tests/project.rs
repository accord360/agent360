use agent360_sdk::{ChatSurface, ProjectResource, ProjectSource, prelude::*};
use serde_json::json;
const PROJECT: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "declarations");
const AGENT: ProjectSource = ProjectSource::new("src/agent360_src/agents/helper.rs", "definition");
const PROMPT: ProjectSource =
    ProjectSource::new("src/agent360_src/agents/prompts/helper.md", "answer");
fn base() -> ProjectBuilder {
    Project::builder("demo", PROJECT).model(
        "offline",
        Model::new(EchoProvider, "fixture/echo"),
        PROJECT,
    )
}
fn helper() -> ProjectAgent {
    ProjectAgent::new("helper", AGENT, PROMPT, "offline")
}
fn failure(builder: ProjectBuilder, expected: &str) {
    let Err(e) = builder.build() else {
        panic!("expected {expected}");
    };
    assert!(e.0.contains(expected), "{}", e.0);
}

#[test]
fn rejects_partial_projects_before_installation() -> Result<()> {
    let active = base().agent(helper()).build()?.host()?;
    failure(
        base().agent(helper()).agent(helper()),
        "duplicate registration: agent/helper",
    );
    failure(
        base().agent(helper().tool("offline")),
        "wrong reference kind",
    );
    failure(
        base().agent(helper().tool("absent")),
        "missing registration tool/absent",
    );
    failure(base().agent(helper().specialist("nobody")), "agent/nobody");
    failure(base().agent(helper().surface("missing")), "surface/missing");
    failure(
        base()
            .agent(helper())
            .resource(ProjectResource::new("skill", "draft", PROJECT, json!({})).version(2)),
        "unsupported version",
    );
    failure(
        base().agent(helper()).resource(
            ProjectResource::new("skill", "draft", PROJECT, json!({})).requires("agent", "absent"),
        ),
        "agent/absent",
    );
    failure(
        base()
            .agent(helper())
            .resource(ProjectResource::new("tool", "fake", PROJECT, json!({}))),
        "reserved component kind",
    );
    failure(
        base().agent(helper()).surface(
            "web",
            ChatSurface::Web,
            ProjectSource::new("src/agent360_src/agents/helper.rs", "conflict"),
        ),
        "conflicting project source",
    );
    assert!(
        active
            .registry(DiscoveryScope::All)
            .resolve("agent/helper")
            .is_ok()
    );
    assert!(
        active
            .registry(DiscoveryScope::All)
            .resolve("tool/fake")
            .is_err()
    );
    Ok(())
}

#[test]
fn explicit_forward_references_preserve_registry_boundaries() -> Result<()> {
    let project = base()
        .agent(helper().memory("window").surface("web").processor("guard"))
        .processor("guard", |_, _: Frame<'_>| ProcessorDecision::Allow, PROJECT)
        .surface("web", ChatSurface::Web, PROJECT)
        .memory(ProjectMemory::new("window", "primary").history(4), PROJECT)
        .storage(fixture_store(), PROJECT)
        .resource(
            ProjectResource::new("skill", "help", PROJECT, json!({"type":"object"}))
                .requires("agent", "helper"),
        )
        .build()?;
    assert_eq!(project.components().len(), 7);
    let host = project.host()?;
    let registry = host.registry(DiscoveryScope::All);
    registry.resolve("agent/helper")?;
    assert!(registry.resolve("skill/help").is_err());
    assert_eq!(
        host.application().definitions()["memory/helper"].config["short_term_messages"],
        4
    );
    Ok(())
}

use agent360_sdk::{Effect, Host, MemoryRunStore, ProjectSources, SourceWriter};
use std::{fs, sync::Arc};

#[step]
fn length(text: String) -> Result<usize> {
    Ok(text.len())
}
#[step]
fn describe(size: usize) -> Result<String> {
    Ok(size.to_string())
}

fn flow(id: &str) -> Result<agent360_sdk::Graph> {
    WorkflowBuilder::new(id)
        .then(length::step(Effect::Pure).definition("measure"))
        .then(describe::step(Effect::Pure))
        .build()
}
const FLOW: ProjectSource = ProjectSource::new("src/agent360_src/workflows/report.rs", "report");
const SHARED: ProjectSource = ProjectSource::new("src/agent360_src/steps/measure.rs", "measure");
const SETTINGS: ProjectSource = ProjectSource::new("src/agent360_src/settings/options.json", "{}");

fn reports(path: ProjectSource) -> Result<Project> {
    base()
        .agent(helper())
        .step("measure", SHARED)
        .workflow(flow("first")?, path)
        .workflow(flow("second")?, FLOW)
        .resource(
            ProjectResource::new(
                "skill",
                "help",
                SETTINGS,
                json!({"type":"object","default":"sensitive-example"}),
            )
            .writer(SourceWriter::Json),
        )
        .build()
}

#[test]
fn generated_index_joins_shared_and_inline_definitions() -> Result<()> {
    failure(
        base().workflow(flow("first")?, FLOW),
        "missing registration step-definition/measure",
    );
    let project = reports(FLOW)?;
    let index = project.source_index()?;
    let manifest = project
        .host()?
        .application()
        .validate_project_sources(&index)?;
    let shared = &manifest.entries["step/[\"first\",\"length\"]"];
    assert!(shared.dependencies.contains("step-definition/measure"));
    assert_eq!(shared.files[0].owners.len(), 3);
    assert!(
        shared.files[0]
            .owners
            .contains("step/[\"second\",\"length\"]")
    );
    let inline = &manifest.entries["step/[\"first\",\"describe\"]"];
    assert_eq!(inline.files[0].path, "src/agent360_src/workflows/report.rs");
    assert!(inline.files[0].owners.contains("workflow/first"));
    assert_eq!(
        manifest.entries["skill/help"].writer,
        Some(SourceWriter::Json)
    );
    assert!(
        manifest.entries["model/helper"]
            .dependencies
            .contains("model-choice/offline")
    );
    assert_eq!(
        manifest.entries["prompt/helper"].writer,
        Some(SourceWriter::Markdown)
    );
    assert!(manifest.entries["trigger/sdk-local"].read_only.is_some());
    let json = serde_json::to_string(&index).unwrap();
    assert!(!json.contains("digests"));
    assert!(!json.contains("sensitive-example"));
    let mut round_trip: ProjectSources = serde_json::from_str(&json).unwrap();
    round_trip.digests = index.digests.clone();
    assert_eq!(
        manifest,
        project
            .host()?
            .application()
            .validate_project_sources(&round_trip)?
    );
    Ok(())
}

#[test]
fn checkout_drift_cannot_install_or_reassign_an_identity() -> Result<()> {
    let root = std::env::temp_dir().join(format!("sdk-source-review-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let write = |path: &str, content: &str| {
        let path = root.join("src/agent360_src").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    };
    for (name, content) in [
        ("project.rs", "declarations"),
        ("agents/helper.rs", "definition"),
        ("agents/prompts/helper.md", "answer"),
        ("workflows/report.rs", "report"),
        ("steps/measure.rs", "measure"),
        ("settings/options.json", "{}"),
    ] {
        write(name, content);
    }
    let project = reports(FLOW)?;
    let file = root.join("studio.bindings.json");
    let store = Arc::new(MemoryRunStore::default());
    assert!(project.verified_config(&root, store.clone()).is_err());
    project.generate_sources(&root)?;
    let host = Host::from_config(project.verified_config(&root, store.clone())?)?;
    let original = host.application().source_manifest()?.unwrap();
    let bytes = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    reports(FLOW)?.generate_sources(&root)?;
    assert_eq!(fs::read(&file).unwrap(), bytes);
    let mut edited: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    edited["components"]["agent/injected"] = json!(["src/agent360_src/agents/helper.rs"]);
    fs::write(&file, edited.to_string()).unwrap();
    assert!(project.verified_config(&root, store.clone()).is_err());
    assert!(
        host.registry(DiscoveryScope::All)
            .resolve("agent/injected")
            .is_err()
    );
    project.generate_sources(&root)?;
    write("workflows/moved.rs", "report");
    let moved = reports(ProjectSource::new(
        "src/agent360_src/workflows/moved.rs",
        "report",
    ))?;
    assert!(moved.check_sources(&root).is_err());
    moved.generate_sources(&root)?;
    let rebuilt = Host::from_config(moved.verified_config(&root, store)?)?;
    let next = rebuilt.application().source_manifest()?.unwrap();
    assert_ne!(original.index_digest, next.index_digest);
    assert!(original.entries.keys().eq(next.entries.keys()));
    assert!(
        next.entries["workflow/first"].files[0]
            .path
            .ends_with("/moved.rs")
    );
    assert!(
        next.entries["workflow/second"].files[0]
            .path
            .ends_with("/report.rs")
    );
    assert_eq!(host.application().source_manifest()?.unwrap(), original);
    write("agents/prompts/helper.md", "user edit");
    let before = fs::read(&file).unwrap();
    assert!(moved.generate_sources(&root).is_err());
    assert_eq!(fs::read(&file).unwrap(), before);
    fs::remove_dir_all(root).unwrap();
    Ok(())
}

fn fixture_store() -> ProjectStorage {
    ProjectStorage {
        id: "primary",
        capabilities: Default::default(),
        offline: || Ok(MemoryRunStore::default()),
    }
}

#[test]
fn construction_rejects_placeholders_cycles_and_incompatible_stores() {
    let resource =
        |name: &str| ProjectResource::new("skill", name, PROJECT, json!({"type":"object"}));
    failure(
        base()
            .resource(resource("a").requires("skill", "b"))
            .resource(resource("b").requires("skill", "a")),
        "cyclic component",
    );
    failure(
        base().resource(ProjectResource::new("skill", "scalar", PROJECT, json!(8))),
        "missing typed contract",
    );
    failure(
        base().resource(ProjectResource::new(
            "storage",
            "flags",
            PROJECT,
            json!({"memory":true}),
        )),
        "reserved component",
    );
    failure(
        base().memory(ProjectMemory::new("unbound", "wrong").history(8), PROJECT),
        "storage/wrong",
    );
    failure(
        base()
            .storage(fixture_store(), PROJECT)
            .memory(ProjectMemory::new("zero", "primary"), PROJECT),
        "invalid history",
    );
}

#[test]
fn offline_storage_is_lazy_and_failure_does_not_replace_an_active_host() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let build = |offline| {
        base()
            .storage(
                ProjectStorage {
                    offline,
                    ..fixture_store()
                },
                PROJECT,
            )
            .memory(ProjectMemory::new("window", "primary").history(8), PROJECT)
            .agent(helper().memory("window"))
            .build()
    };
    let project = build(|| {
        CALLS.fetch_add(1, Ordering::SeqCst);
        Ok(Default::default())
    })?;
    project.inspect_sources(&project.source_index()?)?;
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    let active = project.host()?;
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    let invalid = build(|| Err(agent360_sdk::Error("unavailable store".into())))?;
    assert!(invalid.host().is_err());
    assert!(
        active
            .registry(DiscoveryScope::All)
            .resolve("agent/helper")
            .is_ok()
    );
    Ok(())
}

#[test]
fn authorized_working_facts_are_scoped_bounded_and_opt_in() -> Result<()> {
    use agent360_sdk::{
        knowledge::{Access, SemanticRecall, WorkingPolicy},
        unix_time_ms,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let policy = WorkingPolicy {
        schema: json!({"type":"object","properties":{"tag":{"type":"string"}},"required":["tag"],"additionalProperties":false}),
        retention_seconds: 60,
        semantic: Some(SemanticRecall {
            limit: 1,
            dimension: 1,
            index_dimension: 1,
            embed: |s| {
                CALLS.fetch_add(1, Ordering::SeqCst);
                assert!(!s.contains("hidden"));
                Ok(vec![if s.contains("red") { 1.0 } else { 0.0 }])
            },
        }),
    };
    let build = |policy| {
        base()
            .storage(fixture_store(), PROJECT)
            .agent(helper().memory("facts"))
            .memory(
                ProjectMemory::new("facts", "primary")
                    .history(8)
                    .working(policy),
                PROJECT,
            )
    };
    for invalid in [0, 1, 2, 3] {
        let mut p = policy.clone();
        match invalid {
            0 => p.schema = json!(null),
            1 => p.semantic.as_mut().unwrap().limit = 0,
            2 => p.semantic.as_mut().unwrap().dimension = 2,
            _ => p.retention_seconds = 0,
        }
        failure(build(p), "invalid working memory");
    }
    let mut unavailable = fixture_store();
    unavailable.capabilities.memory = false;
    failure(
        base().storage(unavailable, PROJECT).memory(
            ProjectMemory::new("facts", "primary")
                .history(8)
                .working(policy.clone()),
            PROJECT,
        ),
        "working memory requires a store",
    );
    let caller = VerifiedCaller::new("caller")?;
    let allow = |_: Access, _: &str, _: &str| true;
    let defaults = base().agent(helper()).build()?.host()?;
    assert!(
        defaults
            .application()
            .working_memory("helper", &caller, "one", &allow)
            .is_err()
    );
    let project = build(policy).build()?;
    let host = project.host()?;
    let app = host.application();
    let memory = app.working_memory("helper", &caller, "one", &allow)?;
    let expires = unix_time_ms() + 30_000;
    let red = json!({"tag":"red"});
    assert!(
        memory
            .write("bad", &json!({"tag":0}), expires, None)
            .is_err()
    );
    assert!(memory.write("bad", &red, expires + 90_000, None).is_err());
    let rev = memory.write("b", &red, expires, None)?;
    memory.write("a", &json!({"tag":"blue"}), expires, None)?;
    memory.write("private", &json!({"tag":"hidden"}), expires, None)?;
    memory.write(
        "expired",
        &json!({"tag":"hidden"}),
        unix_time_ms() + 30,
        None,
    )?;
    std::thread::sleep(std::time::Duration::from_millis(40));
    let read = app.working_memory("helper", &caller, "one", &|a, _, id| {
        a == Access::Read && id != "private"
    })?;
    assert!(read.write("b", &red, expires, Some(rev)).is_err());
    assert!(read.write("new", &red, expires, None).is_err());
    assert!(read.delete("b").is_err());
    assert!(read.read("expired")?.is_none());
    assert!(
        app.working_memory("helper", &caller, "two", &allow)?
            .read("a")?
            .is_none()
    );
    assert!(
        app.working_memory("helper", &VerifiedCaller::new("other")?, "one", &allow)?
            .read("a")?
            .is_none()
    );
    assert_eq!(CALLS.load(Ordering::SeqCst), 0);
    let ranked = read.recall("red")?;
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].source, "b");
    assert_eq!(CALLS.load(Ordering::SeqCst), 3);
    memory.delete("b")?;
    assert_eq!(read.recall("red")?[0].source, "a");
    assert!(
        !json!(project.inspect_sources(&project.source_index()?)?)
            .to_string()
            .contains("hidden")
    );
    Ok(())
}

#[test]
fn changing_one_history_window_keeps_the_other_policy_and_store_independent() -> Result<()> {
    for limit in [8, 3] {
        let project = base()
            .storage(fixture_store(), PROJECT)
            .memory(
                ProjectMemory::new("recent", "primary")
                    .history(limit)
                    .thread_scoped(),
                PROJECT,
            )
            .memory(ProjectMemory::new("other", "primary").history(8), PROJECT)
            .agent(helper().memory("recent"))
            .agent(ProjectAgent::new("reader", AGENT, PROMPT, "offline").memory("other"))
            .build()?;
        let config = project.config(Arc::new(MemoryRunStore::default()))?;
        assert_eq!(config.agents.len(), 2);
        for agent in &config.agents {
            let p = &agent.agent().policy;
            let scoped = agent.key() == "helper";
            assert_eq!(p.short_term_messages, if scoped { limit } else { 8 });
            assert_eq!(p.thread_scoped_history, scoped);
            assert!(p.long_term.is_none() && p.execution.working.is_none());
        }
    }
    Ok(())
}
