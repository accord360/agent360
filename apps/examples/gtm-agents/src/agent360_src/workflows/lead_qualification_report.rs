//! Opt-in qualification report. Only an explicit root workflow can record a report.
use crate::{
    agent360_src::settings::constants::{APPLICATION_KEY, DEMO_OWNER, QUALIFY_LEAD},
    agent360_src::{
        tables::{
            lead_qualifications::{self, Assessment},
            leads::{self, Lead},
        },
        tools::qualify_lead::LeadInput,
        workspaces::lead_reports,
    },
};
use agent360_sdk::{
    ComponentCall, Effect, Error, Graph, Invocation, ProjectBindings, Result, SandboxHandle,
    StepContext, WorkflowBuilder, authoring::scoped_step,
};
use agent360_sdk::{
    StorageServices, Workspace,
    isolation::Sandbox,
    project::{DataAction, ProjectData, SchemaReview, TablePair},
    unix_time_ms,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(crate) const ID: &str = "lead-qualification-report";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    operation_id: String,
    lead: LeadInput,
}

enum Renderer {
    Isolated(Sandbox),
    #[cfg(test)]
    Fixture,
}
pub(crate) struct Resources {
    data: ProjectData,
    renderer: Renderer,
    application: String,
    provision: bool,
    #[cfg(test)]
    probe: Arc<std::sync::OnceLock<Arc<Reports>>>,
}
impl Resources {
    #[cfg(test)]
    pub(crate) fn offline_for_publication(
        services: &StorageServices,
        provision: bool,
    ) -> Result<Self> {
        Self::bind(
            services,
            &Workspace::default(),
            Renderer::Fixture,
            provision,
        )
    }
    pub(crate) fn deployed(
        services: &StorageServices,
        workspace: &Workspace,
        image: &str,
        provision: bool,
    ) -> Result<Self> {
        if !services.durable {
            return Err(unavailable());
        }
        Self::bind(
            services,
            workspace,
            Renderer::Isolated(Sandbox::local(image)?),
            provision,
        )
    }
    fn bind(
        services: &StorageServices,
        workspace: &Workspace,
        renderer: Renderer,
        provision: bool,
    ) -> Result<Self> {
        let application = if workspace == &Workspace::default() {
            APPLICATION_KEY.to_owned()
        } else {
            format!("agent360-workspace:{}", workspace.scope(APPLICATION_KEY)?)
        };
        let data = ProjectData::new(
            services.tables.clone().ok_or_else(unavailable)?,
            services.artifacts.clone().ok_or_else(unavailable)?,
            &application,
            crate::agent360_src::storage::primary::plan(true).artifact_retention_seconds * 1000,
            Arc::new(move |action, ctx| match action {
                DataAction::Migrate => {
                    provision && ctx.caller == "deployment" && ctx.workflow_stack.is_empty()
                }
                _ => operator(ctx).is_ok(),
            }),
        )?;
        Ok(Self {
            data,
            application,
            renderer,
            provision,
            #[cfg(test)]
            probe: Default::default(),
        })
    }
}

struct Reports {
    rows: Option<Arc<TablePair<Lead, Assessment>>>,
    #[cfg(test)]
    fail_next_render: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    lose_ack: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    qualifications: std::sync::atomic::AtomicUsize,
}
impl Reports {
    fn rows(&self) -> Result<&TablePair<Lead, Assessment>> {
        self.rows.as_deref().ok_or_else(unavailable)
    }
}
fn operator(ctx: &Invocation) -> Result<&str> {
    ctx.check_control()?;
    if ctx.caller == DEMO_OWNER
        && ctx.workflow_stack == [ID]
        && ctx.parent_run.is_none()
        && ctx.delegation.is_empty()
        && ctx.triggered_workflow_id.is_none()
        && ctx.trigger_event_id.is_none()
        && ctx.conversation.is_none()
        && ctx.reply_surface.is_none()
        && ctx.addressed_agent.is_none()
        && let Some(user) = ctx.user_id.as_deref().filter(|s| !s.trim().is_empty())
    {
        return Ok(user);
    }
    Err(Error(
        "report requires a direct authenticated developer invocation".into(),
    ))
}

