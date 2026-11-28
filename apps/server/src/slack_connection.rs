//! Resolve the host-selected process environment for a Slack integration.
use crate::{
    http::SlackIngressSettings, slack_web::SlackWebDelivery, socket_mode::SocketModeConfig,
};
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
        self.required("SIGNING_SECRET", "signed Slack HTTP ingress")
    }

    pub fn socket_mode(
        &self,
        surface: impl Into<String>,
        agent: impl Into<String>,
    ) -> Result<SocketModeConfig> {
        let config = SocketModeConfig {
            app_token: self.required("APP_TOKEN", "Slack Socket Mode")?,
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
        let token = self.required("BOT_TOKEN", "Slack installation discovery and replies")?;
        let delivery = SlackWebDelivery::discover(store, application, surface, token)?;
        delivery.pin_installation()?;
        Ok(delivery)
    }

    fn delivery_once(
        &self,
        store: Arc<dyn StateStore>,
        application: &str,
        surface: &str,
        credentials: &mut BTreeSet<(&'static str, [u8; 32])>,
    ) -> Result<SlackWebDelivery> {
        let token = self.required("BOT_TOKEN", "Slack installation discovery and replies")?;
        unique_credential(credentials, "bot token", &token)?;
        let delivery = SlackWebDelivery::discover(store, application, surface, token)?;
        if let Some(bot_user) = delivery.bot_user() {
            let identity = serde_json::json!([delivery.workspace(), bot_user]).to_string();
            unique_credential(credentials, "installed bot identity", &identity)?;
        }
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

use crate::slack_manifest::SlackManifestConfig;
use agent360_core::RunStore;
use agent360_sdk::{Agent360Harness, ChatSurface, Trigger};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

/// A named Slack connection. Its surface scopes member links and reply delivery.
pub struct SlackConnection {
    pub surface: String,
    pub mode: SlackConnectionMode,
    pub env_prefix: Option<String>,
    /// HTTPS origin for HTTP manifest exports. Socket Mode does not need one.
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
            SlackConnectionMode::HttpEvents => "SIGNING_SECRET",
            SlackConnectionMode::SocketMode => "APP_TOKEN",
        };
        Ok([
            format!("{prefix}BOT_TOKEN"),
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

#[derive(Default)]
pub struct SlackConnections {
    agents: BTreeMap<String, SlackConnection>,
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

    pub(crate) fn validate<S: RunStore>(
        &self,
        app: &Agent360Harness<'_, S>,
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
            if !app.has_chat_binding(key, &connection.surface, trigger) {
                return Err(Error(
                    "agent Slack connection requires an enabled surface and message binding".into(),
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn resolve(
        self,
        store: Arc<dyn StateStore>,
        application: &str,
    ) -> Result<ResolvedSlackConnections> {
        let mut entries = BTreeMap::new();
        let mut sockets = Vec::new();
        let mut credentials = BTreeSet::new();
        for (key, connection) in self.agents {
            let prefix = connection.prefix(application, &key)?;
            let env = SlackConnectionEnv::new(&prefix);
            let origin = connection.public_base_url.or_else(|| {
                std::env::var(format!("{prefix}PUBLIC_BASE_URL"))
                    .ok()
                    .filter(|value| !value.trim().is_empty())
            });
            let surface = connection.surface;
            let manifest = match connection.mode {
                SlackConnectionMode::HttpEvents => origin
                    .as_deref()
                    .map(|url| SlackManifestConfig::http_events(&surface, &key, url))
                    .transpose()?,
                SlackConnectionMode::SocketMode => {
                    Some(SlackManifestConfig::socket_mode(&surface, &key))
                }
            };
            let ingress = if connection.preview {
                None
            } else {
                match connection.mode {
                    SlackConnectionMode::HttpEvents => {
                        let secret = env.signing_secret()?;
                        unique_credential(&mut credentials, "HTTP signing secret", &secret)?;
                        let delivery = Arc::new(env.delivery_once(
                            store.clone(),
                            application,
                            &surface,
                            &mut credentials,
                        )?);
                        Some(SlackIngressSettings::http_events(
                            &surface, &key, secret, delivery,
                        )?)
                    }
                    SlackConnectionMode::SocketMode => {
                        let config = env.socket_mode(&surface, &key)?;
                        unique_credential(
                            &mut credentials,
                            "Socket Mode app token",
                            &config.app_token,
                        )?;
                        let delivery: Arc<dyn crate::slack::SlackDelivery> =
                            Arc::new(env.delivery_once(
                                store.clone(),
                                application,
                                &surface,
                                &mut credentials,
                            )?);
                        sockets.push((config, delivery));
                        None
                    }
                }
            };
            entries.insert(
                key,
                ResolvedSlackConnection {
                    surface,
                    manifest,
                    ingress,
                },
            );
        }
        Ok(ResolvedSlackConnections { entries, sockets })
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

pub(crate) struct ResolvedSlackConnection {
    pub(crate) surface: String,
    pub(crate) manifest: Option<SlackManifestConfig>,
    pub(crate) ingress: Option<SlackIngressSettings>,
}

#[derive(Default)]
pub(crate) struct ResolvedSlackConnections {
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
        let sales = SlackConnection::new("sales-slack", SlackConnectionMode::HttpEvents);
        assert_eq!(
            sales.required_environment("sales-demo", "sales").unwrap(),
            [
                "AGENT360_SLACK_SALES_DEMO__SALES_BOT_TOKEN",
                "AGENT360_SLACK_SALES_DEMO__SALES_SIGNING_SECRET"
            ]
        );
        assert!(SlackConnection::environment_prefix("sales_demo", "sales").is_err());
        assert_ne!(
            SlackConnection::environment_prefix("sales", "demo-sales").unwrap(),
            SlackConnection::environment_prefix("sales-demo", "sales").unwrap()
        );
        let mut credentials = BTreeSet::new();
        unique_credential(&mut credentials, "bot token", "fixture").unwrap();
        assert!(unique_credential(&mut credentials, "bot token", "fixture").is_err());
    }
}
