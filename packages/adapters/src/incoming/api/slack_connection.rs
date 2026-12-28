//! Resolve the host-selected process environment for a Slack integration.
use crate::constants::{
    SLACK_APP_TOKEN_ENV, SLACK_BOT_TOKEN_ENV, SLACK_PUBLIC_BASE_URL_ENV, SLACK_SIGNING_SECRET_ENV,
};
use crate::incoming::api::{http::SlackIngressSettings, socket_mode::SocketModeConfig};
use crate::outgoing::slack_web::SlackWebDelivery;
use agent360_core::{Error, Result, StateStore};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SlackConnectionMode {
    HttpEvents,
    SocketMode,
}

pub struct SlackConnectionEnv<'a> {
    prefix: &'a str,
}

impl<'a> SlackConnectionEnv<'a> {
    /// Use a dedicated prefix per connection as needed, such as `SALES_SLACK_`.
    pub fn new(prefix: &'a str) -> Self {
        Self { prefix }
    }

    pub fn signing_secret(&self) -> Result<String> {
        self.required(SLACK_SIGNING_SECRET_ENV, "signed Slack HTTP ingress")
    }

    pub fn socket_mode(
        &self,
        surface: impl Into<String>,
        agent: impl Into<String>,
    ) -> Result<SocketModeConfig> {
        let config = SocketModeConfig {
            app_token: self.required(SLACK_APP_TOKEN_ENV, "Slack Socket Mode")?,
            surface: surface.into(),
            agent: agent.into(),
        };
        config.validate()?;
        Ok(config)
    }

    pub fn delivery(
        &self,
        store: Arc<dyn StateStore>,
        application: &str,
        surface: &str,
    ) -> Result<SlackWebDelivery> {
        let token = self.required(
            SLACK_BOT_TOKEN_ENV,
            "Slack installation discovery and replies",
        )?;
        let delivery = SlackWebDelivery::discover(store, application, surface, token)?;
        delivery.pin_installation()?;
        Ok(delivery)
    }

    fn required(&self, suffix: &str, purpose: &str) -> Result<String> {
        let name = format!("{}{suffix}", self.prefix);
        std::env::var(&name)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| Error(format!("set {name} for {purpose}")))
    }
}

use crate::incoming::api::slack_manifest::SlackManifestConfig;
use agent360_application::{
    Application, ChatSurface, Trigger,
    settings::{EnvField, SecretString},
};
use agent360_core::RunStore;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// A named Slack connection. Its surface scopes member links and reply delivery.
pub struct SlackConnection {
    pub surface: String,
    pub mode: SlackConnectionMode,
    pub env_prefix: Option<String>,
    /// HTTPS origin for callback metadata. Optional in Socket Mode.
    pub public_base_url: Option<String>,
    /// Generate a manifest without connecting to Slack or loading credentials.
    pub preview: bool,
}

impl SlackConnection {
    pub fn new(surface: impl Into<String>, mode: SlackConnectionMode) -> Self {
        Self {
            surface: surface.into(),
            mode,
            env_prefix: None,
            public_base_url: None,
            preview: false,
        }
    }

    pub fn environment_prefix(application: &str, connection: &str) -> Result<String> {
        fn namespace(key: &str) -> Result<String> {
            if key.split('-').any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            }) {
                return Err(Error("use lowercase kebab-case keys for implicit Slack environment names, or configure an explicit prefix".into()));
            }
            Ok(key.replace('-', "_").to_ascii_uppercase())
        }
        Ok(format!(
            "AGENT360_SLACK_{}__{}_",
            namespace(application)?,
            namespace(connection)?
        ))
    }

    pub fn required_environment(&self, application: &str, connection: &str) -> Result<[String; 2]> {
        let prefix = self.prefix(application, connection)?;
        let transport_key = match self.mode {
            SlackConnectionMode::HttpEvents => SLACK_SIGNING_SECRET_ENV,
            SlackConnectionMode::SocketMode => SLACK_APP_TOKEN_ENV,
        };
        Ok([
            format!("{prefix}{SLACK_BOT_TOKEN_ENV}"),
            format!("{prefix}{transport_key}"),
        ])
    }

    fn prefix(&self, application: &str, connection: &str) -> Result<String> {
        match self.env_prefix.as_ref() {
            Some(prefix) => Ok(prefix.clone()),
            None => Self::environment_prefix(application, connection),
        }
    }
}

