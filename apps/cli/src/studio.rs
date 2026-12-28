mod compose;
mod discover;
mod launch;
use discover::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
};
type Res<T> = Result<T, String>;
fn hash(data: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    Sha256::digest(data).iter().fold(String::new(), |mut s, b| {
        write!(&mut s, "{b:02x}").unwrap();
        s
    })
}
fn check(ok: bool, message: &str) -> Res<()> {
    if ok { Ok(()) } else { Err(message.to_owned()) }
}
fn text(path: &Path) -> Res<&str> {
    path.to_str()
        .filter(|s| !s.contains(['\n', '\r', '$', ':']))
        .ok_or("Use a UTF-8 path without control, colon or dollar characters".into())
}
pub(crate) const EXAMPLES: &str = r#"Standalone or GTM from the repository root
  agent360 studio setup
  agent360 studio start

External directory
  agent360 studio setup --monorepo-root . --path "/tmp/team studio" --project gtm-agents

Multiple projects
  agent360 studio setup --project sales --project support
  agent360 studio start --project sales"#;

use clap::{Args, Subcommand};

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Discover projects and generate a reviewable Docker Compose setup.
    Setup(Setup),
    /// Start all saved projects or just the selected subset.
    Start(Selection),
    /// Report service health and local URLs.
    Status(Inspect),
    /// Check the setup, configuration, ports and service health.
    Doctor(Inspect),
    /// Approve a one-time local source connection for your browser.
    ApproveSource {
        /// A URL-safe one-time code, which can start with a hyphen.
        #[arg(allow_hyphen_values = true)]
        code: String,
    },
    #[command(hide = true)]
    Serve,
    #[command(hide = true)]
    Connector {
        #[arg(value_parser = ["reader", "writer"])]
        role: String,
    },
}

#[derive(Args)]
pub(crate) struct Selection {
    /// Directory containing studio.toml and docker-compose.yaml.
    #[arg(long, value_name = "DIR")]
    path: Option<PathBuf>,
    /// Select a project. Repeat for multiple projects.
    #[arg(long = "project", value_name = "ID")]
    ids: Vec<String>,
}

#[derive(Args)]
pub(crate) struct Setup {
    #[command(flatten)]
    selection: Selection,
    /// Root of the standalone application or monorepo.
    #[arg(long = "monorepo-root", value_name = "DIR")]
    root: Option<PathBuf>,
    /// Update a previously generated, unmodified setup.
    #[arg(long)]
    update: bool,
    /// Configure the optional GTM Slack transport.
    #[arg(long, default_value = "off", value_parser = ["off", "http", "socket"])]
    slack: String,
    /// Enable linked source access for the specified checkout.
    #[arg(long, value_parser = ["prompt", "creator", "settings", "author"], requires_all = ["branch", "repository"])]
    linked: Option<String>,
    /// Limit source edits to this branch.
    #[arg(long, value_name = "NAME", requires = "linked")]
    branch: Option<String>,
    /// Select the trusted repository for linked access.
    #[arg(long, value_name = "OWNER/REPO", requires = "linked")]
    repository: Option<String>,
    /// Loopback port for the Studio UI and API.
    #[arg(long, default_value_t = 3000, value_parser = clap::value_parser!(u16).range(1..))]
    studio_port: u16,
    /// First public API port assigned to a project.
    #[arg(long, default_value_t = 8000, value_parser = clap::value_parser!(u16).range(1..))]
    api_port: u16,
}

#[derive(Args)]
pub(crate) struct Inspect {
    /// Directory containing the saved Studio setup.
    #[arg(long, value_name = "DIR")]
    path: Option<PathBuf>,
    /// Print machine-readable diagnostics.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Settings {
    slack: String,
    linked: String,
    branch: String,
    repository: String,
    studio_port: u16,
    api_port: u16,
}
impl Settings {
    fn validate(&self) -> Res<()> {
        check(
            matches!(self.slack.as_str(), "off" | "http" | "socket"),
            "Unsupported Slack transport",
        )?;
        check(
            self.studio_port > 0 && self.api_port > 0,
            "Port must be positive",
        )?;
        let parts = |s: &str| s.split('/').all(|v| valid(v) && !v.contains(".."));
        check(
            if self.linked.is_empty() {
                self.branch.is_empty() && self.repository.is_empty()
            } else {
                matches!(
                    self.linked.as_str(),
                    "prompt" | "creator" | "settings" | "author"
                ) && parts(&self.branch)
                    && parts(&self.repository)
                    && self.repository.split('/').count() == 2
            },
            "Linked access requires --linked ROLE --branch NAME --repository OWNER/REPO",
        )
    }
}

impl Command {
    pub(crate) fn run(self) -> agent360_sdk::Result<()> {
        let json = matches!(&self, Self::Status(args) | Self::Doctor(args) if args.json);
        let result = match self {
            Self::Setup(o) => compose::setup(o),
            Self::Start(selection) => launch::run(
                launch::Action::Start,
                selection.path.as_deref(),
                selection.ids,
                false,
            ),
            Self::Status(o) => {
                launch::run(launch::Action::Status, o.path.as_deref(), vec![], o.json)
            }
            Self::Doctor(o) => {
                launch::run(launch::Action::Doctor, o.path.as_deref(), vec![], o.json)
            }
            Self::Serve => serve(agent360_studio_api::serve()),
            Self::Connector { role } => serve(agent360_studio_api::connector::serve(&role)),
            Self::ApproveSource { code } => {
                agent360_studio_api::approve(&code).map_err(|e| e.to_string())
            }
        };
        if let Err(ref message) = result
            && json
            && !message.starts_with("Services are not ready")
        {
            println!("{}", serde_json::json!({"ok":false,"error":message}));
        }
        result.map_err(agent360_sdk::Error)
    }
}

fn serve(server: impl Future<Output = std::io::Result<()>>) -> Res<()> {
    tokio::runtime::Runtime::new()
        .and_then(|rt| rt.block_on(server))
        .map_err(|e| e.to_string())
}
