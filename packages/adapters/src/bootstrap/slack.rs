use super::{
    LaunchApp, StorageServices,
    command::{ApiCommand, SlackMode},
    constants::SLACK,
};
use crate::incoming::api::{
    http::{ApiConfig, HeaderMap, IdentityVerifier, SlackIngressSettings, SlackVerifier},
    slack_connection::{
        SlackConnection, SlackConnectionMode, SlackConnections, SlackCredentials,
        SlackSettingFields,
    },
};
use crate::outgoing::slack_web::SlackWebDelivery;
use crate::slack::SlackDelivery;
use agent360_application::{
    VerifiedCaller,
    settings::{Profile, Requirement, Resolution, ResolvedSettings, SettingsCatalog},
};
use agent360_core::{Error, Result};
use std::{collections::BTreeSet, sync::Arc};

pub struct SlackAgent {
    pub agent: String,
    pub surface: String,
    pub mode: Option<SlackConnectionMode>,
    pub environment_prefix: Option<String>,
}

impl SlackAgent {
    pub fn new(agent: impl Into<String>, surface: impl Into<String>) -> Self {
        Self {
            agent: agent.into(),
            surface: surface.into(),
            mode: None,
            environment_prefix: None,
        }
    }
}

/// Explicitly enabled local fixture identity and sink.
pub struct SlackFixture {
    pub agent: String,
    pub workspace: String,
    pub member: String,
    pub caller: VerifiedCaller,
    pub delivery: Arc<dyn SlackDelivery>,
}

pub(crate) struct SlackSettings {
    connections: Vec<Connection>,
}

struct Connection {
    agent: String,
    surface: String,
    prefix: String,
    mode: Option<SlackConnectionMode>,
    fields: SlackSettingFields,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Activation {
    Http,
    HttpPreview,
    Socket,
    SocketPreview,
    Link,
}

impl Activation {
    fn label(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::HttpPreview => "http-preview",
            Self::Socket => "socket",
            Self::SocketPreview => "socket-preview",
            Self::Link => "link",
        }
    }

    fn live(self) -> bool {
        matches!(self, Self::Http | Self::Socket)
    }
}

impl SlackSettings {
    pub(crate) fn new(application: &str, agents: Vec<SlackAgent>) -> Result<Self> {
        let mut keys = BTreeSet::new();
        let mut surfaces = BTreeSet::new();
        let mut connections = Vec::new();
        for entry in agents {
            if !keys.insert(entry.agent.clone()) || !surfaces.insert(entry.surface.clone()) {
                return Err(Error(
                    "Slack agents and their Slack surfaces must be unique".into(),
                ));
            }
            let prefix = match entry.environment_prefix {
                Some(prefix) => prefix,
                None => SlackConnection::environment_prefix(application, &entry.agent)?,
            };
            if prefix.is_empty() || !prefix.ends_with('_') {
                return Err(Error(
                    "an explicit Slack environment prefix must end with an underscore".into(),
                ));
            }
            connections.push(Connection {
                fields: SlackSettingFields::new(&prefix),
                agent: entry.agent,
                surface: entry.surface,
                prefix,
                mode: entry.mode,
            });
        }
        Ok(Self { connections })
    }

    pub(crate) fn declare(&self, catalog: &mut SettingsCatalog) -> Result<()> {
        use Activation::*;
        for connection in &self.connections {
            let owner = format!("Slack agent {}", connection.agent);
            let gate = |active: &[Activation], required: &[Activation], condition: &str| {
                Requirement::When {
                    active: active.iter().map(|mode| connection.flag(*mode)).collect(),
                    required: required.iter().map(|mode| connection.flag(*mode)).collect(),
                    condition: condition.into(),
                }
            };
            catalog.declare(
                &owner,
                &connection.fields.bot_token,
                gate(
                    &[],
                    &[Http, Socket, Link],
                    "Required for live HTTP, Socket Mode and member linking.",
                ),
            )?;
            catalog.declare(
                &owner,
                &connection.fields.signing_secret,
                gate(&[], &[Http], "Required for live HTTP Events."),
            )?;
            catalog.declare(
                &owner,
                &connection.fields.app_token,
                gate(&[], &[Socket], "Required for live Socket Mode."),
            )?;
            catalog.declare(&owner, &connection.fields.public_origin,
                gate(&[Http, Socket, SocketPreview], &[HttpPreview], "Required for HTTP manifest preview; optional callback metadata for live HTTP and Socket Mode."))?;
        }
        Ok(())
    }

