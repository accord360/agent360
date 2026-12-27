use super::*;
use agent360_sdk::{
    GitReleases, LocalSource, Workspace, git,
    releases::{Action, Environment, ReleaseHost, Reviewed},
};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

fn source() -> LocalSource {
    LocalSource {
        repository: "org/mono".into(),
        root: "apps/examples/gtm-agents".into(),
        evidence: git::Evidence::parse(&format!("{}:010", "a".repeat(40))),
    }
}

#[test]
fn release_local_admission() -> Result<()> {
    let store = Arc::new(MemoryRunStore::default());
    let open = |timeout| {
        let mut cfg = configuration(store.clone(), false)?;
        cfg.runtime.linked_sources = true;
        cfg.runtime.local_source = Some(source());
        cfg.runtime.run_timeout_ms = Some(timeout);
        Application::from_config(cfg)
    };
    let app = open(60000)?;
    let pin = app.serving_release().unwrap();
    let legacy = Application::from_config(configuration(store.clone(), false)?)?;
    let actor = VerifiedCaller::new(DEMO_OWNER)?;
    legacy.run_workflow(
        HR_FLOW,
        "legacy",
        json!("Hello"),
        Invocation {
            caller: DEMO_OWNER.into(),
            ..Default::default()
        },
    )?;
    assert_eq!(
        app.inspect_document("legacy", &actor)?["execution"]["status"],
        "unknown"
    );
    assert!(app.resume_workflow("legacy").is_err());
    let foreign = Application::from_config_in(
        configuration(store.clone(), false)?,
        Workspace {
            tenant: "foreign".into(),
            ..Default::default()
        },
    )?;
    assert!(foreign.inspect_document("legacy", &actor).is_err());
    assert_eq!(pin.artifact, git::executable_digest()?);
    assert_eq!(pin.evidence, source().evidence);
    assert!(!pin.reviewed);
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    let incoming = |chat: bool| agent360_sdk::IncomingEvent {
        trigger: if chat { USER_MESSAGE } else { GTM_WEBHOOK }.into(),
        event_id: "evt".into(),
        target: chat.then(|| GTM.into()),
        surface: chat.then(|| WEB.into()),
        thread: chat.then(|| "test".into()),
        conversation: None,
        payload: json!("Hello"),
    };
    let queue = app.enqueue_workflow(HR_FLOW, "queue", json!("Test"), Invocation::default())?;
    let scheduled = app.tick(9 * 3600)?;
    assert_eq!(scheduled.len(), 1);
    for r in [
        app.dispatch(incoming(true), &caller, None)?.run,
        app.dispatch(incoming(false), &caller, None)?.run,
        scheduled.into_iter().next().unwrap().run,
        queue,
        app.resume_workflow("queue")?,
    ] {
        assert_eq!(r.context.release_pin.as_ref(), Some(pin));
        assert_eq!(
            app.graph_run(&r.id)?.context.release_pin.as_ref(),
            Some(pin)
        );
    }
    let changed = open(61000)?;
    assert_ne!(
        pin.configuration,
        changed.serving_release().unwrap().configuration
    );
    assert!(changed.resume_workflow("queue").is_err());
    assert!(changed.dispatch(incoming(true), &caller, None).is_err());
    Ok(())
}

struct Gate {
    indexes: Vec<git::Verified>,
    revoked: AtomicBool,
    offline: AtomicBool,
    incompatible: AtomicBool,
    hidden: AtomicBool,
}
impl ReleaseHost for Gate {
    fn allowed(&self, _: &Workspace, _: &str, action: Action) -> bool {
        !self.revoked.load(SeqCst) || matches!(action, Action::Read | Action::Audit)
    }
    fn catalog(&self, _: &Workspace, reference: &git::Reference) -> Result<git::Verified> {
        self.indexes
            .iter()
            .find(|i| i.candidate().reference().ok().as_ref() == Some(reference))
            .cloned()
            .ok_or_else(git::drift)
    }
    fn verify(&self, _: &Workspace, _: &git::Reference, configuration: &str) -> Result<()> {
        if configuration.len() != 64 || self.offline.load(SeqCst) || self.incompatible.load(SeqCst)
        {
            return Err(git::drift());
        }
        Ok(())
    }
    fn source(&self, caller: &str, _: git::Read<'_>) -> bool {
        caller == DEMO_OWNER && !self.hidden.load(SeqCst)
    }
}
fn revision(store: Arc<MemoryRunStore>, first: bool, binding: &str) -> Result<LaunchConfig> {
    let mut cfg = configuration(store, first)?;
    cfg.runtime.binding_revision = Some(binding.into());
    if !first {
        let index = cfg.runtime.project_sources.as_mut().unwrap();
        let old = index.components["step-definition/generate-response"][0].clone();
        let moved = "src/agent360_src/steps/moved.rs";
        // This build moves only the shared implementation. Other SDK
        // selections and reviewed routing remain at the composition root.
        index.components.insert(
            "step-definition/generate-response".into(),
            vec![moved.into()],
        );
        let hash = index.digests[&old].clone();
        index.digests.insert(moved.into(), hash);
        let map = git::digest(index)?;
        index.digests.insert("studio.bindings.json".into(), map);
    }
    Ok(cfg)
}
fn candidate(first: bool) -> Result<git::Verified> {
    let app = Application::from_config(revision(Default::default(), first, "fixture")?)?;
    let c = app.git_candidate(git::Build {
        application: APPLICATION_KEY.into(),
        repository: source().repository,
        root: source().root,
        commit: if first { "a" } else { "b" }.repeat(40),
        artifact: git::executable_digest()?,
    })?;
    let reference = c.reference()?;
    c.verify(&reference)
}
fn gate() -> Result<Arc<Gate>> {
    Ok(Arc::new(Gate {
        indexes: vec![candidate(true)?, candidate(false)?],
        revoked: false.into(),
        offline: false.into(),
        incompatible: false.into(),
        hidden: false.into(),
    }))
}
fn prepare(
    g: &Gate,
    w: &Workspace,
    first: bool,
    binding: &str,
) -> Result<agent360_sdk::releases::Prepared> {
    let app =
        Application::from_config_in(revision(Default::default(), first, binding)?, w.clone())?;
    let r = g.indexes[usize::from(!first)].candidate().reference()?;
    assert!(app.prepare_release(&r, source().evidence).is_err());
    app.prepare_release(&r, git::Evidence::parse(&format!("{}:000", r.build.commit)))
}