/// Fields declared by the Slack adapter for a single application and agent.
pub struct SlackSettingFields {
    pub bot_token: EnvField<SecretString>,
    pub signing_secret: EnvField<SecretString>,
    pub app_token: EnvField<SecretString>,
    pub public_origin: EnvField<String>,
}

impl SlackSettingFields {
    pub fn new(prefix: &str) -> Self {
        Self {
            bot_token: EnvField::secret(
                format!("{prefix}{SLACK_BOT_TOKEN_ENV}"),
                "Installed Slack bot token for this agent.",
                |value| {
                    value
                        .strip_prefix("xoxb-")
                        .is_some_and(|rest| !rest.trim().is_empty())
                },
            ),
            signing_secret: EnvField::secret(
                format!("{prefix}{SLACK_SIGNING_SECRET_ENV}"),
                "Slack signing secret for this agent.",
                |value| !value.trim().is_empty(),
            ),
            app_token: EnvField::secret(
                format!("{prefix}{SLACK_APP_TOKEN_ENV}"),
                "Slack app token with connections:write.",
                |value| {
                    value
                        .strip_prefix("xapp-")
                        .is_some_and(|rest| !rest.trim().is_empty())
                },
            ),
            public_origin: EnvField::new(
                format!("{prefix}{SLACK_PUBLIC_BASE_URL_ENV}"),
                "Public HTTPS origin for Slack callbacks.",
                |value| {
                    SlackManifestConfig::http_events("", "", value)
                        .ok()
                        .map(|_| value.to_owned())
                },
            )
            .validate_override_with(|value| {
                SlackManifestConfig::http_events("", "", value).is_ok()
            }),
        }
    }
}

/// Typed installation settings supplied by a host or the standard launcher.
pub enum SlackCredentials {
    Preview,
    Http {
        bot_token: SecretString,
        signing_secret: SecretString,
    },
    Socket {
        bot_token: SecretString,
        app_token: SecretString,
    },
}

impl SlackCredentials {
    fn validate(&self, seen: &mut BTreeSet<(&'static str, [u8; 32])>) -> Result<()> {
        match self {
            Self::Preview => Ok(()),
            Self::Http {
                bot_token,
                signing_secret,
            } => {
                unique_credential(seen, "bot token", bot_token.expose())?;
                unique_credential(seen, "HTTP signing secret", signing_secret.expose())
            }
            Self::Socket {
                bot_token,
                app_token,
            } => {
                unique_credential(seen, "bot token", bot_token.expose())?;
                unique_credential(seen, "Socket Mode app token", app_token.expose())
            }
        }
    }
}

#[derive(Default)]
pub struct SlackConnections {
    agents: BTreeMap<String, SlackConnection>,
    credentials: BTreeMap<String, SlackCredentials>,
}

impl SlackConnections {
    /// Attach exactly one Slack app to a registered agent.
    pub fn add_agent(
        &mut self,
        agent: impl Into<String>,
        connection: SlackConnection,
    ) -> Result<()> {
        let key = agent.into();
        if key.trim().is_empty() || self.agents.contains_key(&key) {
            return Err(Error("blank or duplicate agent Slack connection".into()));
        }
        self.agents.insert(key, connection);
        Ok(())
    }

    pub fn add_configured_agent(
        &mut self,
        agent: impl Into<String>,
        connection: SlackConnection,
        credentials: SlackCredentials,
    ) -> Result<()> {
        if !matches!(
            (connection.mode, connection.preview, &credentials),
            (_, true, SlackCredentials::Preview)
                | (
                    SlackConnectionMode::HttpEvents,
                    false,
                    SlackCredentials::Http { .. }
                )
                | (
                    SlackConnectionMode::SocketMode,
                    false,
                    SlackCredentials::Socket { .. }
                )
        ) {
            return Err(Error(
                "Slack credentials do not match the connection mode".into(),
            ));
        }
        let agent = agent.into();
        self.add_agent(agent.clone(), connection)?;
        self.credentials.insert(agent, credentials);
        Ok(())
    }