    pub(crate) fn select(
        &self,
        command: &ApiCommand,
        manifest: Option<SlackConnectionMode>,
        fixture: Option<&SlackFixture>,
        profile: &mut Profile,
        resolution: &mut Resolution,
    ) -> ApiSlack {
        let mut selected = ApiSlack {
            connections: vec![],
            fixture: false,
        };
        if let Some(preview) = manifest
            && (matches!(command.slack, Some(SlackMode::Fixture))
                || matches!(command.slack, Some(SlackMode::Live(mode)) if mode != preview))
        {
            resolution.problem(
                SLACK,
                "--slack-manifest-mode",
                "select off for preview or match the selected live mode",
            );
            return selected;
        }
        let fixture_selected = matches!(command.slack, Some(SlackMode::Fixture))
            || (command.slack.is_none()
                && manifest.is_none()
                && fixture.is_some()
                && self
                    .connections
                    .iter()
                    .all(|connection| connection.mode.is_none()));
        if fixture_selected {
            selected.fixture = fixture.is_some();
            if !selected.fixture {
                resolution.problem(
                    SLACK,
                    "--slack-mode",
                    "no offline Slack fixture is configured",
                );
            }
            return selected;
        }
        for (index, connection) in self.connections.iter().enumerate() {
            let mode = match (command.slack, manifest, connection.mode) {
                (Some(SlackMode::Live(mode)), _, _) => match mode {
                    SlackConnectionMode::HttpEvents => Activation::Http,
                    SlackConnectionMode::SocketMode => Activation::Socket,
                },
                (_, Some(SlackConnectionMode::HttpEvents), _) => Activation::HttpPreview,
                (_, Some(SlackConnectionMode::SocketMode), _) => Activation::SocketPreview,
                (None, None, Some(SlackConnectionMode::HttpEvents)) => Activation::Http,
                (None, None, Some(SlackConnectionMode::SocketMode)) => Activation::Socket,
                _ => continue,
            };
            selected.connections.push((index, mode));
            profile.enable(connection.flag(mode));
        }
        if selected.connections.is_empty()
            && (manifest.is_some() || matches!(command.slack, Some(SlackMode::Live(_))))
        {
            resolution.problem(
                SLACK,
                "--slack-mode",
                "no agent has a declared Slack connection",
            );
        }
        selected
    }

    #[cfg(unix)]
    pub(crate) fn studio_slots(
        &self,
        application: &str,
        directory: std::path::PathBuf,
        keys: std::path::PathBuf,
        selected: Option<&ApiSlack>,
        link: Option<usize>,
        overrides: &mut agent360_application::settings::SettingOverrides,
    ) -> Result<crate::incoming::api::surface_store::Slots> {
        use crate::incoming::api::surface_store::{Slot, Slots};
        use agent360_application::settings::SecretString;
        let mut slots = Slots::new();
        for (index, entry) in self.connections.iter().enumerate() {
            let mut slot = Slot::new(
                directory.clone(),
                keys.clone(),
                application,
                &entry.agent,
                &entry.surface,
            )?;
            slot.host_mode = selected.and_then(|api| {
                api.connections
                    .iter()
                    .find(|(i, _)| *i == index)
                    .and_then(|(_, mode)| mode.live().then_some(mode.label()))
            });
            // Off, preview and fixture never activate saved credentials.
            if (slot.host_mode.is_some() || link == Some(index))
                && let Some(saved) = slot.read()?
                && (slot.host_mode == Some(saved.mode.as_str()) || link == Some(index))
            {
                let fields = &entry.fields;
                overrides.set(&fields.bot_token, SecretString::new(saved.bot_token));
                if link.is_none() {
                    let secret = SecretString::new(saved.secret);
                    match saved.mode.as_str() {
                        "http" => overrides.set(&fields.signing_secret, secret),
                        "socket" => overrides.set(&fields.app_token, secret),
                        _ => return Err(Error("Invalid saved Slack mode".into())),
                    }
                    if !saved.origin.is_empty() {
                        overrides.set(&fields.public_origin, saved.origin);
                    }
                }
                slot.active = Some(saved.revision);
            }
            slots.insert(entry.agent.clone(), slot);
        }
        Ok(slots)
    }

