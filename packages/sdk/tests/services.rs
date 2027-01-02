use agent360_sdk::authoring::McpServer;
use agent360_sdk::{
    MemoryRunStore, PostgresStore, Result, SqliteStore, StateStore, Workspace, services::*,
    unix_time_ms,
};
use serde_json::json;
use std::collections::BTreeSet;
fn scope(s: &str) -> Scopes {
    BTreeSet::from([s.into()])
}
fn defs() -> Result<Services> {
    let mut defs = Services::default();
    for id in ["calendar", "salesforce", "sheets", "drive"] {
        defs.declare(
            Kind::App,
            id,
            id,
            [(
                "list".into(),
                Contract {
                    schema: "fixture".into(),
                    scopes: ["read".into(), "write".into()].into(),
                },
            )]
            .into(),
            "v1",
        )?;
    }
    for id in ["search", "schedule"] {
        defs.declare(
            Kind::Server,
            id,
            id,
            [(
                "find".into(),
                Contract {
                    schema: "fixture".into(),
                    scopes: scope("call"),
                },
            )]
            .into(),
            "v2",
        )?;
        defs.edge(id, "drive", "*", scope("read"))?;
    }
    defs.edge("schedule", "calendar", "find", scope("read"))?;
    defs.edge("schedule", "sheets", "find", scope("write"))?;
    Ok(defs)
}
fn setup(t: &Target, id: &str, owner: Owner) -> Setup {
    Setup {
        id: id.into(),
        target: t.clone(),
        revision: 1,
        owner,
        enabled: true,
        method: "offline".into(),
        issuer: "fixture".into(),
        audience: t.id.clone(),
        client_ref: "vault:client".into(),
        secret_ref: Some("vault:key".into()),
        allowed: scope(if t.kind == Kind::Server {
            "call"
        } else {
            "read"
        }),
        designated: (owner == Owner::System).then(|| ("bot".into(), id.into())),
    }
}
fn grant(c: &Setup, id: &str, who: &str) -> Authorization {
    Authorization {
        id: id.into(),
        config: c.id.clone(),
        owner: c.owner,
        principal: who.into(),
        account: if c.owner == Owner::System {
            c.id.clone()
        } else {
            who.into()
        },
        version: 1,
        scopes: c.allowed.clone(),
        expires: unix_time_ms() + 120000,
        credential_ref: "vault:offline".into(),
    }
}
fn exercise(store: &dyn StateStore, app: &str) -> Result<()> {
    let w = Workspace::default();
    let d = Directory::new(store, &w, app)?;
    let other = Directory::new(
        store,
        &Workspace {
            tenant: "other".into(),
            ..w.clone()
        },
        app,
    )?;
    let defs = defs()?;
    d.project(&defs)?;
    d.project(&defs)?;
    let t = &defs.get("connected-app/salesforce")?.target;
    let mut user = setup(t, "oauth", Owner::User);
    assert!(other.configure(user.clone()).is_err());
    d.configure(user.clone())?;
    for id in ["alice", "bob"] {
        d.authorize(grant(&user, id, id), 1)?;
    }
    assert!(d.authorize(grant(&user, "dup", "alice"), 1).is_err());
    d.revoke("alice", 1)?;
    assert!(!d.ready("alice")? && d.ready("bob")?);
    user.revision = 2;
    user.allowed.insert("write".into());
    d.configure(user.clone())?;
    assert!(d.ready("bob")?);
    user.revision = 3;
    user.allowed = scope("write");
    d.configure(user.clone())?;
    assert!(!d.ready("bob")?);
    user.revision = 4;
    user.allowed = scope("read");
    user.client_ref = "vault:other".into();
    d.configure(user)?;
    assert!(!d.ready("bob")?);
    for id in ["a", "b"] {
        let c = setup(t, id, Owner::System);
        d.configure(c.clone())?;
        let mut a = grant(&c, id, "bot");
        let won = std::thread::scope(|s| {
            let one = s.spawn(|| d.authorize(a.clone(), 1));
            let two = s.spawn(|| d.authorize(a.clone(), 1));
            one.join().unwrap().is_ok() != two.join().unwrap().is_ok()
        });
        assert!(won);
        assert!(
            d.authorize(grant(&c, &format!("dup-{id}"), "bot"), 1)
                .is_err()
        );
        a.version = 2;
        a.credential_ref = "vault:rotated".into();
        d.authorize(a, 1)?;
        assert!(d.ready(id)?);
    }
    let mut upgraded = Services::default();
    let old = defs.get("connected-app/salesforce")?;
    upgraded.declare(
        Kind::App,
        "salesforce",
        "salesforce",
        old.contracts.clone(),
        "revised",
    )?;
    d.project(&upgraded)?;
    assert!(d.ready("b")?);
    let mut bad = defs.clone();
    let e = bad.edges.pop_first().unwrap();
    bad.edges.insert(Edge {
        selector: "invalid".into(),
        ..e
    });
    assert!(d.project(&bad).is_err());
    assert!(other.ready("a").is_err());
    let scope = w.scope(app)?;
    let before = store.load("service-catalog.v1", &scope)?.unwrap();
    if store.capabilities().persistent {
        let mut foreign = before.value.clone();
        foreign["configs"]["a"]["target"]["revision"] = json!("unavailable");
        foreign["configs"]["a"]["id"] = json!("wrong-tenant");
        assert!(
            store
                .compare_exchange("service-catalog.v1", &scope, Some(before.revision), foreign)
                .is_err()
        );
        let mut next = before.value.clone();
        let mut row = next["grants"]["a"].clone();
        row["id"] = json!("duplicate");
        next["grants"]["duplicate"] = row;
        assert!(
            store
                .compare_exchange("service-catalog.v1", &scope, Some(before.revision), next)
                .is_err()
        );
        assert_eq!(
            store.load("service-catalog.v1", &scope)?.unwrap().revision,
            before.revision
        );
    }
    assert!(d.ready("a")?);
    Ok(())
}
#[test]
fn memory_and_sqlite() -> Result<()> {
    exercise(&MemoryRunStore::default(), "demo")?;
    let path = std::env::temp_dir().join(format!(
        "service-{}-{}.db",
        std::process::id(),
        unix_time_ms()
    ));
    exercise(&SqliteStore::open(&path)?, "demo")?;
    let store = SqliteStore::open(&path)?;
    assert!(Directory::new(&store, &Workspace::default(), "demo")?.ready("b")?);
    drop(store);
    std::fs::remove_file(path).unwrap();
    Ok(())
}
#[test]
#[ignore = "requires isolated AGENT360_COMPOSITION_TEST_URL"]
fn postgres() -> Result<()> {
    let open =
        || PostgresStore::connect_local(&std::env::var("AGENT360_COMPOSITION_TEST_URL").unwrap());
    let app = format!("projection-{}", unix_time_ms());
    exercise(&open()?, &app)?;
    assert!(Directory::new(&open()?, &Workspace::default(), &app)?.ready("a")?);
    Ok(())
}