fn tool() -> ComponentCall {
    ComponentCall::Tool {
        key: QUALIFY_LEAD.into(),
    }
}
fn unavailable() -> Error {
    Error("report operation unavailable".into())
}
fn record_assessment(
    reports: &Reports,
    request: Request,
    step: &StepContext<'_>,
) -> Result<String> {
    let ctx = step.invocation;
    operator(ctx)?;
    let Request { operation_id, lead } = request;
    if !(1..=64).contains(&operation_id.len())
        || !operation_id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        || lead.company.trim().is_empty()
        || lead.company.len() > 256
        || lead.company.chars().any(char::is_control)
        || lead.seats == 0
    {
        return Err(Error("invalid report operation or lead".into()));
    }
    let input = json!(lead);
    reports.rows()?.insert(ctx, &operation_id, &input, || {
        #[cfg(test)]
        reports
            .qualifications
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let result: Value = step.call(0, &lead)?;
        if result["company"] != lead.company {
            return Err(unavailable());
        }
        let now = unix_time_ms();
        let id = agent360_sdk::project::new_row_id();
        let result = Assessment {
            id: agent360_sdk::project::new_row_id(),
            operation_id: operation_id.clone(),
            lead_id: id.clone(),
            seats: lead.seats,
            monthly_budget_usd: lead.monthly_budget_usd,
            qualified: result["qualified"].as_bool().ok_or_else(unavailable)?,
            estimated_monthly_usd: result["estimated_monthly_usd"]
                .as_u64()
                .ok_or_else(unavailable)?,
            next_step: result["next_step"].as_str().ok_or_else(unavailable)?.into(),
            run_id: ctx.run_id.clone(),
            definition_revision: 1,
            created_ms: now,
        };
        Ok((
            Lead {
                id,
                company: lead.company,
                created_ms: now,
                updated_ms: now,
            },
            result,
        ))
    })?;
    Ok(operation_id)
}

fn render_report(
    reports: &Reports,
    renderer: &SandboxHandle,
    resources: Option<&Resources>,
    operation: String,
    step: &StepContext<'_>,
) -> Result<Value> {
    let ctx = step.invocation;
    operator(ctx)?;
    let resources = resources.ok_or_else(unavailable)?;
    let artifact = reports.rows()?.render(ctx, &operation, |_, result| {
        #[cfg(test)]
        if reports
            .fail_next_render
            .swap(false, std::sync::atomic::Ordering::Relaxed)
        {
            return Err(Error("simulated render failure".into()));
        }
        let facts = json!({
            "qualified":result.qualified,
            "estimated_monthly_usd":result.estimated_monthly_usd
        });
        match &resources.renderer {
            Renderer::Isolated(adapter) => renderer.render_isolated(adapter, &facts, || {
                resources.data.check(DataAction::Render, ctx).is_ok()
            }),
            #[cfg(test)]
            Renderer::Fixture => Ok(renderer.render(ctx, &facts)?.read(ctx)?.into()),
        }
    })?;
    #[cfg(test)]
    if reports
        .lose_ack
        .swap(false, std::sync::atomic::Ordering::Relaxed)
    {
        return Err(Error("simulated lost acknowledgement".into()));
    }
    Ok(json!({"artifact_id":artifact.reference}))
}

