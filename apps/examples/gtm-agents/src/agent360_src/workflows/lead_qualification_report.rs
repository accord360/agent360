//! Opt-in, synthetic offline example. Only an explicit root workflow can record a report.
use crate::{
    agent360_src::{
        sandboxes::report_builder,
        steps::graph::{graph, step},
        tables::{
            lead_qualifications::{self, Assessment},
            leads::{self, Lead},
        },
        tools::LeadInput,
        workspaces::lead_reports,
    },
    constants::{APPLICATION_KEY, DEMO_OWNER, QUALIFY_LEAD},
};
use agent360_sdk::{
    ComponentCall, Contract, Effect, Error, Graph, GraphTask, Input, Invocation, ProjectBindings,
    ReportArtifact, Result, SandboxHandle, StepHost, TableHandle, TableRow, TaskOutcome,
    Transition,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

pub(crate) const ID: &str = "lead-qualification-report";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    operation_id: String,
    lead: LeadInput,
}

// Keep the lead and its assessment in a single atomic entry. A missing artifact
// is a completed qualification awaiting rendering, never an invitation to requalify.
struct Record {
    lead: TableRow<Lead>,
    result: TableRow<Assessment>,
    artifact: Option<ReportArtifact>,
}

struct Reports {
    leads: TableHandle<Lead>,
    assessments: TableHandle<Assessment>,
    renderer: SandboxHandle,
    records: Mutex<BTreeMap<(String, String), Record>>,
    #[cfg(test)]
    fail_next_render: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    qualifications: std::sync::atomic::AtomicUsize,
}

fn operator(ctx: &Invocation) -> Result<&str> {
    ctx.check_control()?;
    if ctx.application == APPLICATION_KEY
        && ctx.caller == DEMO_OWNER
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
struct RecordAssessment(Arc<Reports>);
impl GraphTask for RecordAssessment {
    fn references(&self) -> Vec<ComponentCall> {
        vec![tool()]
    }
    fn execute(&self, input: Value, host: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        let user = operator(ctx)?;
        let Request { operation_id, lead } =
            serde_json::from_value(input).map_err(|_| Error("invalid report input".into()))?;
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
        let reports = &self.0;
        let key = (user.to_owned(), operation_id.clone());
        // The only call inside this critical section is the registered pure local tool.
        let mut records = reports.records.lock().map_err(|_| unavailable())?;
        ctx.check_control()?;
        if let Some(old) = records.get(&key) {
            if reports.leads.read(ctx, &old.lead)?.input != lead {
                return Err(Error("operation already used for different input".into()));
            }
        } else {
            if records.len() >= 256 {
                return Err(Error("offline report capacity exhausted".into()));
            }
            #[cfg(test)]
            reports
                .qualifications
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let TaskOutcome::Completed(result) = host.call(&tool(), json!(lead), ctx)? else {
                return Err(unavailable());
            };
            if result["company"] != lead.company {
                return Err(unavailable());
            }
            let id = reports.leads.new_id(ctx)?;
            let assessment = Assessment {
                operation_id: operation_id.clone(),
                lead_id: id.clone(),
                qualified: result["qualified"].as_bool().ok_or_else(unavailable)?,
                estimated_monthly_usd: result["estimated_monthly_usd"]
                    .as_u64()
                    .ok_or_else(unavailable)?,
            };
            let record = Record {
                lead: reports.leads.row(ctx, Lead { id, input: lead })?,
                result: reports.assessments.row(ctx, assessment)?,
                artifact: None,
            };
            records.insert(key, record);
        }
        Ok(TaskOutcome::Completed(json!(operation_id)))
    }
}

struct Render(Arc<Reports>);
impl GraphTask for Render {
    fn execute(&self, input: Value, _: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        let user = operator(ctx)?;
        let operation = input.as_str().ok_or_else(unavailable)?;
        let reports = &self.0;
        let mut records = reports.records.lock().map_err(|_| unavailable())?;
        let record = records
            .get_mut(&(user.to_owned(), operation.to_owned()))
            .ok_or_else(unavailable)?;
        let result = reports.assessments.read(ctx, &record.result)?;
        let lead = reports.leads.read(ctx, &record.lead)?;
        if result.lead_id != lead.id || result.operation_id != operation {
            return Err(unavailable());
        }
        if record.artifact.is_none() {
            #[cfg(test)]
            if reports
                .fail_next_render
                .swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                return Err(Error("simulated render failure".into()));
            }
            let facts = json!({"qualified":result.qualified,"estimated_monthly_usd":result.estimated_monthly_usd});
            record.artifact = Some(reports.renderer.render(ctx, &facts)?);
        }
        let artifact = record.artifact.as_ref().ok_or_else(unavailable)?;
        Ok(TaskOutcome::Completed(
            json!({"artifact_id":artifact.reference(ctx)?}),
        ))
    }
}