use agent360_sdk::{
    AppAdapter, AppOperation, Application, Callable, ConnectedApp, DiscoveryScope, Effect, Error,
    IncomingEvent, Invocation, ProjectSource, RunStatus, Trigger, TriggeredWorkflow,
    VerifiedCaller, WorkflowBuilder, project,
};
use serde_json::Value;
use std::sync::{Arc, Mutex};
const SRC: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "services");
struct Connect(&'static str);
impl AppAdapter for Connect {
    fn id(&self) -> &str {
        self.0
    }
    fn operations(&self) -> Vec<AppOperation> {
        vec![AppOperation::typed::<String, String>("list", &["read"])]
    }
    fn execute(&self, op: &str, v: Value, resource: &str, secret: &str) -> Result<Value> {
        assert_eq!(op, "list");
        assert_eq!(resource, "team");
        assert!(secret.starts_with("vault:"));
        Ok(v)
    }
}
fn app(id: &'static str) -> Result<ConnectedApp> {
    ConnectedApp::builder(id)
        .adapter(Connect(id))
        .operation::<String, String>("list", ["read"])
        .build()
}
#[derive(Default)]
struct Offline {
    calls: Mutex<Vec<Vec<String>>>,
    blocked: Mutex<String>,
}
impl Driver for Offline {
    fn supports(&self, d: &Definition, n: &Need, method: &str) -> bool {
        *self.blocked.lock().unwrap() != "unsupported"
            && method == "offline"
            && d.audience == n.audience
            && n.resource == "team"
    }
    fn permits(&self, _: &str, _: &Mode, n: &Need) -> bool {
        {
            let blocked = self.blocked.lock().unwrap();
            n.resource == "team" && *blocked != "restricted" && *blocked != n.target.id
        }
    }
    fn assignment_allowed(&self, _: &str, slot: &str, id: &str, _: &Assignment) -> bool {
        slot == id && id != "unapproved"
    }
    fn execute(&self, r: Request<'_>) -> Result<Value> {
        if r.leases.iter().any(|l| l.need.operation != r.operation) {
            return Err(Error("wrong operation".into()));
        }
        self.calls
            .lock()
            .unwrap()
            .push(r.leases.iter().map(|l| l.credential_ref.into()).collect());
        if *self.blocked.lock().unwrap() == "ambiguous" {
            return Err(Error("unknown remote outcome".into()));
        }
        if r.service == "mcp-server/scheduling" {
            assert!(r.leases.iter().any(
                |l| l.source == Provenance::Personal && l.need.scopes == scope("calendar.read")
            ));
            return Ok(json!(["morning"]));
        }
        Ok(r.input.clone())
    }
}
fn select() -> Result<agent360_sdk::Project> {
    let server = McpServer::builder("search")
        .endpoint_ref("search")
        .tool::<String, String>("find")
        .server_app("drive", ["read"])
        .requires_app("find", "calendar", ["read"])
        .requires_app("find", "sheets", ["read"])
        .build()?;
    project!{"schedule",SRC;
 connected_app(app("drive")?,SRC);connected_app(app("calendar")?,SRC);connected_app(app("sheets")?,SRC);
 mcp_server(server,SRC);
 workflow(WorkflowBuilder::new("inner").then(Callable::<String,String>::mcp("search","find").as_step("lookup",Effect::Reconcile)).build()?,SRC);
 workflow(WorkflowBuilder::new("outer").then(Callable::<String,String>::workflow("inner").as_step("first",Effect::Idempotent)).then(Callable::<String,String>::workflow("inner").as_step("second",Effect::Idempotent)).build()?,SRC);
 access(Access::new("workflow/inner","lookup","mcp-server/search","find","team"));
 }.build()
}
fn event(id: &str) -> IncomingEvent {
    IncomingEvent {
        trigger: "tick".into(),
        event_id: id.into(),
        target: None,
        surface: None,
        thread: None,
        conversation: None,
        payload: json!("fixture"),
    }
}
fn cron(plan: &mut Plan, driver: Arc<Offline>, d: &Directory<'_>) -> Result<()> {
    let mut p = Policy::system("bot");
    d.project(&plan.services)?;
    let route = route("tick", None);
    plan.deployment.driver = Some(driver);
    for def in plan.services.definitions.values() {
        let t = &def.target;
        p = p.root(&t.key(), &t.id);
        for id in [t.id.as_str(), "override"] {
            if id == "override" && t.id != "calendar" {
                continue;
            }
            let c = setup(t, id, Owner::System);
            let mut c = c;
            if t.kind == Kind::Server {
                c.allowed = scope("call.find")
            }
            d.configure(c.clone())?;
            let mut a = grant(&c, id, "bot");
            a.credential_ref = format!("vault:{id}");
            d.authorize(a, 1)?;
            plan.deployment.bind(&route, id, id)?;
        }
    }
    p = p.select(
        &["workflow/outer/first"],
        "connected-app/calendar",
        Choice::Slot("override".into()),
    );
    plan.routes.insert(("tick".into(), None), p);
    Ok(())
}
#[test]
fn scheduled_nested_accounts_are_path_specific() -> Result<()> {
    let project = select()?;
    let store = Arc::new(MemoryRunStore::default());
    let d = Directory::new(store.as_ref(), &Workspace::default(), "schedule")?;
    let driver = Arc::new(Offline::default());
    let config = || {
        let mut c = project.config(store.clone())?;
        c.triggers.push((
            "tick".into(),
            Trigger::Cron {
                expression: "0 0 9 * * *".into(),
            },
        ));
        c.triggered_workflows.push(TriggeredWorkflow {
            trigger: "tick".into(),
            target: None,
            workflow: "outer".into(),
            translate: Ok,
        });
        Ok::<_, Error>(c)
    };
    assert!(Application::from_config(config()?).is_err());
    let mut c = config()?;
    cron(&mut c.runtime.selected.plan, driver.clone(), &d)?;
    let app = Application::from_config(c)?;
    let report = app.services_overview(DiscoveryScope::All, true)?;
    let row = &report["routes"][0];
    assert!(!report.to_string().contains("vault:"));
    assert_eq!(row["policy"]["mode"]["system"]["principal"], "");
    let policy: Policy = serde_json::from_value(row["policy"].clone()).unwrap();
    let mut review = PolicyReview {
        workflow: "outer".into(),
        trigger: "tick".into(),
        target: None,
        revision: row["revision"].as_str().unwrap().into(),
        proposed: Some(policy.clone().select(
            &["workflow/outer/second"],
            "connected-app/calendar",
            Choice::Slot("override".into()),
        )),
    };
    assert_eq!(
        app.preview_policy(&review)?["changes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    review.proposed = Some(policy.clone().select(
        &["workflow/outer/second"],
        "connected-app/calendar",
        Choice::Slot("unapproved".into()),
    ));
    assert!(app.preview_policy(&review).is_err());
    review.proposed = Some(Policy::system("unauthorized-change"));
    assert!(app.preview_policy(&review).is_err());
    review.proposed = Some(Policy::user());
    assert!(app.preview_policy(&review).is_err());
    let m = app.service_manifest("outer")?;
    assert_eq!(m.needs.len(), 8, "{:?}", m.needs);
    let visible = ["connected-app/calendar".into()].into();
    let hidden = m.inspect(DiscoveryScope::Only(&visible));
    assert!(!hidden.to_string().contains("inner"));
    assert_eq!(hidden.as_array().unwrap().len(), 1);
    let caller = VerifiedCaller::new("scheduler")?;
    let run = app.dispatch(event("one"), &caller, None)?.run;
    assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
    assert_eq!(run.context.caller, "bot");
    assert_eq!(run.id, app.dispatch(event("one"), &caller, None)?.run.id);
    let calls = driver.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].len(), 4);
    assert!(calls[0].contains(&"vault:override".into()));
    assert!(calls[1].contains(&"vault:calendar".into()));
    drop(calls);
    assert!(
        app.dispatch(
            IncomingEvent {
                payload: json!({"subject":"bob"}),
                ..event("bad")
            },
            &caller,
            None
        )
        .is_err()
    );
    assert!(
        !app.services_overview(DiscoveryScope::Only(&visible), true)?
            .to_string()
            .contains("override")
    );
    d.revoke("override", 1)?;
    assert!(
        app.services_overview(DiscoveryScope::All, false)?
            .to_string()
            .contains("assignment unavailable")
    );
    assert!(app.dispatch(event("two"), &caller, None).is_err());
    assert_eq!(driver.calls.lock().unwrap().len(), 2);
    assert_ne!(
        app.run_workflow(
            "inner",
            "no-trigger",
            json!("direct"),
            Invocation::default()
        )?
        .status,
        RunStatus::Succeeded
    );
    Ok(())
}

