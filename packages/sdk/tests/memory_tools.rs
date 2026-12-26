//! The model never chooses a project, actor, agent or thread.
use agent360_sdk::{authoring::Named, *};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::SeqCst},
};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Label {
    #[serde(rename = "label")]
    _label: String,
}

const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "selections");
const PROMPT: ProjectSource =
    ProjectSource::new("src/agent360_src/agents/prompts/a.md", "private assistant");

#[derive(Default, Clone)]
struct Fixture {
    seen: Arc<Mutex<Vec<Vec<String>>>>,
    revoked: Arc<AtomicBool>,
    results: Arc<Mutex<Vec<Value>>>,
}
impl ModelProvider for Fixture {
    fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
        self.seen
            .lock()
            .unwrap()
            .push(r.tools.iter().map(|t| t.name.clone()).collect());
        let last = r.messages.last().unwrap();
        let command = r
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .unwrap()
            .text_content();
        let input: Value = serde_json::from_str(&command).unwrap();
        let command = input["current"].as_str().unwrap();
        if last.role == Role::Tool {
            self.results.lock().unwrap().push(json!(last));
            if command == "fail" {
                return Err(ProviderError::new("fixture", ProviderErrorKind::Transport));
            }
            if command == "revoke" {
                self.revoked.store(true, SeqCst)
            }
            return Ok(ModelResponse::text(&r.model, "accepted"));
        }
        let args = match command {
            "discover" => return Ok(ModelResponse::text(&r.model, "available")),
            "recall" => json!({"id":"one"}),
            "invalid" => json!({"id":"one","fact":{"label":false}}),
            _ => json!({"id":"one","fact":{"label":"synthetic"}}),
        };
        Ok(ModelResponse::tool_call(
            &r.model,
            "fact-call",
            if command == "recall" {
                "recall"
            } else {
                "store"
            },
            args,
        ))
    }
}
fn policy(read: bool, write: bool) -> LongTerm {
    LongTerm::facts::<Label>()
        .scope(Scope::project_user_agent_thread())
        .read(read)
        .write_after_reply(write)
        .retention_days(1)
        .max_entries(4)
}
fn build(f: &Fixture, mode: LongTerm) -> Result<ProjectBuilder> {
    let memory = AgentMemory::new("primary")
        .short_term(ShortTerm::history(8).thread_scoped())
        .long_term(mode);
    let builder = register! {Project::builder("private",SRC);
        step(builtins::CALL_AGENT); step(builtins::REPLY);
        storage(ProjectStorage{id:"primary",capabilities:Default::default(),offline:||Ok(MemoryRunStore::default())},SRC);
        model("fixture",Model::new(f.clone(),"fixture/text"),SRC);
        surface("web",ChatSurface::Web,SRC);
        memory(memory.named("notes"),SRC);
        agent(ProjectAgent::new("second",SRC,PROMPT,"fixture").memory("notes").max_model_calls(2));
        agent(ProjectAgent::new("a",SRC,PROMPT,"fixture").surface("web").memory("notes").message_flow("chat").max_model_calls(2));
    };
    Named::new(
        "chat",
        SRC,
        Workflow::<String, messaging::Reply>::deferred(|b| {
            WorkflowBuilder::new("chat")
                .then(b.call_agent::<String, String>("a")?)
                .then(b.reply()?.text("reply"))
                .build()
        }),
    )
    .select_workflow(builder)
}
type App = Application<'static, Arc<MemoryRunStore>>;
fn host(f: &Fixture, mode: LongTerm, grant: bool) -> Result<App> {
    let project = build(f, mode)?.build()?;
    let mut cfg = project.config(Arc::new(MemoryRunStore::default()))?;
    cfg.runtime.project_sources = Some(project.source_index()?);
    if grant {
        let revoke = f.revoked.clone();
        cfg.authorizer = Some(Arc::new(move |req: &AccessRequest| {
            if matches!(req.operation, Operation::MemoryTool { .. }) && revoke.load(SeqCst) {
                return None;
            }
            Some(Grant {
                request: req.clone(),
                expires_at_ms: u64::MAX,
            })
        }));
    }
    Application::from_config(cfg)
}
fn send(app: &App, id: &str, user: &str, thread: &str, text: &str) -> Result<DispatchResult> {
    app.dispatch(
        IncomingEvent {
            trigger: "user-message".into(),
            target: Some("a".into()),
            surface: Some("web".into()),
            thread: Some(thread.into()),
            event_id: id.into(),
            payload: json!(text),
            conversation: None,
        },
        &VerifiedCaller::new(user)?,
        None,
    )
}
#[test]
fn effective_tools_require_both_policy_and_authority() -> Result<()> {
    for (mode, grant, expected) in [
        (LongTerm::off(), true, vec![]),
        (policy(true, true), false, vec![]),
        (policy(true, false), true, vec!["recall"]),
        (policy(false, true), true, vec!["store"]),
        (policy(true, true), true, vec!["recall", "store"]),
    ] {
        let f = Fixture::default();
        let app = host(&f, mode, grant)?;
        let manifest = app.source_manifest()?.unwrap();
        if let Some(access) = &manifest.entries["agent/a"].memory_access {
            assert_eq!(access["origin"], "AgentMemory");
            assert_eq!(access["authority_available"], grant);
            if grant {
                assert_eq!(access["allowed_by_policy"], serde_json::json!(expected));
            }
            assert_eq!(access["permission_checked_per_call"], true);
        } else {
            assert!(expected.is_empty());
        }
        let first = send(&app, "show", "a", "private", "discover")?;
        assert_eq!(
            first.run.status,
            RunStatus::Succeeded,
            "{:?}",
            first.run.error
        );
        assert_eq!(f.seen.lock().unwrap()[0], expected);
        f.revoked.store(true, SeqCst);
        send(&app, "hide", "a", "private", "discover")?;
        assert!(f.seen.lock().unwrap().last().unwrap().is_empty());
    }
    let f = Fixture::default();
    let duplicate = authoring::Tool::new("store", "custom", |v: Value| Ok(v));
    assert!(
        build(&f, policy(true, true))?
            .tool(duplicate.registration(), SRC)
            .build()
            .is_err()
    );
    assert!(
        build(&f, LongTerm::facts::<Label>().read(true))?
            .build()
            .is_err()
    );
    assert!(
        build(
            &f,
            policy(true, true).semantic(knowledge::SemanticRecall {
                limit: 1,
                dimension: 1,
                index_dimension: 2,
                embed: |_| Ok(vec![1.0])
            })
        )?
        .build()
        .is_err()
    );
    Ok(())
}
#[test]
fn store_is_post_reply_and_exactly_once_and_reads_are_isolated() -> Result<()> {
    let f = Fixture::default();
    let app = host(&f, policy(true, true), true)?;
    let stored = send(&app, "save", "a", "private", "store")?;
    assert_eq!(
        stored.run.status,
        RunStatus::Succeeded,
        "{:?}",
        stored.run.error
    );
    let thread = stored.conversation.unwrap();
    let caller = VerifiedCaller::new("a")?;
    let memory = app.working_memory("a", &caller, &thread, &|_, _, _| true)?;
    let value = memory.read("one")?.expect("fact was committed");
    assert_eq!(value.1, json!({"label":"synthetic"}));
    app.resume_workflow(&stored.run.id)?;
    assert_eq!(memory.read("one")?, Some(value));
    for (id, user, thread, found) in [
        ("same", "a", "private", true),
        ("other", "b", "private", false),
        ("other-thread", "a", "different", false),
    ] {
        let read = send(&app, id, user, thread, "recall")?;
        assert_eq!(
            read.run.status,
            RunStatus::Succeeded,
            "{:?}",
            read.run.error
        );
        assert_eq!(
            f.results
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .to_string()
                .contains("synthetic"),
            found
        );
    }
    assert!(
        app.working_memory("unbound", &caller, &thread, &|_, _, _| true)
            .is_err()
    );
    let other = app.working_memory("second", &caller, &thread, &|_, _, _| true)?;
    assert!(other.read("one")?.is_none());
    memory.delete("one")?;
    app.resume_workflow(&stored.run.id)?;
    assert!(memory.read("one")?.is_none());
    Ok(())
}
#[test]
fn invalid_failed_and_revoked_stores_leave_no_fact() -> Result<()> {
    for command in ["invalid", "fail", "revoke"] {
        let f = Fixture::default();
        let app = host(&f, policy(false, true), true)?;
        let sent = send(&app, "try", "a", "private", command)?;
        assert_eq!(
            sent.run.status == RunStatus::Succeeded,
            command == "revoke",
            "{:?}",
            sent.run.error
        );
        assert!(
            app.working_memory(
                "a",
                &VerifiedCaller::new("a")?,
                &sent.conversation.unwrap(),
                &|_, _, _| true
            )?
            .read("one")?
            .is_none()
        );
    }
    Ok(())
}