pub(crate) fn workflow(bindings: &mut ProjectBindings<'_>) -> Result<Graph> {
    let workspace = bindings.workspace(lead_reports::ID)?;
    let reports = Arc::new(Reports {
        leads: bindings.table(leads::ID)?,
        assessments: bindings.table(lead_qualifications::ID)?,
        renderer: bindings.sandbox(report_builder::ID, &workspace)?,
        records: Mutex::default(),
        #[cfg(test)]
        fail_next_render: Default::default(),
        #[cfg(test)]
        qualifications: Default::default(),
    });
    let mut record = step(
        "qualify-and-record",
        RecordAssessment(reports.clone()),
        Transition::Next("render-report".into()),
    );
    record.input = Input::Root;
    record.effect = Effect::Idempotent;
    record.output = Contract::typed::<String>();
    let mut render = step("render-report", Render(reports), Transition::End);
    render.effect = Effect::Idempotent;
    let mut flow = graph(ID, Contract::typed::<Request>(), vec![record, render]);
    flow.output = Contract::typed::<Value>();
    Ok(flow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent360_src::{models::gemini_flash::Models, project::declare};
    use agent360_sdk::{Host, MemoryRunStore, Project, ProjectSource, RunStatus, VerifiedCaller};
    use std::{any::Any, sync::atomic::Ordering};

    fn synthetic() -> Value {
        json!({"operation_id":"synthetic-1","lead":{"company":"Synthetic","seats":40,"monthly_budget_usd":1500}})
    }
    fn fixture() -> Result<(Host<Arc<MemoryRunStore>>, Arc<Reports>, Invocation)> {
        let host = declare(&Models::Fixture, false, true)?.host()?;
        let app = host.application();
        let node = &app.workflow(ID)?.nodes["qualify-and-record"];
        let reports = (&*node.task as &dyn Any)
            .downcast_ref::<RecordAssessment>()
            .unwrap()
            .0
            .clone();
        let owner = VerifiedCaller::new(DEMO_OWNER)?;
        let ctx = Invocation {
            caller: DEMO_OWNER.into(),
            user_id: Some(app.ensure_user(&owner)?.user_id),
            ..Default::default()
        };
        Ok((host, reports, ctx))
    }

    #[test]
    fn reporting_is_explicit_and_inspection_only_returns_contracts() -> Result<()> {
        let base = declare(&Models::Fixture, false, false)?;
        let enabled = declare(&Models::Fixture, false, true)?;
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
        let mut nine = workflows(&enabled);
        assert!(nine.remove(&key));
        assert_eq!(nine, default);
        assert!(base.host()?.application().workflow(ID).is_err());
        let host = enabled.host()?;
        let app = host.application();
        let index = enabled.source_index()?;
        let manifest = app.validate_project_sources(&index)?;
        let links = &manifest.entries[&key].dependencies;
        for resource in [
            "table/leads",
            "table/lead_qualifications",
            "workspace/lead-reports",
            "sandbox/report-builder",
        ] {
            assert!(links.contains(resource));
            assert!(!manifest.entries[resource].registered);
            assert!(manifest.entries[resource].read_only.is_some());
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
        let workspace = || base().workspace(lead_reports::workspace(), FILE);
        let tables = || {
            workspace()
                .table(leads::table(), FILE)
                .table(lead_qualifications::table(), FILE)
        };
        for (builder, expected) in [
            (base(), "workspace/lead-reports"),
            (workspace(), "table/leads"),
            (
                workspace().table(leads::table(), FILE),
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
                tables().sandbox(
                    agent360_sdk::SandboxPolicy {
                        network: true,
                        ..report_builder::policy()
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
        let key = (ctx.user_id.clone().unwrap(), "synthetic-1".to_owned());
        let lead_id = {
            let records = reports.records.lock().unwrap();
            let item = &records[&key];
            assert!(item.artifact.is_none());
            reports.leads.read(&failed.context, &item.lead)?.id.clone()
        };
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
        let records = reports.records.lock().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(reports.qualifications.load(Ordering::Relaxed), 1);
        let item = &records[&key];
        let assessment = reports.assessments.read(&retry.context, &item.result)?;
        assert_eq!(assessment.lead_id, lead_id);
        let artifact = item.artifact.as_ref().unwrap();
        assert_eq!(output["artifact_id"], artifact.reference(&retry.context)?);
        assert_eq!(
            serde_json::from_str::<Value>(artifact.read(&retry.context)?).unwrap(),
            json!({"qualified":true,"estimated_monthly_usd":1000})
        );
        let foreign = Invocation {
            user_id: Some("other-user".into()),
            ..retry.context
        };
        assert!(artifact.read(&foreign).is_err());
        assert!(reports.assessments.read(&foreign, &item.result).is_err());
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
        let qualified = app
            .tool(QUALIFY_LEAD)?
            .invoke(synthetic()["lead"].clone())?;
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
                    trigger: crate::constants::USER_MESSAGE.into(),
                    event_id: format!("chat-{agent}"),
                    target: Some(agent.into()),
                    surface: Some(crate::constants::WEB.into()),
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
        assert!(reports.records.lock().unwrap().is_empty());
        Ok(())
    }
}
