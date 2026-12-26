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

fn portable(text: &'static str) -> Result<Project> {
    use agent360_sdk::{SourceWriter, settings::EnvField};
    let key = EnvField::secret("DEMO_MODEL_KEY", "test binding", |v| !v.is_empty());
    base()
        .agent(
            helper()
                .max_model_calls(8)
                .uses("secret-reference", "model"),
        )
        .step("measure", SHARED)
        .workflow(flow("measure-text")?, FLOW)
        .resource(ProjectResource::secret_reference("model", PROJECT, &key)?)
        .resource(
            ProjectResource::new(
                "configuration",
                "defaults",
                ProjectSource::new("src/agent360_src/settings/studio.json", text),
                json!({}),
            )
            .writer(SourceWriter::Settings),
        )
        .build()
}
#[test]
fn git_portable_settings_resolve_once_from_compiled_owners() -> Result<()> {
    use agent360_sdk::git::Build;
    let release = Build {
        application: "demo".into(),
        repository: "example".into(),
        root: ".".into(),
        commit: "a".repeat(40),
        artifact: "b".repeat(64),
    };
    let build = |text| {
        let p = portable(text)?;
        p.git_candidate(release.clone(), p.source_index()?)
    };
    let default = build("{}")?;
    let fields = &default.components["agent/helper"].config;
    assert_eq!(fields["max_model_calls"], 8);
    let with_limit = |limit: serde_json::Value| {
        let mut fields = fields.clone();
        fields["max_model_calls"] = limit;
        build(Box::leak(
            json!({"agent/helper":fields}).to_string().into_boxed_str(),
        ))
    };
    let four = with_limit(json!(4))?;
    let agent = &four.components["agent/helper"];
    assert_eq!(agent.config["max_model_calls"], 4);
    assert_eq!(
        agent.schema["fields"]["max_model_calls"]["owner"],
        "configuration/defaults"
    );
    assert_eq!(
        default.components["agent/helper"].schema["fields"]["max_model_calls"]["origin"],
        "default"
    );
    assert_ne!(four.reference()?.settings, default.reference()?.settings);
    assert_eq!(build("{}")?.reference()?, default.reference()?);
    for v in [json!(0), json!("8"), json!(9), json!(null)] {
        assert!(with_limit(v).is_err())
    }
    for text in [
        r#"{"agent/helper":{}}"#,
        r#"{"agent/helper":{},"agent/helper":{}}"#,
        r#"{"agent/other":{}}"#,
    ] {
        assert!(build(text).is_err())
    }
    let p = portable("{}")?;
    let mut stale = p.source_index()?;
    stale.digests.clear();
    assert!(p.git_candidate(release, stale).is_err());
    let wire = serde_json::to_string(&default).unwrap();
    assert!(wire.contains("DEMO_MODEL_KEY") && !wire.contains("declarations"));
    Ok(())
}