    /// Reject reuse of explicitly configured credentials before connecting.
    pub fn validate_credentials(&self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for credentials in self.credentials.values() {
            credentials.validate(&mut seen)?;
        }
        Ok(())
    }

    pub(crate) fn validate<S: RunStore>(
        &self,
        app: &Application<'_, S>,
        trigger: &str,
    ) -> Result<()> {
        if !matches!(app.trigger(trigger)?, Trigger::UserMessage) {
            return Err(Error(
                "Slack connections require a user-message trigger".into(),
            ));
        }
        let mut surfaces = BTreeSet::new();
        let mut prefixes = BTreeSet::new();
        for (key, connection) in &self.agents {
            if key.trim().is_empty()
                || !surfaces.insert(&connection.surface)
                || app.surface(&connection.surface)? != &ChatSurface::Slack
            {
                return Err(Error(
                    "each named Slack connection requires its own registered Slack surface".into(),
                ));
            }
            let prefix = connection.prefix(app.application_key(), key)?;
            if prefix.is_empty()
                || !prefix.ends_with('_')
                || !prefix
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                || !prefixes.insert(prefix)
            {
                return Err(Error(
                    "each Slack connection requires a unique valid environment prefix".into(),
                ));
            }
            app.agent_definition(key)?;
            if !app.has_chat_triggered_workflow(key, &connection.surface, trigger) {
                return Err(Error(
                    "agent Slack connection requires an enabled surface and user-message triggered workflow".into(),
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn resolve(
        mut self,
        store: Arc<dyn StateStore>,
        application: &str,
    ) -> Result<ResolvedSlackConnections> {
        let mut entries = BTreeMap::new();
        let mut sockets = Vec::new();
        let mut notifications = Vec::new();
        let mut credentials = BTreeSet::new();
        let mut settings = Vec::new();
        for (key, connection) in self.agents {
            let prefix = connection.prefix(application, &key)?;
            let (origin, resolved) = match self.credentials.remove(&key) {
                Some(resolved) => (connection.public_base_url, resolved),
                None => {
                    let env = SlackConnectionEnv::new(&prefix);
                    let origin = connection.public_base_url.or_else(|| {
                        std::env::var(format!("{prefix}{SLACK_PUBLIC_BASE_URL_ENV}"))
                            .ok()
                            .filter(|value| !value.trim().is_empty())
                    });
                    let resolved = if connection.preview {
                        SlackCredentials::Preview
                    } else {
                        let bot_token = SecretString::new(env.required(
                            SLACK_BOT_TOKEN_ENV,
                            "Slack installation discovery and replies",
                        )?);
                        match connection.mode {
                            SlackConnectionMode::HttpEvents => SlackCredentials::Http {
                                bot_token,
                                signing_secret: SecretString::new(env.signing_secret()?),
                            },
                            SlackConnectionMode::SocketMode => SlackCredentials::Socket {
                                bot_token,
                                app_token: SecretString::new(
                                    env.required(SLACK_APP_TOKEN_ENV, "Slack Socket Mode")?,
                                ),
                            },
                        }
                    };
                    (origin, resolved)
                }
            };
            resolved.validate(&mut credentials)?;
            let surface = connection.surface;
            let manifest = match connection.mode {
                SlackConnectionMode::HttpEvents => origin
                    .as_deref()
                    .map(|url| SlackManifestConfig::http_events(&surface, &key, url))
                    .transpose()?,
                SlackConnectionMode::SocketMode => Some(match origin.as_deref() {
                    Some(origin) => {
                        SlackManifestConfig::socket_mode_with_origin(&surface, &key, origin)?
                    }
                    None => SlackManifestConfig::socket_mode(&surface, &key),
                }),
            };
            settings.push((key, surface, manifest, resolved));
        }
        for (key, surface, manifest, resolved) in settings {
            let mut notification = None;
            let mut discover = |token: SecretString,
                                seen: &mut _|
             -> Result<Arc<SlackWebDelivery>> {
                let delivery = SlackWebDelivery::discover(
                    store.clone(),
                    application,
                    &surface,
                    token.expose().to_owned(),
                )?;
                if let Some(bot_user) = delivery.bot_user() {
                    let identity = serde_json::json!([delivery.workspace(), bot_user]).to_string();
                    unique_credential(seen, "installed bot identity", &identity)?;
                }
                delivery.pin_installation()?;
                let delivery = Arc::new(delivery);
                notification = Some(delivery.clone());
                Ok(delivery)
            };
            let ingress = match resolved {
                SlackCredentials::Preview => None,
                SlackCredentials::Http {
                    bot_token,
                    signing_secret,
                } => Some(SlackIngressSettings::http_events(
                    &surface,
                    &key,
                    signing_secret.expose(),
                    discover(bot_token, &mut credentials)?,
                )?),
                SlackCredentials::Socket {
                    bot_token,
                    app_token,
                } => {
                    let config = SocketModeConfig {
                        app_token: app_token.expose().to_owned(),
                        surface: surface.clone(),
                        agent: key.clone(),
                    };
                    config.validate()?;
                    sockets.push((
                        config,
                        discover(bot_token, &mut credentials)?
                            as Arc<dyn crate::slack::SlackDelivery>,
                    ));
                    None
                }
            };
            let probe = notification.clone();
            if let Some(delivery) = notification {
                notifications.push((
                    key.clone(),
                    surface.clone(),
                    delivery.workspace().to_owned(),
                    delivery as Arc<dyn agent360_core::DeliverySink>,
                ));
            }
            entries.insert(
                key,
                ResolvedSlackConnection {
                    probe,
                    surface,
                    manifest,
                    ingress,
                },
            );
        }
        Ok(ResolvedSlackConnections {
            entries,
            sockets,
            notifications,
        })
    }
}

fn unique_credential(
    seen: &mut BTreeSet<(&'static str, [u8; 32])>,
    kind: &'static str,
    value: &str,
) -> Result<()> {
    if !seen.insert((kind, Sha256::digest(value.as_bytes()).into())) {
        return Err(Error(format!(
            "named Slack connections reuse a {kind}; each agent needs its own Slack app."
        )));
    }
    Ok(())
}

#[derive(Clone)]
pub(crate) struct ResolvedSlackConnection {
    pub(crate) probe: Option<Arc<SlackWebDelivery>>,
    pub(crate) surface: String,
    pub(crate) manifest: Option<SlackManifestConfig>,
    pub(crate) ingress: Option<SlackIngressSettings>,
}

#[derive(Default)]
pub(crate) struct ResolvedSlackConnections {
    pub(crate) notifications: Vec<(String, String, String, Arc<dyn agent360_core::DeliverySink>)>,
    pub(crate) entries: BTreeMap<String, ResolvedSlackConnection>,
    pub(crate) sockets: Vec<(SocketModeConfig, Arc<dyn crate::slack::SlackDelivery>)>,
}

impl ResolvedSlackConnections {
    pub(crate) fn by_surface(&self, surface: &str) -> Option<(&str, &ResolvedSlackConnection)> {
        self.entries
            .iter()
            .find(|(_, connection)| connection.surface == surface)
            .map(|(agent, connection)| (agent.as_str(), connection))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_use_stable_noncolliding_application_and_agent_keys() {
        let gtm = SlackConnection::new("gtm-slack", SlackConnectionMode::HttpEvents);
        assert_eq!(
            gtm.required_environment("gtm-demo", "gtm").unwrap(),
            [
                "AGENT360_SLACK_GTM_DEMO__GTM_BOT_TOKEN",
                "AGENT360_SLACK_GTM_DEMO__GTM_SIGNING_SECRET"
            ]
        );
        assert!(SlackConnection::environment_prefix("gtm_demo", "gtm").is_err());
        assert_ne!(
            SlackConnection::environment_prefix("gtm", "demo-gtm").unwrap(),
            SlackConnection::environment_prefix("gtm-demo", "gtm").unwrap()
        );
        let mut credentials = BTreeSet::new();
        unique_credential(&mut credentials, "bot token", "fixture").unwrap();
        assert!(unique_credential(&mut credentials, "bot token", "fixture").is_err());
    }
}