#[derive(Default)]
struct PrivateAuth {
    delivered: Mutex<Vec<(String, String, String)>>,
    reject: std::sync::atomic::AtomicBool,
}
impl ConnectAdapter for PrivateAuth {
    fn deliver_private(&self, c: Challenge<'_>) -> Result<()> {
        if self.reject.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(Error("no private transport".into()));
        }
        self.delivered.lock().unwrap().push((
            c.user.into(),
            c.need.target.id.clone(),
            c.state.into(),
        ));
        Ok(())
    }
    fn exchange(&self, c: Challenge<'_>, response: &str) -> Result<VerifiedGrant> {
        if response != "verified" && response != "wrong-issuer" {
            return Err(Error("invalid grant".into()));
        }
        Ok(VerifiedGrant {
            issuer: if response == "wrong-issuer" {
                "wrong".into()
            } else {
                c.setup.issuer.clone()
            },
            audience: c.setup.audience.clone(),
            account: c.user.into(),
            config: c.setup.id.clone(),
            principal: c.user.into(),
            credential_ref: format!("vault:{}", c.need.target.id),
            scopes: c.need.scopes.clone(),
            expires: unix_time_ms() + 90000,
            state: c.state.into(),
        })
    }
}
fn interactive() -> Result<agent360_sdk::Project> {
    interactive_project(false)
}
fn interactive_review() -> Result<agent360_sdk::Project> {
    interactive_project(true)
}
fn interactive_project(review: bool) -> Result<agent360_sdk::Project> {
    use agent360_sdk::{ChatSurface, Model, ProjectAgent, builtins::REPLY, prelude::EchoProvider};
    let server = McpServer::builder("search")
        .endpoint_ref("search")
        .tool::<String, String>("find")
        .server_app("drive", ["read"])
        .requires_app("find", "calendar", ["read"])
        .build()?;
    let prompt = ProjectSource::new("src/agent360_src/agents/prompts/reader.md", "read");
    project!{"interactive",SRC;
 connected_app(app("drive")?,SRC);connected_app(app("calendar")?,SRC);mcp_server(server,SRC);
 reply(REPLY,SRC);
 model("echo",Model::new(EchoProvider,"fixture/echo"),SRC);
 surface("slack",ChatSurface::Slack,SRC);surface("web",ChatSurface::Web,SRC);
 agent(ProjectAgent::new("reader",SRC,prompt,"echo").surface("web").surface("slack").message_flow("lookup"));
 resource_workflow(move |p|WorkflowBuilder::new("lookup").then(Callable::<String,String>::mcp("search","find").as_step("retrieve",Effect::Reconcile).review_if(review,"alice")).then(p.reply()?.text("reply")).build(),SRC);
 access(Access::new("workflow/lookup","retrieve","mcp-server/search","find","team"));
 }.build()
}
fn interaction(surface: &str, id: &str) -> IncomingEvent {
    IncomingEvent {
        trigger: "user-message".into(),
        event_id: id.into(),
        target: Some("reader".into()),
        surface: Some(surface.into()),
        thread: Some(if surface == "slack" {
            json!(["T", "D", "1"]).to_string()
        } else {
            "private".into()
        }),
        conversation: None,
        payload: json!("safe"),
    }
}
type Config<S> = agent360_sdk::ApplicationConfig<'static, Arc<S>>;
fn configure_user<S: StateStore + agent360_sdk::RunStore + 'static>(
    project: &agent360_sdk::Project,
    store: Arc<S>,
    driver: Arc<Offline>,
    connect: Arc<PrivateAuth>,
    first: bool,
    share_drive: bool,
) -> Result<Config<S>> {
    let w = Workspace::default();
    let d = Directory::new(store.as_ref(), &w, "interactive")?;
    let mut c = project.config(store.clone())?;
    c.conversation_store = Some(store.clone());
    c.private_reply_policy = Some(|a, s, _, u| a == "reader" && s == "slack" && u == "alice");
    let plan = &mut c.runtime.selected.plan;
    d.project(&plan.services)?;
    let m = project.service_manifest("lookup")?;
    let mut policy = Policy::user();
    let key = route("user-message", Some("reader"));
    plan.deployment.driver = Some(driver);
    plan.deployment.connect = Some(connect);
    for n in &m.needs {
        let t = &n.target;
        let shared = t.kind == Kind::Server || share_drive && t.id == "drive";
        let mut setup = setup(t, &t.id, if shared { Owner::System } else { Owner::User });
        setup.allowed = n.scopes.clone();
        if first {
            d.configure(setup.clone())?;
        }
        if shared {
            policy = policy.share(n, &t.id)?;
            plan.deployment.bind(&key, &t.id, &t.id)?;
            if first {
                let mut a = grant(&setup, &t.id, "bot");
                a.credential_ref = format!("vault:{}", t.id);
                d.authorize(a, 1)?;
            }
        }
    }
    plan.routes
        .insert(("user-message".into(), Some("reader".into())), policy);
    Ok(c)
}
fn authorize_twice<S: StateStore + agent360_sdk::RunStore + 'static>(
    open: impl Fn() -> Result<S>,
    surface: &str,
) -> Result<()> {
    let project = interactive()?;
    assert_eq!(
        project.execution_report()?[0]["decision"],
        "policy required"
    );
    let caller = VerifiedCaller::new("alice")?;
    let driver = Arc::new(Offline::default());
    let connect = Arc::new(PrivateAuth::default());
    let start = |first| {
        Application::from_config(configure_user(
            &project,
            Arc::new(open()?),
            driver.clone(),
            connect.clone(),
            first,
            false,
        )?)
    };
    let app = start(true)?;
    if surface == "slack" {
        app.bind_surface_user(&caller, "slack", "T", "U1")?;
    }
    let event = interaction(surface, "message");
    let thread = event.thread.clone().unwrap();
    let enqueue = || app.enqueue_event(event.clone(), &caller, None);
    let first = std::thread::scope(|s| {
        let a = s.spawn(enqueue);
        let b = s.spawn(enqueue);
        let (x, y) = (a.join().unwrap(), b.join().unwrap());
        if let (Ok(l), Ok(r)) = (&x, &y) {
            assert_eq!(l.run.id, r.run.id)
        }
        x.or(y)
    })?;
    let wait = app.resume_workflow(&first.run.id)?;
    assert_eq!(app.dispatch(event.clone(), &caller, None)?.run.id, wait.id);
    assert_eq!(wait.status, RunStatus::Paused, "{:?}", wait.error);
    let actions = connect.delivered.lock().unwrap().clone();
    assert_eq!(actions.len(), 2);
    assert!(driver.calls.lock().unwrap().is_empty());
    drop(app);
    let app = start(false)?;
    let state = &actions[0].2;
    let view = app.studio_trace(&caller, &wait.id)?.1["access"].clone();
    assert_eq!(view["waiting"], true);
    assert!(view.to_string().contains("shared"));
    assert!(
        !["alice", "vault:", state]
            .iter()
            .any(|hint| view.to_string().contains(hint))
    );
    assert!(
        app.connect_callback(
            &VerifiedCaller::new("bob")?,
            surface,
            &thread,
            state,
            "verified"
        )
        .is_err()
    );
    assert!(
        app.connect_callback(&caller, surface, "other", state, "verified")
            .is_err()
    );
    assert!(
        app.connect_callback(&caller, surface, &thread, state, "verified")?
            .is_none()
    );
    assert!(
        app.connect_callback(&caller, surface, &thread, state, "verified")
            .is_err()
    );
    let send = || app.connect_callback(&caller, surface, &thread, &actions[1].2, "verified");
    let done = std::thread::scope(|s| {
        let a = s.spawn(send);
        let b = s.spawn(send);
        let (x, y) = (a.join().unwrap(), b.join().unwrap());
        assert_ne!(x.is_ok(), y.is_ok());
        x.or(y)
    })?
    .unwrap();
    assert_eq!(wait.id, done.id);
    assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
    assert!(app.recover_connections()?.is_empty());
    let duplicate = app.dispatch(event, &caller, None)?;
    assert_eq!(duplicate.run.id, done.id);
    assert_eq!(
        duplicate
            .messages
            .iter()
            .filter(|m| m.author == "reader")
            .count(),
        1
    );
    assert_eq!(driver.calls.lock().unwrap().len(), 1);
    Ok(())
}
#[test]
fn web_and_slack_resume_after_restart() -> Result<()> {
    for surface in ["web", "slack"] {
        let path =
            std::env::temp_dir().join(format!("wait-{}-{}.db", std::process::id(), unix_time_ms()));
        authorize_twice(|| SqliteStore::open(&path), surface)?;
        std::fs::remove_file(path).unwrap();
    }
    Ok(())
}
#[test]
fn shared_connection_cannot_replace_missing_personal_access() -> Result<()> {
    for block in [false, true] {
        let project = interactive()?;
        let driver = Arc::new(Offline::default());
        let connect = Arc::new(PrivateAuth::default());
        let c = configure_user(
            &project,
            Arc::new(MemoryRunStore::default()),
            driver.clone(),
            connect.clone(),
            true,
            true,
        )?;
        let app = Application::from_config(c)?;
        let caller = VerifiedCaller::new("alice")?;
        let run = app
            .dispatch(interaction("web", "first"), &caller, None)?
            .run;
        assert_eq!(run.status, RunStatus::Paused);
        let a = connect.delivered.lock().unwrap().clone();
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].1, "calendar");
        if block {
            *driver.blocked.lock().unwrap() = "drive".into()
        } else {
            app.service_directory()?.revoke("drive", 1)?
        }
        assert!(
            app.connect_callback(&caller, "web", "private", &a[0].2, "verified")
                .is_err()
        );
        assert!(driver.calls.lock().unwrap().is_empty());
        assert_eq!(connect.delivered.lock().unwrap().len(), 1);
    }
    Ok(())
}