    pub(crate) fn link_profile(&self, agent: Option<&str>, profile: &mut Profile) -> Result<usize> {
        let index = match (agent, self.connections.as_slice()) {
            (None, [_]) => Some(0),
            (Some(agent), _) => self
                .connections
                .iter()
                .position(|entry| entry.agent == agent),
            _ => None,
        }
        .ok_or_else(|| Error("select an agent with a declared Slack connection".into()))?;
        profile.enable(self.connections[index].flag(Activation::Link));
        Ok(index)
    }

    pub(crate) fn authorize_link(
        &self,
        index: usize,
        member: &str,
        policy: &dyn Fn(&str, &str) -> Result<VerifiedCaller>,
    ) -> Result<VerifiedCaller> {
        if member.len() < 2
            || !matches!(member.as_bytes()[0], b'U' | b'W')
            || !member
                .bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        {
            return Err(Error("provide a verified Slack member ID".into()));
        }
        policy(&self.connections[index].agent, member)
    }

    pub(crate) fn link(
        &self,
        index: usize,
        member: &str,
        caller: &VerifiedCaller,
        app: &LaunchApp,
        services: &StorageServices,
        settings: &ResolvedSettings,
    ) -> Result<()> {
        let entry = &self.connections[index];
        if !app.has_chat_triggered_workflow(
            &entry.agent,
            &entry.surface,
            super::constants::USER_MESSAGE,
        ) {
            return Err(Error(
                "linking requires an enabled Slack surface and user-message triggered workflow"
                    .into(),
            ));
        }
        let store = services
            .slack_store
            .clone()
            .ok_or_else(|| Error("Slack state storage is unavailable".into()))?;
        let bot_token = settings.require(&entry.fields.bot_token)?;
        let delivery = SlackWebDelivery::discover(
            store,
            app.application_key(),
            &entry.surface,
            bot_token.expose().to_owned(),
        )?;
        delivery.pin_installation()?;
        app.bind_surface_user(caller, &entry.surface, delivery.workspace(), member)?;
        println!("Linked the verified Slack member to the configured local principal.");
        Ok(())
    }

    pub(crate) fn connections(
        &self,
        selected: &ApiSlack,
        settings: &ResolvedSettings,
    ) -> Result<SlackConnections> {
        let mut connections = SlackConnections::default();
        for &(index, mode) in &selected.connections {
            let entry = &self.connections[index];
            let credentials = match mode {
                Activation::Http => SlackCredentials::Http {
                    bot_token: settings.require(&entry.fields.bot_token)?.clone(),
                    signing_secret: settings.require(&entry.fields.signing_secret)?.clone(),
                },
                Activation::Socket => SlackCredentials::Socket {
                    bot_token: settings.require(&entry.fields.bot_token)?.clone(),
                    app_token: settings.require(&entry.fields.app_token)?.clone(),
                },
                _ => SlackCredentials::Preview,
            };
            let mode_type = match mode {
                Activation::Http | Activation::HttpPreview => SlackConnectionMode::HttpEvents,
                _ => SlackConnectionMode::SocketMode,
            };
            let mut connection = SlackConnection::new(&entry.surface, mode_type);
            connection.preview = !mode.live();
            connection.env_prefix = Some(entry.prefix.clone());
            connection.public_base_url = settings.get(&entry.fields.public_origin).cloned();
            connections.add_configured_agent(&entry.agent, connection, credentials)?;
        }
        connections.validate_credentials()?;
        Ok(connections)
    }

