//! Keep command-line syntax in the executable and source authority in the SDK.
use clap::{Args, Subcommand};

#[derive(Args)]
pub(crate) struct Target {
    instance: String,
    locator: String,
    branch: String,
    commit: String,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Print the identity of the configured local checkout.
    Identify,
    /// List available source installations.
    List,
    /// List repositories for an installation.
    Repositories { instance: String },
    /// List branches and revisions for a repository.
    Refs { instance: String, locator: String },
    /// List projects at a pinned revision.
    Projects(Target),
    /// Open a project at a pinned revision.
    Open {
        #[command(flatten)]
        target: Target,
        project: String,
    },
    /// Inspect the current source connection.
    Status,
    /// Refresh the current source connection.
    Refresh,
    /// End the current source session.
    Disconnect,
    #[command(hide = true)]
    Rpc,
}

impl Command {
    pub(crate) fn run(self) -> agent360_sdk::Result<()> {
        let args = match self {
            Self::Identify => vec!["identify".into()],
            Self::List => vec!["list".into()],
            Self::Repositories { instance } => vec!["repositories".into(), instance],
            Self::Refs { instance, locator } => vec!["refs".into(), instance, locator],
            Self::Projects(t) => vec!["projects".into(), t.instance, t.locator, t.branch, t.commit],
            Self::Open { target: t, project } => vec![
                "open".into(),
                t.instance,
                t.locator,
                t.branch,
                t.commit,
                project,
            ],
            Self::Status => vec!["status".into()],
            Self::Refresh => vec!["refresh".into()],
            Self::Disconnect => vec!["disconnect".into()],
            Self::Rpc => vec!["rpc".into()],
        };
        agent360_sdk::sources::command(&args)
    }
}