#[test]
fn inheritance_and_provenance_are_placement_scoped() -> Result<()> {
    let host = select()?.host()?;
    let mut m = host.application().service_manifest("outer")?;
    let calendar = m
        .needs
        .iter()
        .find(|n| n.target.id == "calendar")
        .unwrap()
        .clone();
    let mut third = calendar.clone();
    third.path.insert(1, "workflow/review/reset".into());
    m.needs.push(third.clone());
    let base = Policy::system("bot")
        .root("connected-app/calendar", "a")
        .root("connected-app/drive", "drive")
        .root("connected-app/sheets", "sheets")
        .root("mcp-server/search", "server");
    let path = &calendar.path[0];
    let key = "connected-app/calendar";
    let policy = base.select(&[path], key, Choice::Slot("b".into())).select(
        &[path, "workflow/review/reset", &third.path[2]],
        key,
        Choice::Root,
    );
    let rows = policy.assignments(&m)?;
    let slots = rows
        .iter()
        .filter(|v| v.need.target.id == "calendar")
        .map(|v| v.slot.as_deref().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(slots, ["b", "a", "a"]);
    assert_eq!(rows.last().unwrap().source, Provenance::Root);
    assert!(
        rows.iter()
            .filter(|a| a.need.target.kind == Kind::Server)
            .all(|a| a.slot.as_deref() == Some("server"))
    );
    assert!(
        policy
            .clone()
            .select(&[path], key, Choice::Root)
            .assignments(&m)
            .is_err()
    );
    assert!(policy.share(&calendar, "wrong")?.assignments(&m).is_err());
    assert!(
        Policy::user()
            .select(&[path], key, Choice::Root)
            .assignments(&m)
            .is_err()
    );
    let rows = Policy::user()
        .share(&calendar, "company")?
        .assignments(&m)?;
    assert_eq!(
        rows.iter()
            .filter(|v| v.source == Provenance::Shared)
            .count(),
        1
    );
    assert_eq!(rows.last().unwrap().source, Provenance::Personal);
    Ok(())
}
#[test]
fn blocked_private_delivery_expiry_and_cancel() -> Result<()> {
    let project = interactive()?;
    let driver = Arc::new(Offline::default());
    let connect = Arc::new(PrivateAuth::default());
    let store = Arc::new(MemoryRunStore::default());
    let c = configure_user(
        &project,
        store.clone(),
        driver.clone(),
        connect.clone(),
        true,
        true,
    )?;
    let app = Application::from_config(c)?;
    let caller = VerifiedCaller::new("alice")?;
    connect
        .reject
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let first = app
        .dispatch(interaction("web", "private"), &caller, None)?
        .run;
    assert_eq!(first.status, RunStatus::Paused);
    assert!(connect.delivered.lock().unwrap().is_empty());
    connect
        .reject
        .store(false, std::sync::atomic::Ordering::SeqCst);
    app.resume_workflow(&first.id)?;
    let previous = connect.delivered.lock().unwrap()[0].2.clone();
    let scope = format!(
        "{}:connect",
        json!(["service-run.v1", app.application_key()])
    );
    let (key, saved) = store.list(&scope)?.pop().unwrap();
    assert!(!saved.value.to_string().contains(&previous));
    let mut expired = saved.value;
    expired["expires"] = json!(0);
    store.compare_exchange(&scope, &key, Some(saved.revision), expired)?;
    assert!(
        app.connect_callback(&caller, "web", "private", &previous, "verified")
            .is_err()
    );
    app.resume_workflow(&first.id)?;
    let state = connect.delivered.lock().unwrap()[1].2.clone();
    app.cancel_run(&first.id, &caller)?;
    assert!(
        app.connect_callback(&caller, "web", "private", &state, "verified")
            .is_err()
    );
    assert!(driver.calls.lock().unwrap().is_empty());
    Ok(())
}

#[test]
#[ignore = "requires dedicated PostgreSQL schema"]
fn postgres_wait_restart() -> Result<()> {
    authorize_twice(
        || PostgresStore::connect_local(&std::env::var("AGENT360_CONNECTION_TEST_URL").unwrap()),
        "slack",
    )
}

#[test]
fn callback_denial_and_config_drift() -> Result<()> {
    for issue in [
        "issuer",
        "authorization",
        "revision",
        "scope",
        "ambiguous",
        "personal-selection",
    ] {
        let project = interactive()?;
        let driver = Arc::new(Offline::default());
        let connect = Arc::new(PrivateAuth::default());
        let store = Arc::new(MemoryRunStore::default());
        let c = configure_user(
            &project,
            store.clone(),
            driver.clone(),
            connect.clone(),
            true,
            true,
        )?;
        let mut config = setup(
            &c.runtime
                .selected
                .plan
                .services
                .get("connected-app/calendar")?
                .target,
            "calendar",
            Owner::User,
        );
        let app = Application::from_config(c)?;
        let caller = VerifiedCaller::new("alice")?;
        let d = app.service_directory()?;
        if issue == "ambiguous" {
            for id in ["one", "two"] {
                let mut g = grant(&config, id, "alice");
                g.account = id.into();
                d.authorize(g, 1)?;
            }
            assert!(
                app.dispatch(interaction("web", "msg"), &caller, None)
                    .is_err()
            );
            continue;
        }
        if issue == "personal-selection" {
            let mut msg = interaction("web", "msg");
            msg.payload = json!({"nested":{"as_user":"other"}});
            assert!(app.dispatch(msg, &caller, None).is_err());
            continue;
        }
        let wait = app.dispatch(interaction("web", "msg"), &caller, None)?.run;
        let state = connect.delivered.lock().unwrap()[0].2.clone();
        if issue == "revision" {
            config.revision = 2;
            d.configure(config)?;
        }
        if issue == "scope" {
            *driver.blocked.lock().unwrap() = "drive".into()
        }
        let response = match issue {
            "issuer" => "wrong-issuer",
            "authorization" => "denied",
            _ => "verified",
        };
        assert!(
            app.connect_callback(&caller, "web", "private", &state, response)
                .is_err()
        );
        assert_eq!(app.graph_run(&wait.id)?.status, RunStatus::Paused);
        assert!(driver.calls.lock().unwrap().is_empty());
    }
    Ok(())
}

#[test]
fn skill_and_manifest_validation() -> Result<()> {
    use agent360_sdk::{Project, isolation::Skill};
    let access = Access::new(
        "workflow/lookup",
        "use",
        "mcp-server/search",
        "find",
        "team",
    );
    let permission = access.capability();
    let build = |wrong: bool, forged: bool| {
        let skill = Skill {
            version: "v2".into(),
            instructions: "Find an eligible appointment".into(),
            resources: [("guide".into(), "text".into())].into(),
            capabilities: scope(if forged { "write" } else { &permission }),
        };
        let pin = skill.digest()?;
        Project::builder("custom", SRC)
            .connected_app(app("drive")?, SRC)
            .mcp_server(
                McpServer::builder("search")
                    .endpoint_ref("custom")
                    .tool::<String, String>("find")
                    .server_app("drive", ["read"])
                    .build()?,
                SRC,
            )
            .skill("schedule", skill, SRC)
            .workflow(
                WorkflowBuilder::new("lookup")
                    .then(
                        Callable::<String, String>::mcp("search", "find")
                            .as_step("use", Effect::Pure),
                    )
                    .build()?,
                SRC,
            )
            .access(
                access
                    .clone()
                    .skill("schedule", if wrong { "wrong" } else { &pin })
                    .conditional(),
            )
            .build()
    };
    assert!(build(true, false).is_err());
    assert!(build(false, true).is_err());
    let m = build(false, false)?.service_manifest("lookup")?;
    assert_eq!(m.needs.len(), 2);
    assert!(
        m.needs
            .iter()
            .all(|n| n.reasons.contains(&"skill/schedule".to_owned()) && n.conditional)
    );
    assert_eq!(
        Manifest::default().diff(&m)["added"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    Ok(())
}
#[derive(serde::Deserialize, serde::Serialize, agent360_sdk::JsonSchema)]
struct Ask {
    text: String,
}
#[test]
fn skill_in_agent_is_pinned_and_replayed_only_after_private_connect() -> Result<()> {
    use agent360_sdk::{
        ChatSurface, Model, ProjectAgent, builtins::REPLY, isolation::Skill, prelude::EchoProvider,
    };
    let server = McpServer::builder("search")
        .endpoint_ref("search")
        .tool::<String, String>("find")
        .server_app("drive", ["read"])
        .requires_app("find", "calendar", ["read"])
        .build()?;
    let prompt = ProjectSource::new("src/agent360_src/agents/prompts/reader.md", "read");
    let skill = Skill {
        version: "1".into(),
        instructions: "Read only".into(),
        capabilities: scope("mcp-server/search:find"),
        resources: [
            ("notes".into(), "team only".into()),
            ("private".into(), "restricted".into()),
        ]
        .into(),
    };
    let pin = skill.digest()?;
    let project=project!{"interactive",SRC;
 connected_app(app("drive")?,SRC);connected_app(app("calendar")?,SRC);mcp_server(server,SRC);
 skill("help",skill,SRC);
 reply(REPLY,SRC);
 model("echo",Model::new(EchoProvider,"fixture/echo"),SRC);
 surface("web",ChatSurface::Web,SRC);
 agent(ProjectAgent::new("reader",SRC,prompt,"echo").surface("web").message_flow("lookup"));
 agent(ProjectAgent::new("expert",SRC,prompt,"echo").tool("echo"));
 execution("sdk-local",Some("expert"),Policy::user());
 tool(Callable::<String,String>::mcp("search","find").map(|input:Ask|Ok(input.text),Ok).as_tool("echo","Read the team index"),SRC);
 resource_workflow(|p|WorkflowBuilder::new("lookup").then(Callable::<String,String>::agent("expert").as_step("ask",Effect::Reconcile)).then(p.reply()?.text("reply")).build(),SRC);
 workflow(WorkflowBuilder::new("direct").then(Callable::<String,String>::mcp("search","find").as_step("find",Effect::Pure)).build()?,SRC);
 access(Access::new("tool/echo","echo","mcp-server/search","find","team").skill("help",&pin).file("notes"));
 access(Access::new("workflow/direct","find","mcp-server/search","find","team").skill("help",&pin));
 }.build()?;
    let m = project.service_manifest("lookup")?;
    assert_eq!(m.needs.len(), 3, "{:?}", m.needs);
    assert!(
        m.needs
            .iter()
            .all(|n| n.conditional && n.reasons.contains(&"agent/expert".into()))
    );
    assert!(!project.service_manifest("direct")?.needs[0].conditional);
    let driver = Arc::new(Offline::default());
    let connect = Arc::new(PrivateAuth::default());
    let c = configure_user(
        &project,
        Arc::new(MemoryRunStore::default()),
        driver.clone(),
        connect.clone(),
        true,
        true,
    )?;
    let app = Application::from_config(c)?;
    let caller = VerifiedCaller::new("alice")?;
    let run = app.dispatch(interaction("web", "ask"), &caller, None)?.run;
    assert_eq!(run.status, RunStatus::Paused, "{:?}", run.error);
    assert!(driver.calls.lock().unwrap().is_empty());
    let actions = connect.delivered.lock().unwrap().clone();
    assert_eq!(actions.len(), 1);
    let mut ctx = run.context.clone();
    ctx.placement_path = m.needs[0].path.clone();
    use agent360_sdk::StepHost;
    assert!(app.read_skill(&ctx, "help", None).is_err());
    let done = app
        .connect_callback(&caller, "web", "private", &actions[0].2, "verified")?
        .unwrap();
    assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
    assert_eq!(driver.calls.lock().unwrap().len(), 1);
    assert_eq!(app.read_skill(&ctx, "help", Some("notes"))?, "team only");
    assert!(app.read_skill(&ctx, "help", Some("private")).is_err());
    app.service_directory()?.revoke("drive", 1)?;
    assert!(app.read_skill(&ctx, "help", None).is_err());
    Ok(())
}
// The same definition under a personal Slack trigger and a scheduled service.
// The test adapters record only fixture references. No network transport exists.
type DeliveryLog = Arc<Mutex<Vec<(String, String, String)>>>;
struct DigestApp(&'static str, DeliveryLog);
impl AppAdapter for DigestApp {
    fn id(&self) -> &str {
        self.0
    }
    fn operations(&self) -> Vec<AppOperation> {
        vec![AppOperation::typed::<String, String>("deliver", &["read"])]
    }
    fn execute(&self, op: &str, v: Value, resource: &str, secret: &str) -> Result<Value> {
        assert_eq!(op, "deliver");
        assert_eq!(resource, "team");
        for recipient in v.as_str().unwrap().split(',') {
            self.1
                .lock()
                .unwrap()
                .push((self.0.into(), recipient.into(), secret.into()));
        }
        Ok(v)
    }
}
#[test]
fn subscribers_are_data_never_principals() -> Result<()> {
    use agent360_core::telemetry as t;
    #[derive(Default)]
    struct Capture(Mutex<Vec<t::Signal>>);
    impl t::TelemetrySink for Capture {
        fn record(&self, signal: t::Signal) {
            if matches!(
                signal.operation,
                t::TOOL | t::STEP | t::DELIVERY | t::WORKFLOW | t::DISPATCH
            ) {
                self.0.lock().unwrap().push(signal)
            }
        }
    }
    let capture = Arc::new(Capture::default());
    assert!(t::install(capture.clone()).is_ok());

    use agent360_sdk::{ChatSurface, Model, ProjectAgent, prelude::EchoProvider};
    let calls = DeliveryLog::default();
    let build = |name| {
        ConnectedApp::builder(name)
            .adapter(DigestApp(name, calls.clone()))
            .operation::<String, String>("deliver", ["read"])
            .build()
    };
    let project=project!{"digest",SRC;
 connected_app(build("directory")?,SRC);
 connected_app(build("mail")?,SRC);
 connected_app(app("calendar")?,SRC);
 mcp_server(McpServer::builder("search").endpoint_ref("search").tool::<String,String>("find").requires_app("find","calendar",["read"]).build()?,SRC);
 model("echo",Model::new(EchoProvider,"fixture/echo"),SRC);
 surface("slack",ChatSurface::Slack,SRC);
 agent(ProjectAgent::new("reader",SRC,ProjectSource::new("src/agent360_src/agents/prompts/reader.md","read"),"echo").surface("slack").message_flow("agenda"));
 workflow(WorkflowBuilder::new("agenda")
 .then(Callable::<String,String>::app("directory","deliver").as_step("subscribers",Effect::Reconcile))
 .then(Callable::<String,String>::mcp("search","find").as_step("lookup",Effect::Reconcile))
 .then(Callable::<String,String>::app("mail","deliver").as_step("send",Effect::Reconcile)).build()?,SRC);
 access(Access::new("workflow/agenda","subscribers","connected-app/directory","deliver","team"));
 access(Access::new("workflow/agenda","lookup","mcp-server/search","find","team"));
 access(Access::new("workflow/agenda","send","connected-app/mail","deliver","team"));
 execution("user-message",Some("reader"),Policy::user());
 }.build()?;
    let store = Arc::new(MemoryRunStore::default());
    let d = Directory::new(store.as_ref(), &Workspace::default(), "digest")?;
    let mut c = project.config(store.clone())?;
    c.conversation_store = Some(store.clone());
    c.triggers.push((
        "tick".into(),
        Trigger::Cron {
            expression: "0 0 9 * * *".into(),
        },
    ));
    c.triggered_workflows.push(TriggeredWorkflow {
        trigger: "tick".into(),
        target: None,
        workflow: "agenda".into(),
        translate: Ok,
    });
    let driver = Arc::new(Offline::default());
    let plan = &mut c.runtime.selected.plan;
    plan.deployment.driver = Some(driver.clone());
    d.project(&plan.services)?;
    let mut system = Policy::system("bot");
    for n in project.service_manifest("agenda")?.needs {
        for owner in [Owner::System, Owner::User] {
            let personal = owner == Owner::User;
            let id = format!(
                "{}-{}",
                if personal { "user" } else { "system" },
                n.target.id
            );
            let mut config = setup(&n.target, &id, owner);
            config.allowed = n.scopes.clone();
            d.configure(config.clone())?;
            let mut g = grant(&config, &id, if personal { "alice" } else { "bot" });
            g.credential_ref = format!("vault:{id}");
            d.authorize(g, 1)?;
            if !personal {
                plan.deployment.bind(&route("tick", None), &id, &id)?;
                system = system.root(&n.target.key(), &id);
            }
        }
    }
    plan.routes.insert(("tick".into(), None), system);
    let app = Application::from_config(c)?;
    let scheduler = VerifiedCaller::new("timer")?;
    let user = VerifiedCaller::new("alice")?;
    app.bind_surface_user(&user, "slack", "T", "U1")?;
    let e = IncomingEvent {
        payload: json!("one,two"),
        ..event("daily")
    };
    let run = app.dispatch(e.clone(), &scheduler, None)?.run;
    assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
    assert_eq!(run.context.caller, "bot");
    assert_eq!(app.dispatch(e, &scheduler, None)?.run.id, run.id);
    let reply = app
        .dispatch(interaction("slack", "personal"), &user, None)?
        .run;
    assert_eq!(run.workflow, reply.workflow);
    assert_eq!(reply.status, RunStatus::Succeeded, "{:?}", reply.error);
    assert_eq!(reply.context.caller, "alice");
    for executed in [&run, &reply] {
        let trace = app.run_trace_context(&executed.id).unwrap();
        let captured = capture.0.lock().unwrap();
        let spans = captured
            .iter()
            .filter(|s| s.context.trace_id == trace.trace_id)
            .collect::<Vec<_>>();
        for target in [
            "app.directory.deliver",
            "mcp.search.find",
            "app.mail.deliver",
        ] {
            let span = spans
                .iter()
                .find(|s| s.activity.as_ref().and_then(|a| a.target.as_deref()) == Some(target))
                .expect("registered integration target");
            assert_eq!(span.outcome, t::SUCCESS);
            assert!(span.duration_seconds >= 0.0);
            assert!(spans.iter().any(|p| p.operation == t::STEP
                && Some(&p.context.span_id) == span.parent_span_id.as_ref()));
            assert!(!serde_json::to_string(span).unwrap().contains("vault:"));
        }
    }
    let performed = calls.lock().unwrap();
    assert_eq!(performed.len(), 6);
    for (i, (app, to, credential)) in performed.iter().enumerate() {
        assert_eq!(
            *credential,
            format!("vault:{}-{app}", if i < 4 { "system" } else { "user" })
        );
        if i < 4 {
            assert!(matches!(to.as_str(), "one" | "two"))
        }
    }
    let transport = driver.calls.lock().unwrap();
    assert_eq!(
        transport[0],
        ["vault:system-calendar", "vault:system-search"]
    );
    assert_eq!(transport[1], ["vault:user-calendar", "vault:user-search"]);
    Ok(())
}
#[test]
fn conditional_manifest_rejects_unbounded_edges_and_drift() -> Result<()> {
    let p = select()?;
    let c = p.config(Arc::new(MemoryRunStore::default()))?;
    let mut plan = c.runtime.selected.plan;
    let inventory = p.host()?.application().composition_inventory()?;
    let m = plan.compile(&inventory, "outer")?;
    assert_eq!(m.revision, plan.compile(&inventory, "outer")?.revision);
    let mut cycle = inventory.clone();
    let mut back = cycle
        .uses
        .iter()
        .find(|e| e.owner.key == "workflow/outer")
        .unwrap()
        .clone();
    back.target = back.owner.clone();
    cycle.uses.push(back.clone());
    assert!(plan.compile(&cycle, "outer").is_err());
    let mut wide = inventory.clone();
    let edge = wide
        .uses
        .iter()
        .find(|e| e.owner.key == "workflow/outer")
        .unwrap()
        .clone();
    wide.uses.extend(std::iter::repeat_n(edge, 4097));
    assert!(plan.compile(&wide, "outer").is_err());
    for wrong in ["*", "missing", "find/other"] {
        plan.access[0].operation = wrong.into();
        assert!(plan.compile(&inventory, "outer").is_err());
    }
    let def = plan.services.get("mcp-server/search")?;
    let mut need = m
        .needs
        .iter()
        .find(|n| n.target.kind == Kind::Server)
        .unwrap()
        .clone();
    need.audience = "different".into();
    assert!(!Offline::default().supports(def, &need, "offline"));
    let app = m.needs.iter().find(|n| n.target.id == "drive").unwrap();
    assert_eq!(app.scopes, scope("read"));
    Ok(())
}

struct ExchangeRace {
    auth: Arc<PrivateAuth>,
    during: Box<dyn Fn() + Send + Sync>,
}
impl ConnectAdapter for ExchangeRace {
    fn deliver_private(&self, c: Challenge<'_>) -> Result<()> {
        self.auth.deliver_private(c)
    }
    fn exchange(&self, c: Challenge<'_>, response: &str) -> Result<VerifiedGrant> {
        let g = self.auth.exchange(c, response)?;
        (self.during)();
        Ok(g)
    }
}
#[test]
fn revoke_during_exchange_never_releases_the_effect() -> Result<()> {
    for permission in [true, false] {
        let p = interactive()?;
        let driver = Arc::new(Offline::default());
        let auth = Arc::new(PrivateAuth::default());
        let store = Arc::new(MemoryRunStore::default());
        let mut config =
            configure_user(&p, store.clone(), driver.clone(), auth.clone(), true, true)?;
        let policy = driver.clone();
        let backend = store.clone();
        config.runtime.selected.plan.deployment.connect = Some(Arc::new(ExchangeRace {
            auth: auth.clone(),
            during: Box::new(move || {
                if permission {
                    *policy.blocked.lock().unwrap() = "calendar".into()
                } else {
                    Directory::new(backend.as_ref(), &Workspace::default(), "interactive")
                        .unwrap()
                        .revoke("drive", 1)
                        .unwrap();
                }
            }),
        }));
        let app = Application::from_config(config)?;
        let caller = VerifiedCaller::new("alice")?;
        let wait = app.dispatch(interaction("web", "race"), &caller, None)?.run;
        let state = auth.delivered.lock().unwrap()[0].2.clone();
        assert!(
            app.connect_callback(&caller, "web", "private", &state, "verified")
                .is_err()
        );
        assert_eq!(app.graph_run(&wait.id)?.status, RunStatus::Paused);
        assert!(driver.calls.lock().unwrap().is_empty());
        assert_eq!(auth.delivered.lock().unwrap().len(), 1);
        let directory = store.list("service-catalog.v1")?;
        assert_eq!(directory[0].1.value["grants"].as_object().unwrap().len(), 2);
    }
    Ok(())
}

#[test]
fn recover_after_exchange_reuses_pin_and_checks_cache_before_return() -> Result<()> {
    let project = interactive()?;
    let store = Arc::new(MemoryRunStore::default());
    let driver = Arc::new(Offline::default());
    let connect = Arc::new(PrivateAuth::default());
    let start = |first| {
        configure_user(
            &project,
            store.clone(),
            driver.clone(),
            connect.clone(),
            first,
            true,
        )
    };
    let config = start(true)?;
    let target = config
        .runtime
        .selected
        .plan
        .services
        .get("connected-app/calendar")?
        .target
        .clone();
    let app = Application::from_config(config)?;
    let user = VerifiedCaller::new("alice")?;
    let wait = app
        .dispatch(interaction("web", "recovery"), &user, None)?
        .run;
    let scope = format!(
        "{}:connect",
        json!(["service-run.v1", app.application_key()])
    );
    let (id, row) = store.list(&scope)?.pop().unwrap();
    let mut claiming = row.value;
    claiming["status"] = json!("claiming");
    store.compare_exchange(&scope, &id, Some(row.revision), claiming)?;
    let setup = setup(&target, "calendar", Owner::User);
    let mut renewed = grant(&setup, "personal", "alice");
    app.service_directory()?.authorize(renewed.clone(), 1)?;
    drop(app);
    // Simulate a process exit between committing the user's connection and resuming.
    let app = Application::from_config(start(false)?)?;
    let done = app.recover_connections()?;
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].id, wait.id);
    assert_eq!(done[0].status, RunStatus::Succeeded);
    assert!(app.recover_connections()?.is_empty());
    let mut ctx = done[0].context.clone();
    let d = app.service_directory()?;
    ctx.placement_path.push("workflow/lookup/retrieve".into());
    ctx.step_id = "main/0:retrieve".into();
    let operation = app.mcp_server("search")?.operation("find")?;
    use agent360_sdk::StepHost;
    let read = |ctx: &Invocation, value| app.call(&operation, value, ctx);
    renewed.version = 2;
    renewed.credential_ref = "vault:rotated".into();
    d.authorize(renewed, 1)?;
    read(&ctx, json!("safe"))?;
    let count = driver.calls.lock().unwrap().len();
    assert_eq!(count, 1);
    let mut sibling = ctx.clone();
    sibling.placement_path[0] = "workflow/lookup/other".into();
    assert!(read(&sibling, json!("safe")).is_err());
    assert!(read(&ctx, json!({"nested":[{"connection_id":"drive"}]})).is_err());
    *driver.blocked.lock().unwrap() = "drive".into();
    assert!(read(&ctx, json!("safe")).is_err());
    assert_eq!(driver.calls.lock().unwrap().len(), count);
    Ok(())
}
#[test]
fn service_grants_do_not_cross_an_approval_or_a_copied_use() -> Result<()> {
    for deny in [false, true] {
        let p = interactive_review()?;
        let auth = Arc::new(PrivateAuth::default());
        let driver = Arc::new(Offline::default());
        let store = Arc::new(MemoryRunStore::default());
        let make =
            |first| configure_user(&p, store.clone(), driver.clone(), auth.clone(), first, true);
        let c = make(true)?;
        let calendar = setup(
            &c.runtime
                .selected
                .plan
                .services
                .get("connected-app/calendar")?
                .target,
            "calendar",
            Owner::User,
        );
        let mut user = grant(&calendar, "mine", "alice");
        let app = Application::from_config(c)?;
        app.service_directory()?.authorize(user.clone(), 1)?;
        let caller = VerifiedCaller::new("alice")?;
        let waiting = app
            .dispatch(interaction("web", "approve"), &caller, None)?
            .run;
        assert_eq!(waiting.status, RunStatus::WaitingForApproval);
        assert!(driver.calls.lock().unwrap().is_empty());
        drop(app);
        let c = make(false)?;
        let app = Application::from_config(c)?;
        if deny {
            *driver.blocked.lock().unwrap() = "drive".into()
        } else {
            user.version = 2;
            user.credential_ref = "vault:rotated".into();
            app.service_directory()?.authorize(user, 1)?;
        }
        app.decide(&waiting.id, "main/0:retrieve", &caller, true)?;
        let resumed = app.resume_workflow(&waiting.id);
        if deny {
            assert!(!resumed.is_ok_and(|r| r.status == RunStatus::Succeeded));
            assert!(driver.calls.lock().unwrap().is_empty());
        } else {
            let run = resumed?;
            assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
            assert_eq!(
                driver.calls.lock().unwrap()[0],
                ["vault:rotated", "vault:drive", "vault:search"]
            );
            assert_eq!(run.context.caller, "alice");
        }
        assert!(auth.delivered.lock().unwrap().is_empty());
    }
    Ok(())
}
struct Calendar;
impl AppAdapter for Calendar {
    fn id(&self) -> &str {
        "calendar"
    }
    fn operations(&self) -> Vec<AppOperation> {
        vec![AppOperation::typed::<String, Vec<String>>(
            "list",
            &["calendar.read"],
        )]
    }
    fn execute(&self, _: &str, _: Value, _: &str, _: &str) -> Result<Value> {
        panic!("server must not call the direct adapter")
    }
}
#[test]
fn opt_in_preset_after_company_lookup_never_borrows_a_shared_grant() -> Result<()> {
    use agent360_sdk::{ChatSurface, Model, ProjectAgent, builtins, prelude::EchoProvider};
    let project=project!{"interactive",SRC;
 app_adapter(Calendar);
 connected_app(builtins::calendar("calendar")?,SRC);
 mcp_server(builtins::scheduling("scheduling")?,SRC);
 connected_app(app("drive")?,SRC);
 mcp_server(McpServer::builder("search").endpoint_ref("search").tool::<String,String>("find").requires_app("find","drive",["read"]).build()?,SRC);
 reply(builtins::REPLY,SRC);
 model("echo",Model::new(EchoProvider,"fixture/echo"),SRC);
 surface("web",ChatSurface::Web,SRC);
 agent(ProjectAgent::new("reader",SRC,ProjectSource::new("src/agent360_src/agents/prompts/reader.md","read"),"echo").surface("web").message_flow("lookup"));
 resource_workflow(|p|WorkflowBuilder::new("lookup")
 .then(Callable::<String,String>::mcp("search","find").as_step("company",Effect::Reconcile))
 .then(Callable::<String,Vec<String>>::mcp("scheduling","availability").map(Ok,|slots|Ok(slots.join(","))).as_step("slots",Effect::Reconcile))
 .then(p.reply()?.text("reply")).build(),SRC);
 access(Access::new("workflow/lookup","company","mcp-server/search","find","team"));
 access(Access::new("workflow/lookup","slots","mcp-server/scheduling","availability","team").conditional());
 }.build()?;
    let m = project.service_manifest("lookup")?;
    assert_eq!(m.needs.len(), 4);
    let event = interaction("web", "approved");
    for failure in ["none", "unverified", "ambiguous", "restricted"] {
        let driver = Arc::new(Offline::default());
        let auth = Arc::new(PrivateAuth::default());
        let store = Arc::new(MemoryRunStore::default());
        let c = configure_user(
            &project,
            store.clone(),
            driver.clone(),
            auth.clone(),
            true,
            true,
        )?;
        if failure == "unverified" {
            *driver.blocked.lock().unwrap() = "unsupported".into();
            assert!(Application::from_config(c).is_err());
            continue;
        }
        let app = Application::from_config(c)?;
        let user = VerifiedCaller::new("alice")?;
        if failure != "none" {
            *driver.blocked.lock().unwrap() = failure.into();
        }
        let outcome = app.dispatch(event.clone(), &user, None);
        if failure == "restricted" {
            assert!(outcome.is_err());
            assert!(driver.calls.lock().unwrap().is_empty());
            continue;
        }
        let run = outcome?.run;
        if failure == "ambiguous" {
            assert_ne!(run.status, RunStatus::Succeeded);
            let _ = app.resume_workflow(&run.id);
            assert_eq!(driver.calls.lock().unwrap().len(), 1);
            continue;
        }
        assert_eq!(run.status, RunStatus::Paused, "{:?}", run.error);
        let actions = auth.delivered.lock().unwrap().clone();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].1, "calendar");
        assert_eq!(
            *driver.calls.lock().unwrap(),
            vec![vec!["vault:drive", "vault:search"]]
        );
        let view = app.services_overview(DiscoveryScope::All, true)?;
        assert_eq!(view["services"].as_array().unwrap().len(), 4);
        assert!(!view.to_string().contains("alice"));
        let done = app
            .connect_callback(&user, "web", "private", &actions[0].2, "verified")?
            .unwrap();
        assert_eq!(done.id, run.id);
        assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
        assert_eq!(app.dispatch(event.clone(), &user, None)?.run.id, done.id);
        let calls = driver.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1], ["vault:calendar", "vault:scheduling"]);
        let scope = format!(
            "{}:operations",
            json!(["service-run.v1", app.application_key()])
        );
        let receipts = store.list(&scope)?;
        assert_eq!(receipts.len(), 2);
        for (_, r) in receipts {
            assert_eq!(r.value["completed"], true);
            let audit = r.value["audit"].to_string();
            assert!(
                !["vault:", "alice", "safe"]
                    .iter()
                    .any(|s| audit.contains(s))
            );
        }
    }
    Ok(())
}

