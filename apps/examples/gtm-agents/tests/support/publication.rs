//! Offline release controller. All repository, identity and builder responses are fixtures.
use super::*;
use agent360_sdk::{
    CatalogStore, Draft, GitReleases, PostgresStore, SqliteStore, Workspace, git,
    releases::{Action, Environment, ReleaseHost, Reviewed, publication::*},
    sources::ObjectId,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering::SeqCst},
};

struct Control {
    target: Target,
    index: git::Verified,
    tree: ObjectId,
    head: ObjectId,
    offline: AtomicBool,
    incompatible: AtomicBool,
    hidden: AtomicBool,
    deny: AtomicBool,
    database: Option<Arc<PostgresStore>>,
}
impl Control {
    fn new(index: git::Verified, workspace: &Workspace) -> Self {
        let build = &index.candidate().build;
        Self {
            target: Target {
                workspace: workspace.clone(),
                application: APPLICATION_KEY.into(),
                installation: "installation".into(),
                repository: build.repository.clone(),
                root: build.root.clone(),
                branch: "main".into(),
                checks: ["tests".into()].into(),
                builder: "offline".into(),
            },
            head: ObjectId(build.commit.clone()),
            tree: ObjectId("f".repeat(40)),
            index,
            offline: false.into(),
            incompatible: false.into(),
            hidden: false.into(),
            deny: false.into(),
            database: None,
        }
    }
}
impl ReleaseHost for Control {
    fn publisher(&self) -> Option<&dyn Publisher> {
        Some(self)
    }
    fn allowed(&self, w: &Workspace, app: &str, a: Action) -> bool {
        *w == self.target.workspace
            && app == APPLICATION_KEY
            && (!self.deny.load(SeqCst) || matches!(a, Action::Audit | Action::Read))
    }
    fn catalog(&self, w: &Workspace, r: &git::Reference) -> Result<git::Verified> {
        if w != &self.target.workspace {
            return Err(git::drift());
        }
        if let Some(db) = &self.database {
            return db.read_git(&w.scope(APPLICATION_KEY)?, r);
        }
        if self.index.candidate().reference()? != *r {
            return Err(git::drift());
        }
        Ok(self.index.clone())
    }
    fn verify(&self, w: &Workspace, r: &git::Reference, configuration: &str) -> Result<()> {
        if w != &self.target.workspace
            || configuration.len() != 64
            || self.index.candidate().reference()? != *r
        {
            return Err(git::drift());
        }
        Ok(())
    }
}
impl Publisher for Control {
    fn actor(&self) -> &str {
        "operator"
    }
    fn target(&self) -> Result<Target> {
        Ok(self.target.clone())
    }
    fn integration(&self, commit: &str) -> Result<Integration> {
        if self.offline.load(SeqCst) {
            return Err(git::drift());
        }
        Ok(Integration {
            target: self.target.clone(),
            integrated: ObjectId(commit.into()),
            tree: self.tree.clone(),
            protected: true,
            authors: ["developer".into()].into(),
            reviewer: "reviewer".into(),
            approved_head: self.head.clone(),
            approved_tree: self.tree.clone(),
            approval_current: true,
            passed: [("tests".into(), ObjectId(commit.into()))].into(),
        })
    }
    fn receipt(&self, _: &git::Reference) -> Result<BuildReceipt> {
        let release = self.index.candidate().reference()?;
        Ok(BuildReceipt {
            builder: "offline".into(),
            job: "fixture".into(),
            toolchain: std::env::var("FIXTURE_TOOLCHAIN").unwrap_or_else(|_| "test".into()),
            checkout: git::Evidence::parse(&format!("{}:000", release.build.commit)),
            release,
            tree: self.tree.clone(),
            locked: true,
            isolated: true,
            tested: true,
            catalog_checked: true,
        })
    }
    fn artifact(&self, _: &git::Reference) -> Result<Box<dyn Read>> {
        Ok(Box::new(
            std::fs::File::open(std::env::current_exe().unwrap()).unwrap(),
        ))
    }
    fn ready(&self, r: &git::Reference, configuration: &str) -> Result<Readiness> {
        let current = Readiness::fingerprint(r, configuration)?;
        let replica = if self.incompatible.load(SeqCst) {
            "other".into()
        } else {
            current.clone()
        };
        Ok(Readiness {
            replicas: [("primary".into(), current), ("secondary".into(), replica)].into(),
            resources: if self.hidden.load(SeqCst) {
                BTreeMap::new()
            } else {
                Readiness::required(&self.index)?
            },
        })
    }
    fn legacy_owners(&self) -> Result<BTreeMap<String, BTreeSet<String>>> {
        Ok(if self.database.is_some() {
            [("agent/gtm".into(), ["old.rs".into()].into())].into()
        } else {
            BTreeMap::new()
        })
    }
    fn inspect(&self, _: &str, actor: Option<&str>) -> bool {
        actor.is_none() || !self.hidden.load(SeqCst)
    }
}
fn discard(c: Comparison) -> Resolution {
    assert_eq!(c.hidden, 0);
    Resolution {
        revision: c.revision,
        discard: c.differences.into_iter().map(|d| d.id).collect(),
    }
}
fn prepare(
    w: &Workspace,
    commit: String,
) -> Result<(git::Verified, agent360_sdk::releases::Prepared)> {
    let app = Application::from_config_in(configuration(Default::default(), false)?, w.clone())?;
    let b = git::Build {
        application: APPLICATION_KEY.into(),
        repository: "org/mono".into(),
        root: "apps/examples/gtm-agents".into(),
        commit,
        artifact: git::executable_digest()?,
    };
    let c = app.git_candidate(b)?;
    let r = c.reference()?;
    let evidence = git::Evidence::parse(&format!("{}:000", r.build.commit));
    let worker = app.prepare_release(&r, evidence)?;
    Ok((c.verify(&r)?, worker))
}