#[cfg(test)]
fn workflow(bindings: &mut ProjectBindings<'_>) -> Result<Graph> {
    bound_workflow(bindings, None)
}
/// Disabled unless the deployment explicitly opts into this report.
#[agent360_sdk::workflow(name = ID)]
pub(crate) fn lead_qualification_report() -> agent360_sdk::Workflow<Request, Value> {
    agent360_sdk::Workflow::optional(
        "Inactive report workflow. Enable in project.rs and regenerate the index.",
        bound_workflow,
    )
}
fn bound_workflow(
    bindings: &mut ProjectBindings<'_>,
    resources: Option<Resources>,
) -> Result<Graph> {
    let workspace = bindings.report_workspace(lead_reports::ID)?;
    let leads = bindings.table(leads::ID)?;
    let assessments = bindings.table(lead_qualifications::ID)?;
    let renderer = bindings.renderer_for("render-report", lead_reports::RENDERER, &workspace)?;
    let rows = if let Some(runtime) = &resources {
        let pair = runtime.data.bind(leads, assessments)?;
        let pair = Arc::new(pair);
        let application = runtime.application.clone();
        let provision = runtime.provision;
        let selected = pair.clone();
        bindings.after_validation(move || {
            let pair = selected;
            if provision {
                let deployment = Invocation {
                    application,
                    caller: "deployment".into(),
                    ..Default::default()
                };
                pair.provision(
                    &deployment,
                    SchemaReview {
                        previous: None,
                        migration: "initialize-gtm-v1",
                        recovery: "retain-gtm-v1",
                    },
                    |_, _| false,
                )?;
            }
            pair.ready()
        });
        Some(pair)
    } else {
        None
    };
    let reports = Arc::new(Reports {
        rows,
        #[cfg(test)]
        fail_next_render: Default::default(),
        #[cfg(test)]
        lose_ack: Default::default(),
        #[cfg(test)]
        qualifications: Default::default(),
    });
    #[cfg(test)]
    if let Some(bound) = &resources {
        bound
            .probe
            .set(reports.clone())
            .map_err(|_| unavailable())?;
    }
    let rows = reports.clone();
    let record = scoped_step(
        "qualify-and-record",
        Effect::Idempotent,
        vec![tool()],
        move |request, step| record_assessment(&rows, request, step),
    );
    let render = scoped_step(
        "render-report",
        Effect::Idempotent,
        vec![],
        move |operation, step| {
            render_report(&reports, &renderer, resources.as_ref(), operation, step)
        },
    );
    WorkflowBuilder::new(ID)
        .max_steps(8)
        .start(agent360_sdk::builtins::START)
        .then(record)
        .then(render)
        .end(agent360_sdk::builtins::END)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::integrations::inspection::declare;
    use agent360_sdk::ModelBinding;
    use agent360_sdk::{Host, MemoryRunStore, Project, ProjectSource, RunStatus, VerifiedCaller};
    use std::sync::atomic::Ordering;

    #[test]
    #[ignore = "requires local pinned renderer image and Docker"]
    fn durable_report_resumes_after_persistence_and_lost_ack() -> Result<()> {
        use agent360_sdk::{Application, SqliteStore, StateStore};
        let image = std::env::var("AGENT360_TEST_RENDER_IMAGE").unwrap();
        let path = std::env::temp_dir().join(format!("gtm-report-{}.db", std::process::id()));
        let mut artifact = None;
        for (attempt, run_id) in ["persist", "render", "recover"].into_iter().enumerate() {
            let db = Arc::new(SqliteStore::open(&path)?);
            let workspace = Workspace {
                project: "gtm".into(),
                ..Default::default()
            };
            let services = StorageServices::shared(db.clone(), true)
                .in_workspace(&workspace, APPLICATION_KEY)?;
            let bound = Resources::deployed(&services, &workspace, &image, attempt == 0)?;
            let probe = bound.probe.clone();
            let project = crate::agent360_src::integrations::inspection::declare_bound(
                &ModelBinding::Fixture,
                false,
                true,
                Some(bound),
            )?;
            let mut config = project.launch_config(services.run_store)?;
            config.conversation_store = services.conversation_store;
            config.memory_store = services.memory_store;
            let app = Application::from_config_in(config, workspace)?;
            let reports = probe.get().unwrap();
            reports
                .fail_next_render
                .store(attempt != 1, Ordering::Relaxed);
            reports.lose_ack.store(attempt == 1, Ordering::Relaxed);
            let caller = VerifiedCaller::new(DEMO_OWNER)?;
            let ctx = Invocation {
                caller: DEMO_OWNER.into(),
                user_id: Some(app.ensure_user(&caller)?.user_id),
                ..Default::default()
            };
            let run = app.run_workflow(ID, run_id, synthetic(), ctx)?;
            assert_eq!(
                reports.qualifications.load(Ordering::Relaxed),
                usize::from(attempt == 0),
                "{:?}",
                run.error
            );
            let rows = reports.rows()?;
            let (_, result) = rows.get(&run.context, "synthetic-1")?.unwrap();
            assert_eq!(result.run_id, "persist");
            assert_eq!(services.tables.unwrap().list("project-data-v1")?.len(), 1);
            assert_eq!(
                services
                    .artifacts
                    .unwrap()
                    .list("project-artifacts-v1")?
                    .len(),
                usize::from(attempt > 0)
            );
            if attempt < 2 {
                assert_eq!(run.status, RunStatus::Failed);
                if attempt == 1 {
                    assert!(run.error.unwrap().contains("lost acknowledgement"));
                    artifact = Some(
                        rows.artifact(&run.context, "synthetic-1")?
                            .unwrap()
                            .reference,
                    );
                }
            } else {
                assert_eq!(run.status, RunStatus::Succeeded);
                assert_eq!(
                    run.output.unwrap()["artifact_id"],
                    artifact.as_ref().unwrap().as_str()
                );
            }
            assert!(db.list("project-data-v1")?.is_empty());
        }
        std::fs::remove_file(path).unwrap();
        Ok(())
    }
    fn synthetic() -> Value {
        json!({"operation_id":"synthetic-1","lead":{"company":"Synthetic","seats":40,"monthly_budget_usd":1500}})
    }
    fn offline() -> Result<Project> {
        let services = StorageServices::shared(Arc::new(MemoryRunStore::default()), false);
        let resources = Resources::bind(&services, &Workspace::default(), Renderer::Fixture, true)?;
        crate::agent360_src::integrations::inspection::declare_bound(
            &ModelBinding::Fixture,
            false,
            true,
            Some(resources),
        )
    }
    fn fixture() -> Result<(Host<Arc<MemoryRunStore>>, Arc<Reports>, Invocation)> {
        let store = Arc::new(MemoryRunStore::default());
        let services = StorageServices::shared(store.clone(), false);
        let resources = Resources::bind(&services, &Workspace::default(), Renderer::Fixture, true)?;
        let probe = resources.probe.clone();
        let project = crate::agent360_src::integrations::inspection::declare_bound(
            &ModelBinding::Fixture,
            false,
            true,
            Some(resources),
        )?;
        let host = Host::from_config(project.config(store)?)?;
        let app = host.application();
        let reports = probe.get().unwrap().clone();
        let owner = VerifiedCaller::new(DEMO_OWNER)?;
        let ctx = Invocation {
            caller: DEMO_OWNER.into(),
            user_id: Some(app.ensure_user(&owner)?.user_id),
            ..Default::default()
        };
        Ok((host, reports, ctx))
    }

    #[test]
    fn git_report_index_only_contains_contracts() -> Result<()> {
        use agent360_sdk::git::{Build, Candidate};
        let enabled = offline()?;
        let build = Build {
            application: APPLICATION_KEY.into(),
            repository: "org/project".into(),
            root: ".".into(),
            commit: "a".repeat(40),
            artifact: "b".repeat(64),
        };
        let config = || {
            let mut cfg = enabled.config(Arc::new(MemoryRunStore::default()))?;
            cfg.runtime.project_sources = Some(enabled.source_index()?);
            Ok::<_, Error>(cfg)
        };
        let host = Host::from_config(config()?)?;
        let app = host.application();
        let before = app.git_candidate(build.clone())?;
        let expected = before.reference()?;
        let user = app.ensure_user(&VerifiedCaller::new(DEMO_OWNER)?)?;
        let run = app.run_workflow(
            ID,
            "synthetic-report",
            synthetic(),
            Invocation {
                caller: DEMO_OWNER.into(),
                user_id: Some(user.user_id),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::Succeeded);
        let output = run.output.unwrap();
        let report = output["artifact_id"].as_str().unwrap();
        let after = app.git_candidate(build.clone())?;
        let encoded = serde_json::to_string(&after).unwrap();
        for forbidden in [
            "Synthetic",
            "synthetic-1",
            report,
            "monthly_budget_usd\":1500",
            "estimated_monthly_usd\":1000",
            "fn execute(",
        ] {
            assert!(!encoded.contains(forbidden));
        }
        let restored: Candidate = serde_json::from_str(&encoded).unwrap();
        let index = restored.verify(&expected)?;
        let workflow = index.descriptor(&format!("workflow/{ID}")).unwrap();
        for key in [
            "table/leads",
            "table/lead_qualifications",
            "workspace/lead-reports",
            "sandbox/report-builder",
        ] {
            assert!(workflow.references.contains(&key.to_owned()));
            assert!(index.descriptor(key).unwrap().schema["contract"]["properties"].is_object());
        }
        // A reviewed policy change affects the catalog. Rows and files never do.
        for (key, field) in [
            ("sandbox/report-builder", "timeout_ms"),
            ("table/lead_qualifications", "priority"),
        ] {
            let mut next = after.clone();
            next.build.artifact = "e".repeat(64);
            let props = &mut next.components.get_mut(key).unwrap().schema["contract"]["properties"];
            props[field] = if field == "timeout_ms" {
                json!({"const":500})
            } else {
                json!({"type":"integer"})
            };
            assert_ne!(next.reference()?.settings, expected.settings);
            assert!(next.verify(&expected).is_err());
        }
        Ok(())
    }

    #[test]
    fn reporting_is_explicit_and_inspection_only_returns_contracts() -> Result<()> {
        let base = declare(&ModelBinding::Fixture, false, false)?;
        let enabled = offline()?;
        let workflows = |project: &Project| {
            project
                .components()
                .filter(|k| k.starts_with("workflow/"))
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let default = workflows(&base);
        assert_eq!(default.len(), 8);
        let key = format!("workflow/{ID}");
        let mut enabled_workflows = workflows(&enabled);
        assert!(enabled_workflows.remove(&key));
        assert_eq!(enabled_workflows, default);
        assert!(base.host()?.application().workflow(ID).is_err());
        assert!(enabled.host().is_err());
        let base_plan = base.storage_plan().unwrap();
        let report_plan = enabled.storage_plan().unwrap();
        assert!(!base_plan.require_durable && report_plan.require_durable);
        for role in [
            agent360_sdk::StorageRole::Tables,
            agent360_sdk::StorageRole::Artifacts,
        ] {
            assert!(!base_plan.roles.iter().any(|(r, _)| *r == role));
            assert!(report_plan.roles.contains(&(role, "primary")));
        }
        let host = Host::from_config(enabled.config(Arc::new(MemoryRunStore::default()))?)?;
        let app = host.application();
        let index = enabled.source_index()?;
        let manifest = app.validate_project_sources(&index)?;
        let step = format!("step/{}", json!([ID, "render-report"]));
        let ws = &manifest.entries["workspace/lead-reports"];
        let fields = &ws.schema["properties"];
        assert_eq!(
            fields["consumers"]["const"][&key][0]["step"],
            "render-report"
        );
        assert_eq!(fields["max_input_bytes"]["const"], 512);
        assert_eq!(fields["max_output_bytes"]["const"], 1024);
        assert!(
            manifest.entries[&step]
                .dependencies
                .contains("sandbox/report-builder")
        );
        for other in ["agent/gtm", "agent/hr"] {
            assert!(fields["consumers"]["const"].get(other).is_none());
        }
        let links = &manifest.entries[&key].dependencies;
        for resource in [
            "table/leads",
            "table/lead_qualifications",
            "workspace/lead-reports",
            "sandbox/report-builder",
        ] {
            assert!(links.contains(resource));
            assert!(!manifest.entries[resource].registered);
            assert_eq!(
                manifest.entries[resource].read_only.is_some(),
                !resource.starts_with("table/")
            );
        }
        assert!(
            manifest.entries[&format!("step/{}", json!([ID, "qualify-and-record"]))]
                .dependencies
                .contains("tool/qualify_lead")
        );
        let before = json!(manifest);
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        let run = app.run_workflow(
            ID,
            "inspect",
            synthetic(),
            Invocation {
                caller: DEMO_OWNER.into(),
                user_id: Some(app.ensure_user(&caller)?.user_id),
                ..Default::default()
            },
        )?;
        assert_eq!(run.status, RunStatus::Succeeded);
        let after = json!(app.validate_project_sources(&enabled.source_index()?)?);
        assert_eq!(before, after);
        let metadata = after.to_string();
        assert!(
            !metadata.contains("Synthetic")
                && !metadata.contains(run.output.unwrap()["artifact_id"].as_str().unwrap())
        );
        Ok(())
    }

    #[test]
    fn reporting_requires_real_matching_declarations() {
        const FILE: ProjectSource = ProjectSource::new("src/agent360_src/project.rs", "fixture");
        let base = || Project::builder(APPLICATION_KEY, FILE).resource_workflow(workflow, FILE);
        let workspace =
            || base().mounted_workspace(lead_reports::ID, lead_reports::files().unwrap(), FILE);
        let tables = || {
            workspace()
                .table(leads::leads().named(leads::ID), FILE)
                .table(
                    lead_qualifications::lead_qualifications().named(lead_qualifications::ID),
                    FILE,
                )
        };
        for (builder, expected) in [
            (base(), "workspace/lead-reports"),
            (workspace(), "table/leads"),
            (
                workspace().table(leads::leads().named(leads::ID), FILE),
                "table/lead_qualifications",
            ),
            (
                workspace().table(
                    agent360_sdk::ProjectTable::<Assessment>::new(leads::ID),
                    FILE,
                ),
                "incompatible row type",
            ),
            (tables(), "sandbox/report-builder"),
            (
                tables().execution_sandbox(
                    lead_reports::RENDERER,
                    {
                        let mut configured = lead_reports::configured_renderer().unwrap();
                        configured.0.isolated = false;
                        configured
                    },
                    FILE,
                ),
                "unsupported or incompatible",
            ),
        ] {
            let Err(error) = builder.build() else {
                panic!("unexpected installation")
            };
            assert!(error.0.contains(expected), "{}", error.0);
        }
    }

    #[test]
    fn release_report_recovers_only_with_the_original_contract() -> Result<()> {
        use agent360_sdk::{Application, StateStore};
        use std::sync::atomic::AtomicBool;
        let store = Arc::new(MemoryRunStore::default());
        let revoked = Arc::new(AtomicBool::new(false));
        let open = |change: Option<&str>| {
            let services = StorageServices::shared(store.clone(), false);
            let mut resources =
                Resources::bind(&services, &Workspace::default(), Renderer::Fixture, true)?;
            let block = revoked.clone();
            resources.data = ProjectData::new(
                store.clone(),
                store.clone(),
                APPLICATION_KEY,
                60_000,
                Arc::new(move |action, c| {
                    if action == DataAction::Migrate {
                        return c.caller == "deployment";
                    }
                    !block.load(Ordering::SeqCst) && operator(c).is_ok()
                }),
            )?;
            let probe = resources.probe.clone();
            let project = crate::agent360_src::integrations::inspection::declare_bound(
                &ModelBinding::Fixture,
                false,
                true,
                Some(resources),
            )?;
            let mut cfg = project.config(store.clone())?;
            let mut sources = project.source_index()?;
            if let Some(key) = change {
                let resource = sources.resources.get_mut(key).unwrap();
                resource.version += 1;
                resource.schema["properties"]["revision"] = json!({"const":2});
            }
            cfg.runtime.project_sources = Some(sources);
            cfg.runtime.linked_sources = true;
            Ok::<_, Error>((Application::from_config(cfg)?, probe.get().unwrap().clone()))
        };
        let (app, original) = open(None)?;
        let owner = VerifiedCaller::new(DEMO_OWNER)?;
        let ctx = Invocation {
            caller: DEMO_OWNER.into(),
            user_id: Some(app.ensure_user(&owner)?.user_id),
            ..Default::default()
        };
        original.fail_next_render.store(true, Ordering::Relaxed);
        let failed = app.run_workflow(ID, "paused", synthetic(), ctx.clone())?;
        assert_eq!(failed.status, RunStatus::Failed);
        assert_eq!(original.qualifications.load(Ordering::Relaxed), 1);
        let evidence = app.studio_trace(&owner, "paused")?.1["execution"].clone();
        assert_eq!(evidence["graph"]["resources"].as_object().unwrap().len(), 4);
        let saved = store.list("project-data-v1")?.remove(0).1.value;
        drop(app);
        for key in [
            "table/lead_qualifications",
            "sandbox/report-builder",
            "workspace/lead-reports",
        ] {
            let (newer, newer_reports) = open(Some(key))?;
            assert!(newer.resume_workflow("paused").is_err());
            let other = newer.run_workflow(ID, key, synthetic(), ctx.clone())?;
            assert_eq!(other.status, RunStatus::Failed);
            assert_ne!(
                other.context.release_graph.unwrap()["resources"][key],
                evidence["graph"]["resources"][key]
            );
            assert_eq!(newer_reports.qualifications.load(Ordering::Relaxed), 0);
            assert_eq!(
                newer.studio_trace(&owner, "paused")?.1["execution"]["graph"],
                evidence["graph"]
            );
        }
        let (old, old_reports) = open(None)?;
        revoked.store(true, Ordering::SeqCst);
        assert_eq!(old.resume_workflow("paused")?.status, RunStatus::Failed);
        assert!(store.list("project-artifacts-v1")?.is_empty());
        revoked.store(false, Ordering::SeqCst);
        old_reports.lose_ack.store(true, Ordering::Relaxed);
        assert_eq!(old.resume_workflow("paused")?.status, RunStatus::Failed);
        let receipt = store.list("project-artifacts-v1")?.remove(0).1.value;
        let (restored, restored_reports) = open(None)?;
        let done = restored.resume_workflow("paused")?;
        assert_eq!(done.status, RunStatus::Succeeded, "{:?}", done.error);
        assert_eq!(done.context.release_pin, failed.context.release_pin);
        assert_eq!(done.output.unwrap()["artifact_id"], receipt["id"]);
        assert_eq!(restored_reports.qualifications.load(Ordering::Relaxed), 0);
        for (scope, value) in [
            ("project-data-v1", saved),
            ("project-artifacts-v1", receipt),
        ] {
            let entries = store.list(scope)?;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].1.value, value);
        }
        Ok(())
    }
    #[test]
    fn report_retry_reuses_the_scoped_assessment_and_artifact() -> Result<()> {
        let (host, reports, ctx) = fixture()?;
        let app = host.application();
        reports.fail_next_render.store(true, Ordering::Relaxed);
        let failed = app.run_workflow(ID, "render-failed", synthetic(), ctx.clone())?;
        assert_eq!(failed.status, RunStatus::Failed);
        assert!(
            failed
                .error
                .unwrap_or_default()
                .contains("simulated render failure")
        );
        let key = "synthetic-1";
        let (lead, _) = reports.rows()?.get(&failed.context, key)?.unwrap();
        let lead_id = lead.id;
        assert!(reports.rows()?.artifact(&failed.context, key)?.is_none());
        let retry = app.run_workflow(ID, "retry", synthetic(), ctx.clone())?;
        let replay = app.run_workflow(ID, "repeat", synthetic(), ctx.clone())?;
        assert_eq!(retry.status, RunStatus::Succeeded);
        assert_eq!(retry.output, replay.output);
        let output = retry.output.unwrap();
        assert_eq!(output.as_object().unwrap().len(), 1);
        let mut conflict = synthetic();
        conflict["lead"]["seats"] = json!(10);
        assert_eq!(
            app.run_workflow(ID, "conflict", conflict, ctx)?.status,
            RunStatus::Failed
        );
        assert_eq!(reports.qualifications.load(Ordering::Relaxed), 1);
        let (_, assessment) = reports.rows()?.get(&retry.context, key)?.unwrap();
        assert_eq!(assessment.lead_id, lead_id);
        let artifact = reports.rows()?.artifact(&retry.context, key)?.unwrap();
        assert_eq!(output["artifact_id"], artifact.reference);
        assert_eq!(
            serde_json::from_str::<Value>(&artifact.json).unwrap(),
            json!({"qualified":true,"estimated_monthly_usd":1000})
        );
        let foreign = Invocation {
            user_id: Some("other-user".into()),
            ..retry.context
        };
        assert!(reports.rows()?.artifact(&foreign, key)?.is_none());
        assert!(reports.rows()?.get(&foreign, key)?.is_none());
        Ok(())
    }

    #[test]
    fn report_denies_implicit_access_and_invalid_input_before_side_effects() -> Result<()> {
        let (host, reports, ctx) = fixture()?;
        let app = host.application();
        for (i, denied) in [
            Invocation {
                caller: "other".into(),
                ..ctx.clone()
            },
            Invocation {
                user_id: None,
                ..ctx.clone()
            },
            Invocation {
                trigger_event_id: Some("event".into()),
                ..ctx.clone()
            },
            Invocation {
                reply_surface: Some("slack".into()),
                ..ctx.clone()
            },
            Invocation {
                workflow_stack: vec!["nested".into()],
                ..ctx.clone()
            },
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                app.run_workflow(ID, &format!("denied-{i}"), synthetic(), denied)?
                    .status,
                RunStatus::Failed
            );
        }
        for (i,input) in [
            json!({"operation_id":"op","lead":{"company":"  ","seats":5,"monthly_budget_usd":1}}),
            json!({"operation_id":"op","lead":{"company":"Test","seats":0,"monthly_budget_usd":20}}),
            json!({"operation_id":"../escape","lead":synthetic()["lead"]}),
            json!({"operation_id":"op","lead":synthetic()["lead"],"caller":DEMO_OWNER}),
            json!({"operation_id":"op","lead":{"company":"Test","seats":20}}),
        ].into_iter().enumerate(){
            if let Ok(run)=app.run_workflow(ID,&format!("invalid-{i}"),input,ctx.clone()){
                assert_eq!(run.status,RunStatus::Failed);
            }
        }
        let intake = app.run_workflow(
            "lead-intake",
            "ordinary-intake",
            synthetic()["lead"].clone(),
            ctx.clone(),
        )?;
        assert_eq!(intake.status, RunStatus::Succeeded, "{:?}", intake.error);
        let qualified = intake
            .steps
            .values()
            .find(|s| s.node == "qualify-lead")
            .and_then(|s| s.output.as_ref())
            .ok_or_else(unavailable)?;
        assert_eq!(qualified["qualified"], true);
        let caller = VerifiedCaller::new(DEMO_OWNER)?;
        for (agent, query) in [
            (
                "gtm",
                "Qualify Synthetic: 40 seats and USD 1500 monthly budget.",
            ),
            ("hr", "How do I request leave?"),
        ] {
            let reply = app.dispatch(
                agent360_sdk::IncomingEvent {
                    trigger: crate::agent360_src::settings::constants::USER_MESSAGE.into(),
                    event_id: format!("chat-{agent}"),
                    target: Some(agent.into()),
                    surface: Some(crate::agent360_src::settings::constants::WEB.into()),
                    thread: Some("synthetic".into()),
                    conversation: None,
                    payload: json!(query),
                },
                &caller,
                None,
            )?;
            assert_eq!(
                reply.run.status,
                RunStatus::Succeeded,
                "{:?}",
                reply.run.error
            );
        }
        assert_eq!(reports.qualifications.load(Ordering::Relaxed), 0);
        let authorized = Invocation {
            application: APPLICATION_KEY.into(),
            workflow_stack: vec![ID.into()],
            ..ctx
        };
        assert!(reports.rows()?.get(&authorized, "synthetic-1")?.is_none());
        Ok(())
    }
}