#[test]
fn secret_rotation_changes_only_runtime_resolution() -> Result<()> {
    use agent360_sdk::settings::{EnvField, Requirement, Resolution, SettingsCatalog};
    let key = EnvField::secret("DEMO_MODEL_KEY", "test binding", |v| !v.is_empty());
    let mut settings = SettingsCatalog::default();
    settings.declare("offline", &key, Requirement::Required)?;
    let mut prior = None;
    for value in ["synthetic-fixture-first", "synthetic-fixture-second"] {
        let mut runtime = Resolution::default();
        let env =
            std::collections::BTreeMap::from([("DEMO_MODEL_KEY".to_owned(), value.to_owned())]);
        settings.resolve_fields(&Default::default(), &env, &Default::default(), &mut runtime);
        assert_eq!(runtime.settings().require(&key)?.expose(), value);
        let p = portable("{}")?;
        let candidate = p.git_candidate(build_id("a"), p.source_index()?)?;
        assert!(
            !serde_json::to_string(&candidate)
                .unwrap()
                .contains("synthetic-fixture")
        );
        let release = candidate.reference()?;
        if let Some(first) = &prior {
            assert_eq!(&release, first)
        }
        prior = Some(release);
    }
    Ok(())
}
fn build_id(tag: &str) -> agent360_sdk::git::Build {
    agent360_sdk::git::Build {
        application: "demo".into(),
        repository: "example".into(),
        root: ".".into(),
        commit: tag.repeat(40),
        artifact: tag.repeat(64),
    }
}
// Reuse the same SDK project and test harness but link a second worker with
// a distinct Rust crate identity. No modified executable or fake digest.
fn second_worker() -> std::path::PathBuf {
    let build = std::process::Command::new(env!("CARGO"))
        .args([
            "rustc",
            "--offline",
            "--locked",
            "--test",
            "project",
            "--message-format=json",
            "--",
            "-C",
            "metadata=agent360_fixture_b",
        ])
        .env_remove("AGENT360_TEST_POSTGRES")
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    String::from_utf8(build.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find_map(|v| {
            if v["target"]["name"] == "project" {
                v["executable"].as_str().map(std::path::PathBuf::from)
            } else {
                None
            }
        })
        .unwrap()
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn git_settings_selection_recovery_and_drift() -> Result<()> {
    use agent360_sdk::{Application, CatalogStore, GitReleases, PostgresStore, Workspace, git::*};
    use std::sync::Arc;
    let open = || {
        PostgresStore::connect_local(&std::env::var("AGENT360_TEST_POSTGRES").unwrap())
            .map(Arc::new)
    };
    // Each immutable catalog build has a distinct real executable. The child
    // only runs B, sharing the disposable database and the exact scoped records.
    if let Ok(records) = std::env::var("AGENT360_TEST_RELEASE_B") {
        let (prior, active): (Activation, Activation) = serde_json::from_str(&records).unwrap();
        let p = portable("{}")?;
        let mut cfg = p.config(open()?)?;
        cfg.runtime.project_sources = Some(p.source_index()?);
        let workspace = active.workspace.clone();
        cfg.runtime.git_releases = Some(GitReleases {
            active,
            history: [(prior.generation, prior)].into(),
            candidate: None,
        });
        cfg.runtime.call_ceilings.insert("helper".into(), 6);
        let promoted = Application::from_config_in(cfg, workspace)?;
        let run = promoted.run_workflow(
            "measure-text",
            "run-b",
            json!("synthetic"),
            Default::default(),
        )?;
        assert_eq!(
            run.context.release_pin.unwrap().artifact,
            executable_digest()?
        );
        assert_eq!(
            promoted.reviewed_values("agent/helper")?["active"]["effective_limit"],
            6
        );
        return Ok(());
    }
    let db = open()?;
    let workspace = Workspace {
        project: agent360_core::telemetry::TraceContext::fresh().trace_id,
        ..Workspace::default()
    };
    let scope = workspace.scope("demo")?;
    let other = Workspace {
        environment: "staging".to_owned(),
        ..workspace.clone()
    };
    let eight = portable("{}")?;
    let worker = second_worker();
    let mut second_build = build_id("b");
    {
        use sha2::{Digest, Sha256};
        use std::fmt::Write;
        let mut hash = Sha256::new();
        let mut executable = fs::File::open(&worker).unwrap();
        let mut buf = [0; 65536];
        loop {
            let count = std::io::Read::read(&mut executable, &mut buf).unwrap();
            if count == 0 {
                break;
            }
            hash.update(&buf[..count]);
        }
        second_build.artifact.clear();
        for byte in hash.finalize() {
            write!(second_build.artifact, "{byte:02x}").unwrap()
        }
    }
    assert_ne!(second_build.artifact, executable_digest()?);
    let second = eight.git_candidate(second_build, eight.source_index()?)?;
    let mut low = second.components["agent/helper"].config.clone();
    low["max_model_calls"] = json!(4);
    let four = portable(Box::leak(
        json!({"agent/helper":low}).to_string().into_boxed_str(),
    ))?;
    let first = four.git_candidate(
        Build {
            artifact: executable_digest()?,
            ..build_id("a")
        },
        four.source_index()?,
    )?;
    let (a, b) = (first.reference()?, second.reference()?);
    let configure = |p: &Project| {
        let mut config = p.config(open()?)?;
        config.runtime.project_sources = Some(p.source_index()?);
        Ok::<_, agent360_sdk::Error>(config)
    };
    // Pre-existing operational records and DB overrides survive a linked import.
    let legacy = Application::from_config_in(configure(&eight)?, workspace.clone())?;
    let actor = VerifiedCaller::new("fixture")?;
    let generation = legacy.snapshot(None)?.generation;
    let edit = legacy.save_edit(&actor, generation, "agent/helper".into(), low.clone())?;
    legacy.publish_edit(&actor, &edit.id)?;
    let old = legacy.snapshot(None)?;
    let draft = legacy.save_edit(&actor, old.generation, "agent/helper".into(), low.clone())?;
    let mut linked = configure(&eight)?;
    linked.runtime.linked_sources = true;
    let local = Application::from_config_in(linked, workspace.clone())?;
    assert_eq!(
        local.snapshot(None)?.components["agent/helper"].config["max_model_calls"],
        8
    );
    assert_eq!(local.reviewed_values("agent/helper")?["drift"], true);
    assert!(local.publish_edit(&actor, &draft.id).is_err());
    assert!(
        local
            .restore_agent(&actor, "helper", old.generation, generation, |_| true)
            .is_err()
    );

    let activation = |generation: i64, release: &Reference| Activation {
        workspace: workspace.clone(),
        release: release.clone(),
        generation,
        predecessor: (generation > 1).then_some(generation - 1),
        audit_id: format!("test-{generation}"),
    };
    let (one, two, three) = (activation(1, &a), activation(2, &b), activation(3, &a));
    let launch =
        |p: &Project, active: Activation, candidate: Option<Reference>, prior: &[Activation]| {
            let mut config = configure(p)?;
            config.runtime.git_releases = Some(GitReleases {
                active,
                candidate,
                history: prior.iter().map(|a| (a.generation, a.clone())).collect(),
            });
            config.runtime.call_ceilings.insert("helper".into(), 6);
            Application::from_config_in(config, workspace.clone())
        };
    assert!(launch(&four, one.clone(), None, &[]).is_err());
    let retained = serde_json::to_vec(&first).unwrap();
    db.index_git(&scope, &first.verify(&a)?)?;
    let active = launch(&four, one.clone(), None, &[])?;
    let run_a = active
        .run_workflow(
            "measure-text",
            "run-a",
            json!("synthetic"),
            Default::default(),
        )?
        .context
        .config_generation
        .unwrap();
    assert_eq!(active.pinned_settings(run_a)?["limits"]["helper"], 4);
    assert!(
        active
            .save_edit(&actor, 1, "agent/helper".into(), low)
            .is_err()
    );
    let new = second.verify(&b)?;
    db.index_git(&scope, &new)?;
    let restart = launch(&four, one.clone(), Some(b.clone()), &[])?;
    let comparison = restart.reviewed_values("agent/helper")?;
    assert_eq!(comparison["active"]["config"]["max_model_calls"], 4);
    assert_eq!(comparison["candidate"]["config"]["max_model_calls"], 8);
    assert!(launch(&eight, one.clone(), None, &[]).is_err());
    assert!(launch(&eight, two.clone(), None, std::slice::from_ref(&one)).is_err());
    assert!(
        std::process::Command::new(worker)
            .args([
                "--ignored",
                "--exact",
                "git_settings_selection_recovery_and_drift"
            ])
            .env("AGENT360_TEST_RELEASE_B", json!([one, two]).to_string())
            .status()
            .unwrap()
            .success()
    );
    let run_b = two.generation;
    let rolled = launch(&four, three, None, &[one, two])?;
    assert_eq!(
        rolled.graph_run("run-a")?.context.config_generation,
        Some(run_a)
    );
    assert_eq!(
        rolled.graph_run("run-b")?.context.config_generation,
        Some(run_b)
    );
    let run_c = rolled
        .run_workflow(
            "measure-text",
            "run-c",
            json!("synthetic"),
            Default::default(),
        )?
        .context
        .config_generation
        .unwrap();
    assert_eq!(
        rolled
            .agent_history("helper")?
            .iter()
            .map(|s| s.generation)
            .collect::<Vec<_>>(),
        [3, 2, 1]
    );
    for (g, n) in [(run_a, 4), (run_b, 8), (run_c, 4)] {
        assert_eq!(rolled.pinned_settings(g)?["limits"]["helper"], n);
    }
    assert!(rolled.pinned_settings(99).is_err());
    let allowed = std::cell::Cell::new(true);
    let inspect = || {
        search(db.as_ref(), &workspace, &b, "agent/helper", |_| {
            allowed.get()
        })
    };
    assert_eq!(inspect()?.entries.len(), 1);
    allowed.set(false);
    assert!(inspect().is_err());
    assert!(db.read_git(&other.scope("demo")?, &b).is_err());
    // Fresh environment has independent release selection, grants and runtime state.
    let restored: Candidate = serde_json::from_slice(&retained).unwrap();
    db.index_git(&other.scope("demo")?, &restored.verify(&a)?)?;
    assert_eq!(
        db.read_git(&other.scope("demo")?, &a)?
            .candidate()
            .reference()?,
        a
    );
    let mut independent = configure(&four)?;
    let mut separate = activation(1, &a);
    separate.workspace = other.clone();
    independent.runtime.git_releases = Some(GitReleases {
        active: separate,
        history: Default::default(),
        candidate: None,
    });
    let clean = Application::from_config_in(independent, other.clone())?;
    assert!(clean.graph_run("run-a").is_err());
    assert_eq!(clean.snapshot(None)?.generation, 1);
    assert_eq!(rolled.snapshot(None)?.generation, 3);
    assert!(db.draft(&other.scope("demo")?, &draft.id).is_err());
    assert_eq!(db.draft(&scope, &draft.id)?, draft);
    assert_eq!(legacy.snapshot(None)?, old);
    let mut tampered: Candidate = serde_json::from_slice(&retained).unwrap();
    tampered.components.get_mut("agent/helper").unwrap().config["max_model_calls"] = json!(7);
    assert!(tampered.verify(&a).is_err());
    assert_eq!(rolled.pinned_settings(run_a)?["limits"]["helper"], 4);
    Ok(())
}
