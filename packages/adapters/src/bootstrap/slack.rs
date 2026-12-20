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
