//! Portable composition for GTM Agents. Only this declaration selects active components.
// Supporting modules are compiled only when imported. They select no components.
use super::{
    agents::{gtm::gtm, hr::hr},
    channels::{slack::slack, web::web},
    memory::{gtm_memory::gtm_memory, hr_memory::hr_memory},
    model_profiles::{flash_lite::flash_lite,flash::flash,gtm_model::gtm_model, hr_model::hr_model},
    notifications::slack::slack_notifications,
    observability::gtm_signals::gtm_signals,
    processors::lead_qualification::lead_qualification,
    sandboxes::report_builder::report_builder,
    steps::internal_draft::internal_draft,
    storage::primary::primary_storage,
    tables::{lead_qualifications::lead_qualifications, leads::leads},
    tools::qualify_lead::qualify_lead,
    triggers::{
        daily_capacity::daily_capacity, discount_request::discount_request,
        gtm_webhook::gtm_webhook, lead_import::lead_import, notification_test::notification_test,
    },
    workflows::{
        batch_follow_up::batch_follow_up, capacity_plan::capacity_plan,
        demo_follow_up::demo_follow_up, discount_review::discount_review, gtm_flow::gtm_flow,
        hr_flow::hr_flow, lead_audit::lead_audit, lead_intake::lead_intake,
        lead_qualification_report::lead_qualification_report,
    },
    workspaces::lead_reports::lead_reports,
};
#[allow(unused_imports)]
use super::{
    channels::replies as _, fixtures::inputs as _, fixtures::offline as _,
    model_profiles::defaults as _, processors::verified_follow_up as _, settings::agents as _,
};
use crate::deployment::constants::*;
use agent360_sdk::{Result, builtins};
pub(crate) fn inventory() -> Result<agent360_sdk::ProjectBuilder> {
    Ok(agent360_sdk::project! { APPLICATION_KEY;
        // Explicit SDK selections. Selection alone grants no access.
        step(builtins::CONDITIONAL);
        step(builtins::PARALLEL);
        step(builtins::COLLECT);
        step(builtins::FOR_EACH);
        step(builtins::ITERATE);
        step(builtins::CALL_AGENT);
        step(builtins::REPLY);
        step(builtins::NOTIFY_GROUP);
        trigger(builtins::CRON);
        trigger(builtins::USER_MESSAGE);
        trigger(builtins::USER_ACTION);
        trigger(builtins::WEBHOOK);

        // Project components.
        observability(gtm_signals);
        model_profile(gtm_model);
        model_profile(hr_model);
        model_profile(flash_lite);
        model_profile(flash);
        memory(gtm_memory);
        memory(hr_memory);
        tool(qualify_lead);
        processor(lead_qualification);
        agent(gtm);
        agent(hr);
        step(internal_draft);
        workflow(gtm_flow);
        workflow(hr_flow);
        workflow(lead_intake);
        workflow(lead_qualification_report);
        workflow(demo_follow_up);
        workflow(batch_follow_up);
        workflow(capacity_plan);
        workflow(lead_audit);
        workflow(discount_review);

        // Channel installation, routes and project-specific policy.
        channel(web);
        channel(slack);

        trigger(daily_capacity);
        trigger(gtm_webhook);
        trigger(lead_import);
        trigger(discount_request);
        trigger(notification_test);
        notification(slack_notifications);

        triggered_workflow(daily_capacity => capacity_plan);
        triggered_workflow(gtm_webhook => gtm_flow);
        triggered_workflow(lead_import => lead_audit);
        triggered_workflow(discount_request => discount_review);

        // Runtime resources and editable settings.
        storage(primary_storage);
        data_table(leads);
        data_table(lead_qualifications);
        workspace(lead_reports);
        sandbox(report_builder);
    })
}