#[test]
fn expired_facts_and_forbidden_calls_are_unavailable() -> Result<()> {
    for (mode, grant, command) in [
        (LongTerm::off(), true, "recall"),
        (policy(true, false), true, "store"),
        (policy(false, true), true, "recall"),
        (policy(true, true), false, "store"),
    ] {
        let f = Fixture::default();
        let app = host(&f, mode, grant)?;
        let denied = send(&app, "denied", "a", "private", command)?;
        assert_eq!(denied.run.status, RunStatus::Failed);
        assert!(f.results.lock().unwrap().is_empty());
    }
    let f = Fixture::default();
    let app = host(&f, policy(true, false), true)?;
    let thread = send(&app, "start", "a", "private", "discover")?
        .conversation
        .unwrap();
    let caller = VerifiedCaller::new("a")?;
    let memory = app.working_memory("a", &caller, &thread, &|_, _, _| true)?;
    let fact = json!({"label":"synthetic"});
    memory.write("one", &fact, agent360_core::unix_time_ms() + 60, None)?;
    std::thread::sleep(std::time::Duration::from_millis(75));
    assert!(memory.read("one")?.is_none());
    assert_eq!(
        send(&app, "check", "a", "private", "recall")?.run.status,
        RunStatus::Succeeded
    );
    assert!(
        !f.results
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .to_string()
            .contains("synthetic")
    );
    let mut cfg = build(&f, policy(true, false))?
        .build()?
        .config(Arc::new(MemoryRunStore::default()))?;
    cfg.memory_store = None;
    assert!(Application::from_config(cfg).is_err());
    Ok(())
}