    pub(crate) fn configure_fixture(
        &self,
        api: &mut ApiConfig,
        app: &LaunchApp,
        fixture: &SlackFixture,
    ) -> Result<()> {
        let entry = self
            .connections
            .iter()
            .find(|entry| entry.agent == fixture.agent)
            .ok_or_else(|| Error("fixture agent requires a declared Slack connection".into()))?;
        app.bind_surface_user(
            &fixture.caller,
            &entry.surface,
            &fixture.workspace,
            &fixture.member,
        )?;
        api.http.slack = Some(SlackIngressSettings::fixture(
            &entry.surface,
            &entry.agent,
            Arc::new(FixtureVerifier(api.identity.clone())),
            fixture.delivery.clone(),
        ));
        Ok(())
    }
}

impl Connection {
    fn flag(&self, mode: Activation) -> String {
        format!("slack:{}:{}", self.agent, mode.label())
    }
}

pub(crate) struct ApiSlack {
    connections: Vec<(usize, Activation)>,
    pub(crate) fixture: bool,
}

impl ApiSlack {
    pub(crate) fn live(&self) -> bool {
        self.connections.iter().any(|(_, mode)| mode.live())
    }
    pub(crate) fn configured(&self) -> bool {
        !self.connections.is_empty()
    }
}