#[test]
fn competing_publishers_and_guarded_recovery() -> Result<()> {
    let db = MemoryRunStore::default();
    let mut settings = None;
    for (tenant, environment) in [
        ("one", "stage"),
        ("one", "production"),
        ("two", "production"),
    ] {
        let w = Workspace {
            tenant: tenant.into(),
            environment: environment.into(),
            ..Workspace::default()
        };
        let (index, worker) = prepare(&w, "a".repeat(40))?;
        let r = index.candidate().reference()?;
        assert_eq!(settings.get_or_insert(r.settings.clone()), &r.settings);
        let host = Control::new(index, &w);
        let env = Environment::project(&db, &w, APPLICATION_KEY, &host)?;
        let resolution = discard(env.compare_migration(&r)?);
        assert!(env.activate(None, &worker).is_err());
        host.incompatible.store(true, SeqCst);
        assert!(
            env.publish(None, &worker, Some(resolution.clone()))
                .is_err()
        );
        assert!(env.active()?.is_none());
        host.incompatible.store(false, SeqCst);
        let first = env.publish(None, &worker, Some(resolution))?;
        host.offline.store(true, SeqCst);
        assert!(env.publish(Some(1), &worker, None).is_err());
        assert_eq!(env.active()?, Some(first.clone()));
        host.offline.store(false, SeqCst);
        std::thread::scope(|s| {
            let run = || {
                Environment::project(&db, &w, APPLICATION_KEY, &host)?.publish(
                    Some(1),
                    &worker,
                    None,
                )
            };
            let other = s.spawn(run);
            assert_ne!(run().is_ok(), other.join().unwrap().is_ok());
        });
        let second = env.active()?.unwrap();
        assert_eq!(second.activation.generation, 2);
        host.incompatible.store(true, SeqCst);
        assert!(env.rollback(2, &first).is_err());
        assert_eq!(env.active()?, Some(second));
        host.incompatible.store(false, SeqCst);
        env.rollback(2, &first)?;
        let audit = env.decisions()?;
        assert!(audit.iter().all(|d| d.actor == "operator"));
        assert_eq!(audit.iter().filter(|d| d.failure.is_none()).count(), 3);
        assert_eq!(audit.iter().filter(|d| d.failure.is_some()).count(), 4);
        assert!(
            Environment::project(&db, &Workspace::default(), APPLICATION_KEY, &host)?
                .active()
                .is_err()
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires disposable AGENT360_TEST_POSTGRES"]
fn publication_cutover() -> Result<()> {
    let url = std::env::var("AGENT360_TEST_POSTGRES").unwrap();
    let db = Arc::new(PostgresStore::connect_local(&url)?);
    let w = Workspace {
        project: agent360_sdk::sources::nonce().unwrap(),
        ..Workspace::default()
    };
    let scope = w.scope(APPLICATION_KEY)?;
    let (index, worker) = prepare(&w, "b".repeat(40))?;
    let r = index.candidate().reference()?;
    db.index_git(&scope, &index)?;
    let mut host = Control::new(index, &w);
    host.database = Some(db.clone());
    let host = Arc::new(host);
    let env = Environment::project(db.as_ref(), &w, APPLICATION_KEY, host.as_ref())?;
    let legacy = || {
        let mut cfg = configuration(Default::default(), false)?;
        cfg.store = db.clone();
        Application::from_config_in(cfg, w.clone())
    };
    let old = legacy()?;
    let before = old.run_workflow(
        "demo-follow-up",
        "before-cutover",
        json!("Synthetic"),
        Invocation::default(),
    )?;
    assert_eq!(before.status, RunStatus::Succeeded);
    let original = db.snapshot(&scope, None)?.unwrap();
    let prompt = Draft {
        id: "old".into(),
        base: original.generation,
        key: "prompt/gtm".into(),
        config: json!({"text":"legacy override"}),
        actor: "operator".into(),
    };
    db.save_draft(&scope, &prompt)?;
    let stale = discard(env.compare_migration(&r)?);
    let prior = db.publish(&scope, &prompt, "operator")?;
    assert!(env.publish(None, &worker, Some(stale)).is_err());
    assert!(!db.git_authority(&scope)?);
    let pending = Draft {
        id: "new".into(),
        base: prior.generation,
        config: json!({"text":"draft override"}),
        ..prompt.clone()
    };
    db.save_draft(&scope, &pending)?;
    host.hidden.store(true, SeqCst);
    let limited = env.compare_migration(&r)?;
    assert_eq!(limited.hidden, 1);
    assert!(
        !serde_json::to_string(&limited)
            .unwrap()
            .contains("draft override")
    );
    host.hidden.store(false, SeqCst);
    let comparison = env.compare_migration(&r)?;
    let diff = comparison
        .differences
        .iter()
        .find(|d| d.origin == "draft/new")
        .unwrap();
    assert_eq!(comparison.export(&diff.id)?.existing, pending.config);
    assert!(
        comparison
            .differences
            .iter()
            .any(|d| d.origin == "ownership")
    );
    let mut plan = discard(comparison);
    let id = plan.discard.pop_first().unwrap();
    assert!(env.publish(None, &worker, Some(plan.clone())).is_err());
    plan.discard.insert(id);
    let active = env.publish(None, &worker, Some(plan))?;
    let restarted = PostgresStore::connect_local(&url)?;
    assert!(restarted.git_authority(&scope)?);
    assert!(restarted.publish(&scope, &pending, "operator").is_err());
    assert!(
        restarted
            .reconcile(&scope, "old", &original.components)
            .is_err()
    );
    assert!(
        restarted
            .restore_agent(
                &scope,
                prior.generation,
                "gtm",
                original.generation,
                "operator"
            )
            .is_err()
    );
    assert!(legacy().is_err());
    assert!(old.release_ready().is_err());
    assert_eq!(restarted.draft(&scope, "new")?, pending);
    assert_eq!(restarted.snapshot(&scope, None)?, Some(prior));
    host.offline.store(true, SeqCst);
    assert_eq!(env.active()?, Some(active.clone()));
    let mut cfg = configuration(Default::default(), false)?;
    cfg.store = db.clone();
    cfg.runtime.git_releases = Some(GitReleases {
        active: active.activation,
        history: Default::default(),
        candidate: None,
    });
    cfg.runtime.release_host = Some(host.clone());
    let served = Application::from_config_in(cfg, w.clone())?;
    served.release_ready()?;
    assert_eq!(
        served.snapshot(None)?.components.keys().collect::<Vec<_>>(),
        old.definitions().keys().collect::<Vec<_>>()
    );
    assert_eq!(served.reviewed_values("prompt/gtm")?["drift"], false);
    assert_ne!(
        served.reviewed_values("prompt/gtm")?["active"]["config"],
        prompt.config
    );
    let after = served.run_workflow(
        "demo-follow-up",
        "after-cutover",
        json!("Synthetic"),
        Invocation::default(),
    )?;
    assert_eq!(before.output, after.output);
    assert_eq!(served.graph_run("before-cutover")?.output, before.output);
    assert_eq!(restarted.read_git(&scope, &r)?.candidate().reference()?, r);
    Ok(())
}

/// Driven by scripts/check-reviewed-publication.py in three independent builds.
/// SQLite persists the routing ledger and runs across real process replacement.
#[test]
#[ignore = "requires isolated clean reviewed checkouts"]
fn publication_worker() -> Result<()> {
    let var = |key: &str| std::env::var(key).unwrap();
    let phase = var("FIXTURE_PHASE");
    let w = Workspace::default();
    let commit = var("FIXTURE_COMMIT");
    let (index, worker) = prepare(&w, commit.clone())?;
    let r = index.candidate().reference()?;
    git::Evidence::parse(env!("AGENT360_GIT_EVIDENCE")).require_clean(&r.build)?;
    assert_eq!(r.build.artifact, var("FIXTURE_ARTIFACT"));
    let mut controller = Control::new(index, &w);
    controller.head = ObjectId(var("FIXTURE_APPROVED_HEAD"));
    controller.tree = ObjectId(var("FIXTURE_TREE"));
    let host = Arc::new(controller);
    let db = Arc::new(SqliteStore::open(PathBuf::from(var("FIXTURE_DATABASE")))?);
    let env = Environment::project(db.as_ref(), &w, APPLICATION_KEY, host.as_ref())?;
    let launch = |record: &Reviewed| {
        let mut cfg = configuration(Default::default(), false)?;
        cfg.store = db.clone();
        cfg.runtime.git_releases = Some(GitReleases {
            active: record.activation.clone(),
            history: BTreeMap::new(),
            candidate: None,
        });
        cfg.runtime.release_host = Some(host.clone());
        Application::from_config_in(cfg, w.clone())
    };
    let ctx = || Invocation {
        caller: DEMO_OWNER.into(),
        ..Default::default()
    };
    let caller = VerifiedCaller::new(DEMO_OWNER)?;
    let record = match phase.as_str() {
        "original" => env.publish(None, &worker, Some(discard(env.compare_migration(&r)?)))?,
        "integrated" => {
            let old = env.active()?.unwrap();
            assert_eq!(old.activation.generation, 1);
            let next = env.publish(Some(1), &worker, None)?;
            let app = launch(&next)?;
            assert!(app.resume_workflow("queued").is_err());
            assert!(app.resume_workflow("pending").is_err());
            next
        }
        "rollback" => {
            let old = env.route("pending")?;
            let app = launch(&old)?;
            assert!(app.release_ready().is_err());
            host.deny.store(true, SeqCst);
            assert!(app.resume_workflow("queued").is_err());
            host.deny.store(false, SeqCst);
            app.decide("pending", "main/1:approve-discount", &caller, true)?;
            for id in ["pending", "queued"] {
                let resumed = app.resume_workflow(id)?;
                assert_eq!(resumed.status, RunStatus::Succeeded);
                assert_eq!(resumed.context.release_pin.unwrap().settings, r.settings);
            }
            assert_eq!(
                app.graph_run("gtm-integrated")?
                    .context
                    .release_pin
                    .unwrap()
                    .generation,
                2
            );
            env.rollback(2, &old)?
        }
        "developer" => env.publish(Some(3), &worker, None)?,
        _ => return Err(git::drift()),
    };
    let app = launch(&record)?;
    host.offline.store(true, SeqCst);
    app.release_ready()?;
    if phase == "original" {
        app.enqueue_workflow(GTM_FLOW, "queued", json!("Hello"), ctx())?;
        assert_eq!(
            app.run_workflow("discount-review", "pending", json!({"percent":15}), ctx())?
                .status,
            RunStatus::WaitingForApproval
        );
    }
    let updated = matches!(phase.as_str(), "integrated" | "developer");
    let limit = if updated { 8 } else { 4 };
    let active = app.reviewed_values("agent/gtm")?;
    assert_eq!(active["active"]["config"]["max_model_calls"], limit);
    let prompt = app.reviewed_values("prompt/gtm")?;
    let text = prompt["active"]["config"]["text"].as_str().unwrap();
    assert_eq!(text.contains("Reviewed fixture"), updated);
    assert_eq!(text.contains("Developer fixture"), phase == "developer");
    let run = app.run_workflow(GTM_FLOW, &format!("gtm-{phase}"), json!("Hello"), ctx())?;
    assert_eq!(run.status, RunStatus::Succeeded);
    let pin = run.context.release_pin.unwrap();
    assert_eq!(pin.evidence.commit, Some(commit));
    assert_eq!(pin.settings, r.settings);
    assert_eq!(pin.artifact, r.build.artifact);
    assert_eq!(pin.configuration, record.configuration);
    let draft = app.run_workflow(
        "demo-follow-up",
        &format!("draft-{phase}"),
        json!("Fixture"),
        ctx(),
    )?;
    assert_eq!(
        draft
            .output
            .unwrap()
            .as_str()
            .unwrap()
            .contains("Reviewed draft"),
        updated
    );
    let discount = app.run_workflow(
        "discount-review",
        &format!("route-{phase}"),
        json!({"percent":7}),
        ctx(),
    )?;
    assert_eq!(
        discount.status,
        if updated {
            RunStatus::WaitingForApproval
        } else {
            RunStatus::Succeeded
        }
    );
    let catalog = host.index.candidate();
    assert_eq!(
        catalog
            .components
            .keys()
            .filter(|s| s.starts_with("agent/"))
            .count(),
        2
    );
    assert_eq!(
        catalog
            .components
            .keys()
            .filter(|s| s.starts_with("workflow/"))
            .count(),
        8
    );
    assert_eq!(
        catalog
            .components
            .keys()
            .filter(|s| s.starts_with("tool/"))
            .count(),
        1
    );
    assert_eq!(
        app.source_manifest()?
            .unwrap()
            .entries
            .keys()
            .collect::<Vec<_>>(),
        catalog.components.keys().collect::<Vec<_>>()
    );
    println!(
        "verified {phase} generation {} calls {limit}",
        pin.generation
    );
    Ok(())
}

#[test]
fn publication_rejects_unowned_host_workflow() -> Result<()> {
    let mut cfg = configuration(Default::default(), false)?;
    let mut graph = cfg
        .workflows
        .iter()
        .find(|(key, _)| key == "discount-review")
        .unwrap()
        .1
        .clone();
    graph.id = "undeclared".into();
    cfg.workflows.push((graph.id.clone(), graph));
    assert!(Application::from_config(cfg).is_err());
    Ok(())
}

struct Operator(Arc<Control>, agent360_sdk::releases::Prepared);
impl StudioController for Operator {
    fn candidate(&self, _: &Workspace, _: &str, _: &VerifiedCaller) -> Result<Destination> {
        Ok(self.1.destination(self.0.clone()))
    }
}
#[test]
fn studio_confirmation_is_caller_bound_and_single_generation() -> Result<()> {
    let w = Workspace::default();
    let (index, worker) = prepare(&w, "d".repeat(40))?;
    let host = Arc::new(Control::new(index, &w));
    let mut cfg = configuration(Default::default(), false)?;
    cfg.runtime.studio_controller = Some(Arc::new(Operator(host.clone(), worker)));
    let app = Application::from_config(cfg)?;
    assert!(
        app.deployment(&VerifiedCaller::new("foreign")?, None)
            .is_err()
    );
    let actor = VerifiedCaller::new("operator")?;
    let plan = app.deployment(&actor, None)?;
    let confirm =
        || Some(serde_json::from_value(json!({"ticket":plan["ticket"],"discard":[]})).unwrap());
    host.offline.store(true, SeqCst);
    assert!(app.deployment(&actor, confirm()).is_err());
    host.offline.store(false, SeqCst);
    assert_eq!(app.deployment(&actor, confirm())?["generation"], 1);
    assert!(app.deployment(&actor, confirm()).is_err());
    Ok(())
}
/// Run with enabled declarations and offline project-scoped resource bindings.
#[test]
fn reporting_publication_preserves_receipts() -> Result<()> {
    use agent360_sdk::StateStore;
    use workflows::lead_qualification_report::{ID, Resources};
    let db = Arc::new(MemoryRunStore::default());
    let w = Workspace::default();
    let open = |provision| {
        let services = StorageServices::shared(db.clone(), false);
        let resource = Resources::offline_for_publication(&services, provision)?;
        let project = crate::agent360_src::project::declare_bound(
            &Models::Fixture,
            false,
            true,
            Some(resource),
        )?;
        let mut cfg = project.config(db.clone())?;
        cfg.runtime.project_sources = Some(project.source_index()?);
        Ok::<_, agent360_sdk::Error>(cfg)
    };
    assert!(open(false).is_err());
    assert!(db.list("project-schema-v1")?.is_empty());
    let app = Application::from_config(open(true)?)?;
    let candidate = app.git_candidate(git::Build {
        application: APPLICATION_KEY.into(),
        repository: "org/mono".into(),
        root: "apps/examples/gtm-agents".into(),
        commit: "c".repeat(40),
        artifact: git::executable_digest()?,
    })?;
    let r = candidate.reference()?;
    let index = candidate.verify(&r)?;
    assert_eq!(Readiness::required(&index)?.len(), 4);
    let worker =
        app.prepare_release(&r, git::Evidence::parse(&format!("{}:000", r.build.commit)))?;
    let host = Arc::new(Control::new(index, &w));
    let env = Environment::project(db.as_ref(), &w, APPLICATION_KEY, host.as_ref())?;
    let resolution = discard(env.compare_migration(&r)?);
    host.hidden.store(true, SeqCst);
    assert!(
        env.publish(None, &worker, Some(resolution.clone()))
            .is_err()
    );
    assert!(env.active()?.is_none());
    host.hidden.store(false, SeqCst);
    let first = env.publish(None, &worker, Some(resolution))?;
    let launch = |release: &Reviewed| {
        let mut cfg = open(false)?;
        cfg.runtime.release_host = Some(host.clone());
        cfg.runtime.git_releases = Some(GitReleases {
            active: release.activation.clone(),
            history: Default::default(),
            candidate: None,
        });
        Application::from_config(cfg)
    };
    let first_app = launch(&first)?;
    let actor = VerifiedCaller::new(DEMO_OWNER)?;
    let ctx = Invocation {
        caller: DEMO_OWNER.into(),
        user_id: Some(first_app.ensure_user(&actor)?.user_id),
        ..Default::default()
    };
    let input = json!({"operation_id":"receipt","lead":{"company":"Synthetic","seats":40,"monthly_budget_usd":1500}});
    let run = first_app.run_workflow(ID, "report", input.clone(), ctx.clone())?;
    assert_eq!(run.status, RunStatus::Succeeded);
    let saved = || {
        [
            "project-data-v1",
            "project-artifacts-v1",
            "project-schema-v1",
        ]
        .map(|k| {
            db.list(k)
                .unwrap()
                .into_iter()
                .map(|(id, row)| (id, row.value))
                .collect::<BTreeMap<_, _>>()
        })
    };
    let before = saved();
    assert!(before.iter().all(|entries| entries.len() == 1));
    let next = env.publish(Some(1), &worker, None)?;
    host.hidden.store(true, SeqCst);
    assert!(env.rollback(2, &first).is_err());
    assert_eq!(env.active()?, Some(next));
    host.hidden.store(false, SeqCst);
    let restored = launch(&env.rollback(2, &first)?)?;
    assert_eq!(
        restored.run_workflow(ID, "retry", input, ctx)?.output,
        run.output
    );
    assert_eq!(saved(), before);
    Ok(())
}
