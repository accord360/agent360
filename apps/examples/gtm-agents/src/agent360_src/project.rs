//! Portable composition for GTM Agents. Only this declaration selects active components.
use super::{
    agents, channels, memory, models::gemini_flash::Models, notifications, processors, sandboxes,
    settings::defaults, storage, tables, tools, triggers, workflows, workspaces,
};
use crate::constants::*;
use agent360_sdk::{Project, ProjectResource, Result, SourceWriter, project_source};
use serde_json::json;

// Bootstrap needs these roles before it can open the selected store.
pub(crate) const STORAGE: agent360_sdk::ProjectStorage = storage::primary::storage();

pub(crate) fn project(models: &Models, approval: bool) -> Result<Project> {
    declare(models, approval, ENABLE_QUALIFICATION_REPORT)
}

// Change in a reviewed checkout and regenerate the source index to enable the offline example.
pub(crate) const ENABLE_QUALIFICATION_REPORT: bool = false;

pub(super) fn declare(models: &Models, approval: bool, reporting: bool) -> Result<Project> {
    declare_bound(models, approval, reporting, None)
}

pub(crate) fn declare_bound(
    models: &Models,
    approval: bool,
    reporting: bool,
    resources: Option<workflows::lead_qualification_report::Resources>,
) -> Result<Project> {
    if !reporting && resources.is_some() {
        return Err(agent360_sdk::Error("report is not enabled".into()));
    }
    let limits = defaults::agent_defaults()?;
    let mut routes = triggers::routes::load()?;
    let (web, web_surface) = channels::web();
    let (slack, slack_surface) = channels::slack();
    let project = Project::builder(APPLICATION_KEY, project_source!("project.rs"))
        .model(
            GTM_MODEL,
            models.gtm(),
            project_source!("models/gemini_flash.rs"),
        )
        .model(
            HR_MODEL,
            models.hr(),
            project_source!("models/gemini_flash.rs"),
        )
        .memory(
            memory::gtm_memory::memory(),
            project_source!("memory/gtm_memory.rs"),
        )
        .memory(
            memory::hr_memory::memory(),
            project_source!("memory/hr_memory.rs"),
        )
        .tool(
            tools::qualify_lead::register(),
            project_source!("tools/qualify_lead.rs"),
        )
        .surface(&web, web_surface, project_source!("channels/web.rs"))
        .surface(&slack, slack_surface, project_source!("channels/slack.rs"))
        .model_processor(
            "lead-qualification",
            processors::lead_qualification::guard,
            project_source!("processors/lead_qualification.rs"),
        )
        .resource(processors::verified_follow_up::definition())
        .reply_policy(
            "replies",
            channels::replies::private(models.live()),
            project_source!("channels/replies.rs"),
        )
        .agent(agents::gtm::agent(models, limits.gtm))
        .agent(agents::hr::agent(models, limits.hr))
        .named_step(
            "generate-response",
            "Generate Response",
            project_source!("steps/generate_response.rs"),
        )
        .step("internal-draft", project_source!("steps/internal_draft.rs"))
        .workflow(
            workflows::gtm_flow::workflow(approval)?,
            project_source!("workflows/gtm_flow.rs"),
        )
        .workflow(
            workflows::hr_flow::workflow()?,
            project_source!("workflows/hr_flow.rs"),
        )
        .workflow(
            workflows::lead_intake::workflow(approval),
            project_source!("workflows/lead_intake.rs"),
        )
        .workflow(
            workflows::demo_follow_up::workflow(),
            project_source!("workflows/demo_follow_up.rs"),
        )
        .workflow(
            workflows::batch_follow_up::workflow(),
            project_source!("workflows/batch_follow_up.rs"),
        )
        .workflow(
            workflows::capacity_plan::workflow(),
            project_source!("workflows/capacity_plan.rs"),
        )
        .workflow(
            workflows::lead_audit::workflow(),
            project_source!("workflows/lead_audit.rs"),
        )
        .workflow(
            workflows::discount_review::workflow(),
            project_source!("workflows/discount_review.rs"),
        )
        .triggers(triggers::daily_capacity::trigger(&mut routes)?)
        .triggers(triggers::gtm_webhook::trigger(&mut routes)?)
        .triggers(triggers::lead_import::trigger(&mut routes)?)
        .triggers(triggers::discount_request::trigger(&mut routes)?)
        .notification(
            notifications::slack::route(),
            notifications::slack::webhook(),
            project_source!("notifications/slack.rs"),
        )
        .registered_storage(
            STORAGE,
            storage::primary::plan(reporting),
            project_source!("storage/primary.rs"),
        )
        .table(tables::leads::table(), project_source!("tables/leads.rs"))
        .table(
            tables::lead_qualifications::table(),
            project_source!("tables/lead_qualifications.rs"),
        )
        .workspace(
            workspaces::lead_reports::workspace(),
            project_source!("workspaces/lead_reports.rs"),
        )
        .sandbox(
            sandboxes::report_builder::policy(),
            project_source!("sandboxes/report_builder.rs"),
        )
        .resource(defaults::limits())
        .resource(defaults::settings())
        .resource(triggers::routes::registrations())
        .resource(triggers::routes::destinations())
        .resource(
            ProjectResource::new(
                "registration",
                "loader",
                project_source!("triggers/routes.rs"),
                json!({}),
            )
            .writer(SourceWriter::Rust),
        )
        .resource(
            ProjectResource::new(
                "settings",
                "loader",
                project_source!("settings/defaults.rs"),
                json!({}),
            )
            .writer(SourceWriter::Rust),
        )
        .resource(
            ProjectResource::new(
                "fixtures",
                "inputs",
                project_source!("settings/inputs.rs"),
                json!({}),
            )
            .writer(SourceWriter::Rust),
        )
        .resource(
            ProjectResource::new(
                "fixtures",
                "models",
                project_source!("models/offline.rs"),
                json!({}),
            )
            .read_only("Offline provider implementations"),
        )
        .resource(
            ProjectResource::new(
                "recovery",
                "legacy",
                project_source!("steps/legacy.rs"),
                json!({}),
            )
            .read_only("Retained for prior release recovery"),
        )
        .resource(
            ProjectResource::new(
                "registration",
                "graph",
                project_source!("steps/graph.rs"),
                json!({}),
            )
            .writer(SourceWriter::Rust),
        );
    let project = routes.finish(project);
    let source = project_source!("workflows/lead_qualification_report.rs");
    if reporting {
        project
            .resource_workflow(
                move |b| workflows::lead_qualification_report::bound_workflow(b, resources),
                source,
            )
            .build()
    } else {
        project
            .resource(
                ProjectResource::new(
                    "registration",
                    workflows::lead_qualification_report::ID,
                    source,
                    json!({}),
                )
                .read_only(
                    "Inactive report workflow. Enable in project.rs and regenerate the index.",
                ),
            )
            .build()
    }
}