#[test]
fn connected_program_rechecks_branch_after_review() -> Result<()> {
    use agent360_sdk::{
        ChatSurface, CodeMode, Model, ModelProvider, ModelRequest, ModelResponse, ModelResult,
        ProjectAgent, Role, ToolAnswer, ToolPolicy, builtins::REPLY,
    };
    struct Program;
    impl ModelProvider for Program {
        fn complete(&self, r: &ModelRequest) -> ModelResult<ModelResponse> {
            if r.messages.last().unwrap().role == Role::Tool {
                return Ok(ModelResponse::text(&r.model, "done"));
            }
            Ok(ModelResponse::tool_call(
                &r.model,
                "batch",
                "execute",
                json!({"code":r#"const a = await tools.lookup({"text":"first"});const b = a ? await tools.lookup({"text":"second"}) : null;return [a,b];"#}),
            ))
        }
    }
    let server = McpServer::builder("search")
        .endpoint_ref("search")
        .tool::<String, String>("find")
        .server_app("drive", ["read"])
        .requires_app("find", "calendar", ["read"])
        .build()?;
    let prompt = ProjectSource::new("src/agent360_src/agents/prompts/reader.md", "read");
    let project=project!{"interactive",SRC;
        connected_app(app("drive")?,SRC);connected_app(app("calendar")?,SRC);mcp_server(server,SRC);
        reply(REPLY,SRC);step(agent360_sdk::builtins::CALL_AGENT);
        model("echo",Model::new(Program,"fixture/program"),SRC);
        surface("web",ChatSurface::Web,SRC);
        agent(ProjectAgent::new("reader",SRC,prompt,"echo").surface("web").message_flow("lookup"));
        agent(ProjectAgent::new("expert",SRC,prompt,"echo").tool("lookup").tool("execute").max_model_calls(2)
            .tool_policy(ToolPolicy::default().ask_caller_when(|r| r.call.name=="lookup" && r.call.arguments["text"]=="second")));
        execution("sdk-local",Some("expert"),Policy::user());
        tool(Callable::<String,String>::mcp("search","find").map(|input:Ask|Ok(input.text),|s|Ok(!s.is_empty())).as_tool("lookup","Read the index"),SRC);
        tool(CodeMode::new("execute",["lookup"],2)?.registration(),SRC);
        resource_workflow(|p|WorkflowBuilder::new("lookup").then(p.call_agent::<String,String>("expert")?).then(p.reply()?.text("reply")).build(),SRC);
        access(Access::new("tool/lookup","lookup","mcp-server/search","find","team"));
    }.build()?;
    for revoke in [true, false] {
        let path = std::env::temp_dir().join(format!(
            "connected-{}-{}-{revoke}.sqlite",
            std::process::id(),
            unix_time_ms()
        ));
        let driver = Arc::new(Offline::default());
        let connect = Arc::new(PrivateAuth::default());
        let open = |first| {
            Application::from_config(configure_user(
                &project,
                Arc::new(SqliteStore::open(&path)?),
                driver.clone(),
                connect.clone(),
                first,
                true,
            )?)
        };
        let caller = VerifiedCaller::new("alice")?;
        let run = open(true)?
            .dispatch(interaction("web", "ask"), &caller, None)?
            .run;
        assert_eq!(run.status, RunStatus::Paused, "{:?}", run.error);
        assert!(driver.calls.lock().unwrap().is_empty());
        let token = connect.delivered.lock().unwrap()[0].2.clone();
        let waiting = open(false)?
            .connect_callback(&caller, "web", "private", &token, "verified")?
            .unwrap();
        assert_eq!(
            waiting.status,
            RunStatus::WaitingForInput,
            "{:?}",
            waiting.error
        );
        assert_eq!(driver.calls.lock().unwrap().len(), 1);
        let q = open(false)?.tool_questions(&run.id, &caller)?.remove(0);
        assert!(q.approval);
        assert_eq!(q.arguments["text"], "second");
        let worker = open(false)?;
        if revoke {
            worker.service_directory()?.revoke("drive", 1)?;
        }
        let result = worker.answer_tool(
            &run.id,
            &caller,
            ToolAnswer {
                id: q.id,
                value: json!(true),
                reason: None,
            },
        );
        if revoke {
            assert!(!result.is_ok_and(|r| r.status == RunStatus::Succeeded));
            assert_eq!(driver.calls.lock().unwrap().len(), 1);
        } else {
            let done = result?;
            assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
            assert_eq!(driver.calls.lock().unwrap().len(), 2);
        }
        drop(worker);
        std::fs::remove_file(path).unwrap();
    }
    Ok(())
}
