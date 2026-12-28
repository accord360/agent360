use super::slack::{self, OfflineDelivery};
use crate::agent360_src::settings::constants::{
    FIXTURE_MEMBER, FIXTURE_WORKSPACE, GTM, HR, SLACK, USER_MESSAGE, WEB,
};
use agent360_sdk::api::slack::{SlackAdapter, SlackMessage};
use agent360_sdk::{Application, IncomingEvent, VerifiedCaller};
use agent360_sdk::{Executor, Result, RunStore};

pub(crate) fn run<S: RunStore>(mut app: Application<'_, S>, caller: &VerifiedCaller) -> Result<()> {
    slack::bind_fixture(&app, caller)?;
    // Optional escape hatch, deliberately separate from ordinary app configuration.
    app.register_executor("gtm-note", GtmNote)?;
    println!("Agent360 GTM agents application (configured model provider)");
    for component in app.components() {
        println!("  {} ({:?})", component.key, component.kind);
    }
    let request = "Our Rust team repeats completed import steps after a failure. How would we pilot Agent360?";
    println!("Direct GTM invocation: {}", app.get(GTM)?.execute(request)?);
    println!(
        "{}",
        app.invoke("gtm-note", "Prepare a workflow recovery pilot agenda.")?
    );
    let tracked = app.dispatch(
        IncomingEvent {
            trigger: USER_MESSAGE.into(),
            event_id: "web-demo".into(),
            target: Some(GTM.into()),
            surface: Some(WEB.into()),
            thread: Some("web-demo".into()),
            conversation: None,
            payload: serde_json::json!(request),
        },
        caller,
        None,
    )?;
    println!(
        "Web workflow {}: {:?}",
        tracked.run.workflow, tracked.run.status
    );
    let slack = SlackAdapter {
        surface: SLACK.into(),
        trigger: USER_MESSAGE.into(),
    }
    .handle(
        &app,
        SlackMessage {
            message_ts: None,
            event_id: "slack-demo".into(),
            team: FIXTURE_WORKSPACE.into(),
            external_user: FIXTURE_MEMBER.into(),
            channel: "demo-channel".into(),
            thread: "demo-thread".into(),
            agent: GTM.into(),
            content: serde_json::json!(request),
        },
        caller,
        None,
        &OfflineDelivery::default(),
    )?;
    println!(
        "Slack uses the same workflow {}: {:?}",
        slack.run.workflow, slack.run.status
    );
    let hr = app.dispatch(
        IncomingEvent {
            trigger: USER_MESSAGE.into(),
            event_id: "hr-demo".into(),
            target: Some(HR.into()),
            surface: Some(WEB.into()),
            thread: Some("hr-demo".into()),
            conversation: None,
            payload: serde_json::json!("What is the leave policy?"),
        },
        caller,
        None,
    )?;
    println!(
        "Same trigger, addressed HR workflow {}: {:?}",
        hr.run.workflow, hr.run.status
    );
    Ok(())
}

/// Independent core executor: creates a local internal note, without a model loop.
struct GtmNote;
impl Executor for GtmNote {
    fn execute(&self, input: &str) -> Result<String> {
        Ok(format!("Internal GTM note: {input}"))
    }
}
