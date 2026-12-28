//! Slack app installation metadata for the selected agent and ingress transport.
use crate::constants;
use agent360_application::Agent;
use agent360_core::{Error, Result};
use reqwest::Url;
use serde_json::{Value, json};

#[derive(Clone)]
pub struct SlackManifestConfig {
    surface: String,
    agent: String,
    mode: Mode,
}
#[derive(Clone)]
enum Mode {
    Http(Url),
    Socket(Option<Url>),
}
impl SlackManifestConfig {
    pub fn http_events(
        surface: impl Into<String>,
        agent: impl Into<String>,
        origin: &str,
    ) -> Result<Self> {
        let url = Url::parse(origin).map_err(|_| invalid_origin())?;
        let public_domain = url.host_str().is_some_and(|host| {
            let host = host.trim_end_matches('.');
            host.contains('.')
                && !host.ends_with(".localhost")
                && !host.ends_with(".local")
                && host.parse::<std::net::IpAddr>().is_err()
        });
        if url.scheme() != "https"
            || !public_domain
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || url.path() != "/"
        {
            return Err(invalid_origin());
        }
        Ok(Self {
            surface: surface.into(),
            agent: agent.into(),
            mode: Mode::Http(url),
        })
    }

    pub fn socket_mode(surface: impl Into<String>, agent: impl Into<String>) -> Self {
        Self {
            surface: surface.into(),
            agent: agent.into(),
            mode: Mode::Socket(None),
        }
    }

    /// Optional HTTPS callback metadata while event transport remains Socket Mode.
    pub fn socket_mode_with_origin(
        surface: impl Into<String>,
        agent: impl Into<String>,
        origin: &str,
    ) -> Result<Self> {
        let mut config = Self::http_events(surface, agent, origin)?;
        if let Mode::Http(url) = config.mode {
            config.mode = Mode::Socket(Some(url));
        }
        Ok(config)
    }

    pub(crate) fn surface(&self) -> &str {
        &self.surface
    }

    pub(crate) fn agent(&self) -> &str {
        &self.agent
    }

    pub(crate) fn origin(&self) -> Option<&str> {
        match &self.mode {
            Mode::Http(url) | Mode::Socket(Some(url)) => Some(url.as_str().trim_end_matches('/')),
            Mode::Socket(None) => None,
        }
    }

    pub(crate) fn is_socket(&self) -> bool {
        matches!(self.mode, Mode::Socket(_))
    }

    pub(crate) fn render(&self, agent: &Agent) -> Result<Value> {
        let name = if agent.name.trim().is_empty() {
            self.agent.as_str()
        } else {
            &agent.name
        };
        let name: String = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(constants::SLACK_MANIFEST_NAME_LIMIT)
            .collect();
        let description = agent
            .description
            .as_deref()
            .filter(|description| !description.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Chat with {name} on Agent360."));
        let description: String = description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(constants::SLACK_MANIFEST_DESCRIPTION_LIMIT)
            .collect();
        // Respect the registered display name, with a safe prefix for reserved/empty usernames.
        let username: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect();
        let bot_name = if username.is_empty() || matches!(username.as_str(), "slack" | "slackbot") {
            format!("Agent360 {name}")
        } else {
            name.clone()
        };
        let mut manifest = json!({
            "_metadata": {"major_version": 1},
            "display_information": {"name": name.trim_end(), "description": description.trim_end()},
            "features": {
                "bot_user": {"display_name": bot_name},
                "app_home": {"messages_tab_enabled": true, "messages_tab_read_only_enabled": false, "agent_tasks_enabled": false},
                "agent_view": {"agent_description": description.trim_end()}
            },
            "oauth_config": {"scopes": {"bot": [constants::SLACK_DM_HISTORY_SCOPE, constants::SLACK_WRITE_SCOPE, "assistant:write"]}},
            "settings": {
                "socket_mode_enabled": self.is_socket(),
                "event_subscriptions": {"bot_events": [constants::SLACK_DM_EVENT, "agent_session_stopped"]},
                "interactivity": {"is_enabled": true}
            }
        });
        if let Mode::Http(origin) = &self.mode {
            manifest["settings"]["event_subscriptions"]["request_url"] = json!(callback(
                origin,
                constants::SLACK_ROUTE,
                &self.surface,
                &self.agent
            )?);
        }
        if let Mode::Http(origin) | Mode::Socket(Some(origin)) = &self.mode {
            manifest["settings"]["interactivity"]["request_url"] = json!(callback(
                origin,
                constants::SLACK_ACTION_ROUTE,
                &self.surface,
                &self.agent
            )?);
        }
        Ok(manifest)
    }
}

fn invalid_origin() -> Error {
    Error("Slack manifest requires a public HTTPS origin with no credentials, path, query or fragment".into())
}

fn callback(origin: &Url, template: &str, surface: &str, agent: &str) -> Result<String> {
    let mut url = origin.clone();
    let mut path = url.path_segments_mut().map_err(|_| invalid_origin())?;
    for segment in template.trim_start_matches('/').split('/') {
        let segment = match segment {
            "{surface}" => surface,
            "{agent}" => agent,
            literal => literal,
        };
        if matches!(segment, "" | "." | "..") {
            return Err(Error(
                "Slack callback contains an invalid route segment".into(),
            ));
        }
        path.push(segment);
    }
    drop(path);
    if url.as_str().len() > constants::SLACK_CALLBACK_URL_LIMIT {
        return Err(Error(
            "Slack callback exceeds the manifest URL limit".into(),
        ));
    }
    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_manifest_keeps_transport_and_maps_configured_actions_url() {
        let manifest = SlackManifestConfig::socket_mode_with_origin(
            "slack",
            "gtm",
            "https://unepitaphed-bibi-semiallegorically.ngrok-free.dev",
        )
        .unwrap()
        .render(&Agent::new("GTM Bot", "fixture", "fixture"))
        .unwrap();
        assert_eq!(
            manifest["settings"]["interactivity"]["request_url"],
            "https://unepitaphed-bibi-semiallegorically.ngrok-free.dev/v1/slack/slack/interactivity"
        );
        assert_eq!(manifest["settings"]["socket_mode_enabled"], true);
        assert!(
            manifest["settings"]["event_subscriptions"]
                .get("request_url")
                .is_none()
        );
    }

    #[test]
    fn callbacks_use_safe_origin_and_encode_agent_and_surface_as_segments() {
        for origin in [
            "http://example.com",
            "https://user:secret@example.com",
            "https://example.com/path",
            "https://example.com/?token=secret",
            "https://example.com/#fragment",
            "https://localhost",
            "https://127.0.0.1",
        ] {
            assert!(
                SlackManifestConfig::http_events("slack", "sales", origin).is_err(),
                "{origin}"
            );
        }
        let config = SlackManifestConfig::http_events(
            "sales/support",
            "agent#one",
            "https://callbacks.example.com/",
        )
        .unwrap();
        let agent = Agent::new("销售".repeat(30), "private instructions", "test")
            .with_description("描述".repeat(100));
        let manifest = config.render(&agent).unwrap();
        assert_eq!(
            manifest["display_information"]["name"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            35
        );
        assert_eq!(
            manifest["display_information"]["description"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            140
        );
        assert_eq!(
            manifest["settings"]["event_subscriptions"]["request_url"],
            "https://callbacks.example.com/v1/slack/sales%2Fsupport/agents/agent%23one/events"
        );
    }
}