struct FixtureVerifier(Arc<dyn IdentityVerifier>);
impl SlackVerifier for FixtureVerifier {
    fn verify(&self, headers: &HeaderMap, _: &[u8]) -> Result<()> {
        self.0.verify(headers).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent360_application::settings::SettingOverrides;
    use std::collections::BTreeMap;

    #[cfg(unix)]
    #[test]
    fn studio_credentials_override_only_the_selected_live_transport() -> Result<()> {
        use crate::incoming::api::surface_store::Bundle;
        use std::{fs, os::unix::fs::DirBuilderExt};
        let root = std::env::temp_dir().join(format!(
            "agent360-startup-{}-{}",
            std::process::id(),
            agent360_core::unix_time_ms()
        ));
        let keys = root.join("keys");
        for dir in [&root, &keys] {
            fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        let slack = SlackSettings::new("demo", vec![SlackAgent::new("sales", "slack")])?;
        let mut catalog = SettingsCatalog::default();
        slack.declare(&mut catalog)?;
        let connect = |mode: Option<Activation>, overrides: &mut SettingOverrides| {
            let selected = ApiSlack {
                fixture: false,
                connections: mode.map(|v| (0, v)).into_iter().collect(),
            };
            slack.studio_slots(
                "demo",
                root.clone(),
                keys.clone(),
                Some(&selected),
                None,
                overrides,
            )
        };
        let slots = connect(None, &mut SettingOverrides::default())?;
        let revision = slots["sales"].save(
            "",
            Bundle {
                revision: String::new(),
                mode: "socket".into(),
                origin: String::new(),
                team: "T1".into(),
                user: "U1".into(),
                bot_token: "xoxb-saved".into(),
                secret: "xapp-saved".into(),
            },
        )?;
        for mode in [
            None,
            Some(Activation::Http),
            Some(Activation::SocketPreview),
        ] {
            let next = connect(mode, &mut SettingOverrides::default())?;
            assert!(next["sales"].active.is_none());
        }
        let mut overrides = SettingOverrides::default();
        let active = connect(Some(Activation::Socket), &mut overrides)?;
        assert_eq!(active["sales"].active.as_ref(), Some(&revision));
        let mut profile = Profile::default();
        let entry = &slack.connections[0];
        profile.enable(entry.flag(Activation::Socket));
        let env = BTreeMap::from([(
            entry.fields.bot_token.name().to_owned(),
            "xoxb-env".to_owned(),
        )]);
        let mut resolution = Resolution::default();
        catalog.resolve_fields(&profile, &env, &overrides, &mut resolution);
        let settings = resolution.finish()?;
        assert!(settings.require(&entry.fields.bot_token)?.expose() == "xoxb-saved");
        assert!(settings.require(&entry.fields.app_token)?.expose() == "xapp-saved");
        assert!(settings.get(&entry.fields.signing_secret).is_none());
        fs::remove_dir_all(root).unwrap();
        Ok(())
    }

    #[test]
    fn mode_requirements_and_credential_isolation_are_checked_without_network() {
        let slack = SlackSettings::new(
            "my-app",
            vec![
                SlackAgent::new("sales", "sales-slack"),
                SlackAgent::new("hr", "hr-slack"),
            ],
        )
        .unwrap();
        let mut catalog = SettingsCatalog::default();
        slack.declare(&mut catalog).unwrap();
        let evaluate = |mode, manifest, env: BTreeMap<String, String>| {
            let command = ApiCommand {
                listen: "127.0.0.1:3600".parse().unwrap(),
                slack: mode,
                manifest,
                flags: BTreeSet::new(),
            };
            let mut profile = Profile::default();
            let mut resolution = Resolution::default();
            let selected = slack.select(&command, manifest, None, &mut profile, &mut resolution);
            catalog.resolve_fields(
                &profile,
                &env,
                &SettingOverrides::default(),
                &mut resolution,
            );
            slack.connections(&selected, &resolution.finish()?)
        };
        let no_values = BTreeMap::new();
        assert!(
            evaluate(
                None,
                Some(SlackConnectionMode::SocketMode),
                no_values.clone()
            )
            .is_ok()
        );
        assert!(evaluate(Some(SlackMode::Off), None, no_values.clone()).is_ok());
        let error = evaluate(
            None,
            Some(SlackConnectionMode::HttpEvents),
            no_values.clone(),
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("AGENT360_SLACK_MY_APP__SALES_PUBLIC_BASE_URL"));
        assert!(!error.contains("BOT_TOKEN"));
        let error = evaluate(
            Some(SlackMode::Live(SlackConnectionMode::HttpEvents)),
            None,
            no_values.clone(),
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("AGENT360_SLACK_MY_APP__SALES_SIGNING_SECRET"));
        assert!(error.contains("AGENT360_SLACK_MY_APP__HR_BOT_TOKEN"));
        assert!(!error.contains("APP_TOKEN"));
        let error = evaluate(
            Some(SlackMode::Live(SlackConnectionMode::SocketMode)),
            None,
            no_values,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("AGENT360_SLACK_MY_APP__SALES_APP_TOKEN"));
        assert!(!error.contains("SIGNING_SECRET"));
        let values = BTreeMap::from([
            (
                "AGENT360_SLACK_MY_APP__SALES_BOT_TOKEN".into(),
                "xoxb-identical-test-token".into(),
            ),
            (
                "AGENT360_SLACK_MY_APP__HR_BOT_TOKEN".into(),
                "xoxb-identical-test-token".into(),
            ),
            (
                "AGENT360_SLACK_MY_APP__SALES_APP_TOKEN".into(),
                "xapp-sales-fixture".into(),
            ),
            (
                "AGENT360_SLACK_MY_APP__HR_APP_TOKEN".into(),
                "xapp-hr-fixture".into(),
            ),
        ]);
        let error = evaluate(
            Some(SlackMode::Live(SlackConnectionMode::SocketMode)),
            None,
            values,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("reuse a bot token"));
        assert!(!error.contains("identical-test-token"));
    }

    #[test]
    fn explicit_aliases_cannot_share_an_environment_namespace() {
        let mut sales = SlackAgent::new("sales", "sales-slack");
        sales.environment_prefix = Some("COLLISION_".into());
        let mut hr = SlackAgent::new("hr", "hr-slack");
        hr.environment_prefix = Some("COLLISION_".into());
        let slack = SlackSettings::new("my-app", vec![sales, hr]).unwrap();
        let error = slack
            .declare(&mut SettingsCatalog::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("COLLISION_BOT_TOKEN"));
        assert!(error.contains("Slack agent sales and Slack agent hr"));
    }
}
