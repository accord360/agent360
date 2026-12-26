//! Bind the portable project to deployment adapters and retain older release plans.
use crate::agent360_src::{
    models::gemini_flash::{DEFAULT_GEMINI_MODEL, GEMINI_PROFILE, Models},
    notifications,
    project::project,
    workflows,
};
use crate::constants::*;
use agent360_sdk::{
    ApplicationDefinition, Error, IdentityPolicy, LaunchConfig, Result, SlackAgent, SlackFixture,
    VerifiedCaller,
    settings::{EnvField, Requirement, SecretString},
};
#[cfg(test)]
use agent360_sdk::{ModelProvider, Thinking, ThinkingLevel, Trigger, TriggeredWorkflow};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelMode {
    Fixture,
    Gemini,
}

pub(crate) fn definition() -> Result<ApplicationDefinition> {
    let mode = EnvField::new(
        "AGENT360_EXAMPLE_MODEL_PROVIDER",
        "Choose fixture for offline runs or gemini for live GTM and HR models.",
        |value| match value {
            "fixture" => Some(ModelMode::Fixture),
            "gemini" => Some(ModelMode::Gemini),
            _ => None,
        },
    )
    .with_default("fixture");
    let model = EnvField::new(
        "AGENT360_EXAMPLE_MODEL",
        "Gemini model ID; defaults to the low-cost stable Flash-Lite model.",
        |value| {
            (!value.is_empty()
                && value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.')))
            .then(|| value.to_owned())
        },
    )
    .with_default(DEFAULT_GEMINI_MODEL);
    let key = EnvField::secret(
        "GEMINI_API_KEY",
        "Gemini Developer API credential; never put this in model messages.",
        |value| !value.trim().is_empty() && !value.contains(['\r', '\n']),
    );
    let selected_mode = mode.clone();
    let selected_model = model.clone();
    let selected_key = key.clone();
    let timeout = EnvField::new(
        "AGENT360_EXAMPLE_RUN_TIMEOUT_MS",
        "Root run time limit in milliseconds; 0 disables the default deadline.",
        |value| value.parse::<u64>().ok().map(|ms| (ms > 0).then_some(ms)),
    )
    .with_default("120000");
    let selected_timeout = timeout.clone();
    let repository = EnvField::new(
        "AGENT360_LOCAL_REPOSITORY",
        "Stable repository identity for linked GTM builds.",
        |value| {
            agent360_sdk::git::Build::validate_project(APPLICATION_KEY, value, ".", None)
                .ok()
                .map(|_| value.to_owned())
        },
    )
    .with_default("accord360/agent360");
    let selected_repository = repository.clone();
    let approval = EnvField::new(
        "AGENT360_EXAMPLE_REQUIRE_GTM_APPROVAL",
        "Require demo-owner approval before answering in the GTM workflow.",
        |value| value.parse().ok(),
    )
    .with_default("false");
    let setting = approval.clone();
    let owner = VerifiedCaller::new(DEMO_OWNER)?;
    let trusted_owner = owner.clone();
    let identity = IdentityPolicy::new()
        .with_local_caller(owner.clone())
        .with_demo_bearer(owner.clone(), SecretString::new(DEFAULT_TOKEN))
        // This local demo trusts its operator to verify the external member ID.
        .with_slack_link_policy(move |agent, _member| {
            if agent != GTM {
                return Err(Error(
                    "only the GTM Slack app supports member linking".into(),
                ));
            }
            Ok(trusted_owner.clone())
        });
    use crate::agent360_src::project::ENABLE_QUALIFICATION_REPORT;
    let image = EnvField::new(
        "AGENT360_EXAMPLE_REPORT_IMAGE",
        "Pinned local Python renderer image digest.",
        |s| {
            s.strip_prefix("sha256:")
                .filter(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(|_| s.to_owned())
        },
    );
    let provision = EnvField::new(
        "AGENT360_EXAMPLE_REPORT_PROVISION",
        "Authorize initial schema registration for the opted-in report.",
        |s| s.parse::<bool>().ok(),
    );
    let selected_image = image.clone();
    let initialize = provision.clone();
    let mut app = ApplicationDefinition::with_resources(
        APPLICATION_KEY,
        move |settings, config, services, workspace| {
            let models = match settings.require(&selected_mode)? {
                ModelMode::Fixture => Models::Fixture,
                ModelMode::Gemini => Models::Gemini {
                    provider: Arc::new(agent360_providers::GeminiProvider::new(
                        agent360_providers::ApiKey::new(settings.require(&selected_key)?.expose())?,
                    )?),
                    model: settings.require(&selected_model)?.clone(),
                },
            };
            let resources = if ENABLE_QUALIFICATION_REPORT {
                Some(workflows::lead_qualification_report::Resources::deployed(
                    services,
                    workspace,
                    settings.require(&selected_image)?,
                    settings.get(&initialize).copied().unwrap_or(false),
                )?)
            } else {
                None
            };
            configure_runtime(
                config,
                resources,
                settings.get(&setting).copied().unwrap_or_default(),
                models,
            )?;
            config.runtime.run_timeout_ms = *settings.require(&selected_timeout)?;
            config.runtime.local_source = Some(agent360_sdk::LocalSource {
                repository: settings.require(&selected_repository)?.clone(),
                root: "apps/examples/gtm-agents".into(),
                evidence: agent360_sdk::git::Evidence::parse(env!("AGENT360_GIT_EVIDENCE")),
            });
            Ok(())
        },
    )
    .with_environment_prefix(ENVIRONMENT_PREFIX)
    .with_listen_address(([127, 0, 0, 1], 3600).into())
    .with_identity(identity)
    .with_storage_plan(
        project(&Models::Fixture, false)?
            .storage_plan()
            .ok_or_else(|| Error("GTM storage policy is missing".into()))?,
    )
    .with_demo(demo::run)
    .with_slack(vec![SlackAgent::new(GTM, SLACK)])
    .with_slack_fixture(SlackFixture {
        agent: GTM.into(),
        workspace: FIXTURE_WORKSPACE.into(),
        member: FIXTURE_MEMBER.into(),
        caller: owner,
        delivery: Arc::new(slack::OfflineDelivery::default()),
    });
    if ENABLE_QUALIFICATION_REPORT {
        app.settings()
            .declare("Report sandbox", &image, Requirement::Required)?;
        app.settings()
            .declare("Report tables", &provision, Requirement::Optional)?;
    }
    app.settings()
        .selector("Model provider", &mode, Requirement::Optional)?;
    app.settings()
        .declare("Run control", &timeout, Requirement::Optional)?;
    app.settings()
        .declare("Project source", &repository, Requirement::Optional)?;
    let when_gemini = || Requirement::When {
        active: vec![GEMINI_PROFILE.into()],
        required: vec![GEMINI_PROFILE.into()],
        condition: "Required when AGENT360_EXAMPLE_MODEL_PROVIDER=gemini.".into(),
    };
    app.settings()
        .declare("Model provider", &model, when_gemini())?;
    app.settings()
        .declare("Model provider", &key, when_gemini())?;
    app.select_profile(move |settings, profile| {
        if settings.get(&mode) == Some(&ModelMode::Gemini) {
            profile.enable(GEMINI_PROFILE);
        }
    });
    app.api_flag("GTM workflow", APPROVAL_FLAG, approval)?;
    Ok(app)
}

pub(crate) fn compiled_hashes() -> Result<std::collections::BTreeMap<String, String>> {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/digests.json")))
        .map_err(|_| Error("invalid compiled source evidence".into()))
}

#[cfg(test)]
fn configure(config: &mut LaunchConfig, require_approval: bool, models: Models) -> Result<()> {
    configure_runtime(config, None, require_approval, models)
}
fn configure_runtime(
    config: &mut LaunchConfig,
    resources: Option<workflows::lead_qualification_report::Resources>,
    require_approval: bool,
    models: Models,
) -> Result<()> {
    let live = matches!(models, Models::Gemini { .. });
    let project = project(&models, require_approval)?;
    let sources = project.compiled_sources(&compiled_hashes()?)?;
    let reporting = resources.is_some();
    let project = if let Some(resources) = resources {
        crate::agent360_src::project::declare_bound(
            &models,
            require_approval,
            true,
            Some(resources),
        )?
    } else {
        project
    };
    let mut staged = project.bind_launch_storage(config)?;
    staged.runtime.test_scenarios.insert(
        crate::constants::GTM.into(),
        crate::agent360_src::settings::inputs::qualification(),
    );
    staged.runtime.studio_tests = crate::agent360_src::settings::inputs::examples();
    if reporting {
        staged.runtime.ready_tables.extend(
            sources
                .references
                .get(&format!(
                    "workflow/{}",
                    workflows::lead_qualification_report::ID
                ))
                .into_iter()
                .flatten()
                .filter(|id| id.starts_with("table/"))
                .cloned(),
        );
    }
    staged.runtime.project_sources = Some(sources);
    let base = match (live, require_approval) {
        (true, true) => "gtm-agents-gemini-approval",
        (true, false) => "gtm-agents-gemini",
        (false, true) => "gtm-agents-demo-approval",
        (false, false) => "gtm-agents-demo",
    };
    staged.runtime.release = format!("{base}-v4");
    recovery(&mut staged, base, require_approval)?;
    *config = staged;
    Ok(())
}

fn recovery(config: &mut LaunchConfig, base: &str, require_approval: bool) -> Result<()> {
    let previous = format!("{base}-v1");
    let v2 = format!("{base}-v2");
    let v3 = format!("{base}-v3");
    config.recovery.push((
        previous.clone(),
        workflows::gtm_flow::previous(require_approval)?,
    ));
    config
        .recovery
        .push((previous.clone(), workflows::hr_flow::previous()?));
    config
        .generation_only
        .push(workflows::gtm_flow::generate(require_approval)?);
    config.generation_only.push(workflows::hr_flow::generate()?);
    notifications::slack::recover(config, &previous, &v2)?;
    // Older agents used the tool directly. Only a persisted checkpoint can resolve this path.
    for release in [&previous, &v2, &v3] {
        let (name, tool) = crate::agent360_src::tools::qualify_lead::register();
        config
            .runtime
            .selected
            .prior_tools
            .insert((release.clone(), name), tool);
    }
    config.retired_generation.extend(
        config
            .generation_only
            .iter()
            .map(|graph| (v2.clone(), graph.clone())),
    );
    config.retired_generation.extend(
        config
            .generation_only
            .iter()
            .map(|g| (v3.clone(), g.clone())),
    );
    for hook in &mut config.notification_webhooks {
        hook.previous
            .push((v3.clone(), format!("sdk.notify-group.{}", hook.trigger)));
    }
    // Unchanged workflows may also have in-flight runs under the previous release.
    for (id, graph) in &config.workflows {
        if id == workflows::qualify_lead::ID {
            continue;
        }
        let old;
        let graph = if id == "lead-intake" {
            old = workflows::lead_intake::previous(require_approval);
            &old
        } else {
            graph
        };
        config.recovery.push((v3.clone(), graph.clone()));
        if id == workflows::lead_qualification_report::ID {
            continue;
        }
        config.recovery.push((v2.clone(), graph.clone()));
        if !config
            .recovery
            .iter()
            .any(|(release, old)| *release == previous && old.id == *id)
        {
            config.recovery.push((previous.clone(), graph.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
fn use_previous_release(config: &mut LaunchConfig) {
    use_retired_release(config, "v1");
}
#[cfg(test)]
fn use_retired_release(config: &mut LaunchConfig, version: &str) {
    let release = config.runtime.release.trim_end_matches("v4").to_owned() + version;
    config.runtime.release = release.clone();
    config.runtime.project_sources = None;
    if version == "v3" {
        for hook in &mut config.notification_webhooks {
            hook.previous.clear();
        }
    } else {
        config.notification_webhooks.clear();
        config
            .triggers
            .push(("notification-test".into(), Trigger::Webhook));
        config.triggered_workflows.push(TriggeredWorkflow {
            trigger: "notification-test".into(),
            target: None,
            workflow: "notification-batch".into(),
            translate: Ok,
        });
    }
    config.workflows = config
        .recovery
        .drain(..)
        .filter(|(r, _)| r == &release)
        .map(|(_, graph)| (graph.id.clone(), graph))
        .collect();
    config
        .tools
        .retain(|(id, _)| id != crate::constants::QUALIFY_LEAD);
    config
        .tools
        .push(crate::agent360_src::tools::qualify_lead::register());
    config.retired_generation.clear();
    if version == "v1" {
        config.generation_only.clear();
    }
}
#[cfg(test)]
#[path = "../tests/support/application.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/support/gemini.rs"]
mod gemini_tests;

#[cfg(test)]
#[path = "../tests/support/progress.rs"]
mod progress_tests;

#[cfg(test)]
#[path = "../tests/support/compatibility.rs"]
mod compatibility;

/// Keep root .env access local to the example. Do not enable model, Slack or
/// database credentials as a side effect of connecting Studio.
pub(crate) fn launch(
    args: Vec<String>,
    selected: Option<&agent360_sdk::workspace::Selection>,
) -> Result<()> {
    use agent360_sdk::settings::{Environment, ProcessEnvironment, SettingOverrides};
    let mut launch = definition()?;
    if let Some(target) = selected {
        launch = launch.with_workspace(agent360_sdk::Workspace {
            project: target.binding.id.clone(),
            ..Default::default()
        });
    }
    let process = ProcessEnvironment;
    #[cfg(unix)]
    if args.first().is_some_and(|arg| arg == "start-api")
        && std::env::var("AGENT360_GTM_PRIVATE_STUDIO").as_deref() == Ok("1")
    {
        if selected.is_some() {
            return Err(Error(
                "the standalone Studio socket cannot be shared by workspace projects".into(),
            ));
        }
        let configured = std::env::var(STUDIO_TOKEN).unwrap_or_default();
        let chat =
            std::env::var("AGENT360_EXAMPLE_TOKEN").unwrap_or_else(|_| DEFAULT_TOKEN.to_owned());
        let token = agent360_sdk::bootstrap::developer::studio_token(
            &configured,
            &chat,
            std::path::Path::new("/studio-state"),
        )?;
        let hint = if configured.is_empty() {
            "retrieve token locally with docker compose --profile gtm-agents exec -T example-gtm-agents-harness cat /studio-state/token"
        } else {
            "custom Studio token active"
        };
        eprintln!("GTM Agents Studio http://127.0.0.1:3000 — {hint}");
        return launch
            .with_studio_socket("/studio-ipc/admin.sock")
            .run_with(
                args,
                &StudioEnvironment {
                    process: &process,
                    token,
                },
                SettingOverrides::default(),
            );
    }
    let local = args.first().is_some_and(|arg| arg == "start-api")
        && args.get(1).is_none_or(|addr| {
            addr.starts_with("--")
                || addr
                    .parse::<std::net::SocketAddr>()
                    .is_ok_and(|addr| addr.ip().is_loopback())
        });
    let token = if local && selected.is_none() && process.get(STUDIO_TOKEN).is_none() {
        local_studio_token(
            &std::env::current_dir().map_err(|_| Error("cannot locate workspace".into()))?,
        )?
    } else {
        None
    };
    launch.run_with(
        args,
        &LocalEnvironment {
            process: &process,
            token,
        },
        SettingOverrides::default(),
    )
}

const STUDIO_TOKEN: &str = "AGENT360_EXAMPLE_STUDIO_TOKEN";
#[cfg(unix)]
struct StudioEnvironment<'a> {
    process: &'a dyn agent360_sdk::settings::Environment,
    token: SecretString,
}
#[cfg(unix)]
impl agent360_sdk::settings::Environment for StudioEnvironment<'_> {
    fn get(&self, name: &str) -> Option<std::ffi::OsString> {
        if name == STUDIO_TOKEN {
            Some(self.token.expose().into())
        } else {
            self.process.get(name)
        }
    }
}
struct LocalEnvironment<'a> {
    process: &'a dyn agent360_sdk::settings::Environment,
    token: Option<SecretString>,
}
impl agent360_sdk::settings::Environment for LocalEnvironment<'_> {
    fn get(&self, name: &str) -> Option<std::ffi::OsString> {
        self.process.get(name).or_else(|| match name {
            STUDIO_TOKEN => self.token.as_ref().map(|token| token.expose().into()),
            _ => None,
        })
    }
}

fn local_studio_token(cwd: &std::path::Path) -> Result<Option<SecretString>> {
    let Some(root) = cwd.ancestors().find(|dir| {
        dir.join("apps/examples/gtm-agents/Cargo.toml").is_file()
            && dir.join("Cargo.toml").is_file()
    }) else {
        return Ok(None);
    };
    let path = root.join(".env");
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error("cannot read the workspace .env".into())),
    };
    let mut token = None;
    for entry in dotenvy::from_read_iter(file) {
        // Parser errors can include the original line and must stay private.
        let (key, value) = entry.map_err(|_| Error("invalid entry in workspace .env".into()))?;
        if key == STUDIO_TOKEN {
            token = (!value.is_empty()).then(|| SecretString::new(value))
        }
    }
    Ok(token)
}

#[cfg(test)]
#[path = "../tests/support/studio_settings.rs"]
mod studio_settings_tests;

// Offline host adapters are never installed as project components.
mod slack {
    use crate::constants::{FIXTURE_MEMBER, FIXTURE_WORKSPACE, SLACK};
    use agent360_sdk::slack::SlackDelivery;
    use agent360_sdk::{Application, VerifiedCaller};
    use agent360_sdk::{Error, Result, RunStore};
    use std::{collections::BTreeSet, sync::Mutex};

    pub(crate) fn bind_fixture<S: RunStore>(
        app: &Application<'_, S>,
        caller: &VerifiedCaller,
    ) -> Result<()> {
        app.bind_surface_user(caller, SLACK, FIXTURE_WORKSPACE, FIXTURE_MEMBER)?;
        Ok(())
    }

    #[derive(Default)]
    pub(crate) struct OfflineDelivery(Mutex<BTreeSet<String>>);
    impl SlackDelivery for OfflineDelivery {
        fn deliver(
            &self,
            channel: &str,
            thread: &str,
            content: &serde_json::Value,
            key: &str,
        ) -> Result<()> {
            if self
                .0
                .lock()
                .map_err(|_| Error("delivery lock".into()))?
                .insert(key.into())
            {
                let _ = (channel, thread, content);
                println!("Mock Slack reply accepted by the local fixture sink");
            }
            Ok(())
        }
    }
}

mod demo {
    use super::slack::{self, OfflineDelivery};
    use crate::constants::{FIXTURE_MEMBER, FIXTURE_WORKSPACE, GTM, HR, SLACK, USER_MESSAGE, WEB};
    use agent360_sdk::api::slack::{SlackAdapter, SlackMessage};
    use agent360_sdk::{Application, IncomingEvent, VerifiedCaller};
    use agent360_sdk::{Executor, Result, RunStore};

    pub(crate) fn run<S: RunStore>(
        mut app: Application<'_, S>,
        caller: &VerifiedCaller,
    ) -> Result<()> {
        slack::bind_fixture(&app, caller)?;
        // Optional escape hatch, deliberately separate from ordinary app configuration.
        app.register_executor("gtm-note", GtmNote)?;
        println!("Agent360 GTM agents application (configured model provider)");
        for component in app.components() {
            println!("  {} ({:?})", component.key, component.kind);
        }
        let request = "Qualify Acme: 30 seats and USD 1200 monthly budget.";
        println!("Direct GTM invocation: {}", app.get(GTM)?.execute(request)?);
        println!(
            "{}",
            app.invoke("gtm-note", "Acme needs a team demo agenda.")?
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
}