#[test]
fn release_rollout_recovery_and_audited_rollback() -> Result<()> {
    let g = gate()?;
    let store = Arc::new(MemoryRunStore::default());
    let w = Workspace::default();
    let env = Environment::project(store.as_ref(), &w, APPLICATION_KEY, g.as_ref())?;
    let binding = "private-binding-version";
    let a = prepare(&g, &w, true, binding)?;
    let b = prepare(&g, &w, false, binding)?;
    let launch = |record: &Reviewed, secret: &str| {
        let mut cfg = revision(
            store.clone(),
            record.activation.release.build.commit.starts_with('a'),
            secret,
        )?;
        cfg.runtime.git_releases = Some(GitReleases {
            active: record.activation.clone(),
            history: Default::default(),
            candidate: None,
        });
        cfg.runtime.release_host = Some(g.clone());
        Application::from_config_in(cfg, w.clone())
    };
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    let ctx = || Invocation {
        caller: DEMO_OWNER.into(),
        ..Default::default()
    };
    let one = env.activate(None, &a)?;
    let first = launch(&one, binding)?;
    first.release_ready()?;
    let input = json!("Qualify Synthetic: 30 seats and USD 1200 monthly budget.");
    let waiting = first.run_workflow(GTM_FLOW, "pending", input.clone(), ctx())?;
    assert_eq!(waiting.status, RunStatus::WaitingForApproval);
    let hr = first.run_workflow(HR_FLOW, "hr", json!("Hello"), ctx())?;
    assert_eq!(hr.context.release_pin, waiting.context.release_pin);
    let queued = first.enqueue_workflow(HR_FLOW, "queued", json!("Hello"), ctx())?;
    let old_pin = waiting.context.release_pin.clone().unwrap();
    drop(first);
    g.offline.store(true, SeqCst);
    assert!(env.activate(Some(1), &b).is_err());
    assert_eq!(env.active()?, Some(one.clone()));
    g.offline.store(false, SeqCst);
    let two = env.activate(Some(1), &b)?;
    let second = launch(&two, binding)?;
    let wrong = launch(&two, "different-binding")?;
    assert!(wrong.release_ready().is_err());
    assert_eq!(
        wrong.studio_trace(&caller, "pending")?.1["execution"]["active"]["worker"],
        "blocked"
    );
    assert!(
        wrong
            .run_workflow(GTM_FLOW, "mismatch", input.clone(), ctx())
            .is_err()
    );
    assert!(env.route("mismatch").is_err());
    assert!(second.resume_workflow("pending").is_err());
    let step = "main/1:generate-response";
    assert!(second.decide("pending", step, &caller, true).is_err());
    let new = second.run_workflow(GTM_FLOW, "fresh", input.clone(), ctx())?;
    assert_eq!(new.status, RunStatus::Succeeded);
    assert_ne!(new.context.release_pin, waiting.context.release_pin);
    let old = second.inspect_document("pending", &caller)?["execution"].clone();
    let current = second.studio_trace(&caller, "fresh")?.1["execution"].clone();
    let hr = second.studio_trace(&caller, "hr")?.1["execution"].clone();
    assert_eq!(old["execution_id"], old_pin.execution_id("pending")?);
    // No workflow or source registration survives in this inspection-only host.
    let mut retired = ApplicationConfig::new(store.clone());
    retired.runtime.application = APPLICATION_KEY.into();
    let retired = Application::from_config(retired)?;
    assert!(retired.workflow(GTM_FLOW).is_err());
    assert_eq!(
        retired.inspect_document("pending", &caller)?["execution"]["graph"],
        old["graph"]
    );
    assert!(retired.resume_workflow("pending").is_err());
    let shared = "step-definition/generate-response";
    let node = &old["graph"]["nodes"]["generate-response"];
    assert!(node["targets"]["agent/gtm"].is_string(), "{node}");
    assert_eq!(node["targets"][shared], g.indexes[0].revision(shared)?);
    assert_ne!(
        hr["graph"]["nodes"]["generate-response"]["placement"],
        node["placement"]
    );
    assert!(hr["graph"]["nodes"]["generate-response"]["targets"]["agent/hr"].is_string());
    assert!(
        old["sources"][shared][0]
            .as_str()
            .unwrap()
            .ends_with("project.rs")
    );
    assert!(
        current["sources"][shared][0]
            .as_str()
            .unwrap()
            .ends_with("moved.rs")
    );
    assert_ne!(old["recorded"]["release_id"], old["active"]["release_id"]);
    g.hidden.store(true, SeqCst);
    let hidden = second.studio_trace(&caller, "pending")?.1["execution"].clone();
    assert_eq!(hidden["graph"], old["graph"]);
    assert!(hidden["sources"].is_null());
    assert!(!hidden.to_string().contains("Synthetic"));
    assert!(
        second
            .inspect_document("pending", &VerifiedCaller::new("unrelated")?)
            .is_err()
    );
    g.hidden.store(false, SeqCst);
    let retained = launch(&env.route("pending")?, binding)?;
    assert!(retained.release_ready().is_err());
    assert!(
        retained
            .enqueue_workflow(HR_FLOW, "new", json!("Hello"), ctx())
            .is_err()
    );
    for flag in [&g.revoked, &g.offline, &g.incompatible] {
        flag.store(true, SeqCst);
        assert!(retained.decide("pending", step, &caller, true).is_err());
        assert!(env.rollback(2, &one).is_err());
        assert!(env.route("pending").is_err());
        assert_eq!(env.active()?, Some(two.clone()));
        flag.store(false, SeqCst);
    }
    let mut foreign = one.clone();
    foreign.activation.workspace.tenant = "foreign".into();
    assert!(env.rollback(2, &foreign).is_err());
    retained.decide("pending", step, &caller, true)?;
    let resumed = retained.resume_workflow("pending")?;
    assert_eq!(resumed.status, RunStatus::Succeeded);
    assert_eq!(resumed.context.release_pin, Some(old_pin.clone()));
    assert_eq!(resumed.output, new.output);
    let three = env.rollback(2, &one)?;
    assert_eq!(three.restored_from, Some(1));
    assert_eq!(three.activation.predecessor, Some(2));
    assert_eq!(three.activation.release, one.activation.release);
    assert_eq!(env.history()?.len(), 3);
    let rolled = launch(&three, binding)?;
    assert_eq!(
        rolled.graph_run("fresh")?.context.release_pin,
        new.context.release_pin
    );
    assert_eq!(
        retained.resume_workflow("queued")?.context.release_pin,
        queued.context.release_pin
    );
    let archived = rolled.studio_trace(&caller, "pending")?.1["execution"].clone();
    assert_eq!(archived["graph"]["nodes"]["generate-response"], *node);
    assert_eq!(archived["recorded"], old["recorded"]);
    let again = rolled.run_workflow(GTM_FLOW, "again", input, ctx())?;
    assert_eq!(again.status, RunStatus::WaitingForApproval);
    rolled.decide("again", step, &caller, true)?;
    assert_eq!(rolled.resume_workflow("again")?.output, resumed.output);
    assert_ne!(
        again.context.release_pin.unwrap().release_id,
        old_pin.release_id
    );
    let encoded = serde_json::to_string(&env.history()?).unwrap();
    assert!(!encoded.contains(binding) && !encoded.contains("Synthetic"));
    Ok(())
}

#[test]
fn release_concurrent_environments() -> Result<()> {
    let g = gate()?;
    let store = MemoryRunStore::default();
    let w = Workspace::default();
    let stage = Workspace {
        environment: "stage".into(),
        ..w.clone()
    };
    let prod = Environment::project(&store, &w, APPLICATION_KEY, g.as_ref())?;
    let promote = |w: &Workspace, p: &agent360_sdk::releases::Prepared| {
        Environment::project(&store, w, APPLICATION_KEY, g.as_ref())?.activate(None, p)
    };
    let a = prepare(&g, &w, true, "prod-v1")?;
    let b = prepare(&g, &stage, true, "stage-v1")?;
    assert!(prod.activate(None, &b).is_err());
    std::thread::scope(|s| {
        let one = s.spawn(|| promote(&w, &a));
        let two = s.spawn(|| promote(&w, &a));
        let stage = s.spawn(|| promote(&stage, &b));
        assert_ne!(one.join().unwrap().is_ok(), two.join().unwrap().is_ok());
        let staging = stage.join().unwrap().unwrap();
        let production = prod.active().unwrap().unwrap();
        assert_ne!(staging.configuration, production.configuration);
        assert_eq!(staging.activation.release, production.activation.release);
    });
    Ok(())
}
