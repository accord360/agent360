mod source;
mod studio;

use clap::{CommandFactory, Parser, Subcommand};
use std::process::ExitCode;

/// Discover Agent360 projects, inspect sources and run Studio.
#[derive(Parser)]
#[command(name = "agent360", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect projects authorized by the configured workspace.
    #[command(subcommand)]
    Projects(Project),
    /// Connect to a trusted source provider.
    #[command(subcommand)]
    Sources(source::Command),
    /// Generate a local Compose stack and run Studio.
    #[command(after_help = studio::EXAMPLES)]
    Studio {
        #[command(subcommand)]
        command: Option<studio::Command>,
    },
}

#[derive(Subcommand)]
enum Project {
    /// Print the authorized project inventory as JSON.
    List,
    /// Print one authorized project as JSON.
    Show {
        #[arg(long, value_name = "ID")]
        project: String,
    },
}

impl Command {
    fn run(self) -> agent360_sdk::Result<()> {
        match self {
            Self::Projects(project) => {
                let args = match project {
                    Project::List => vec!["list".into()],
                    Project::Show { project } => vec!["show".into(), "--project".into(), project],
                };
                agent360_sdk::workspace::projects_command(&args)
            }
            Self::Sources(cmd) => cmd.run(),
            Self::Studio { command: Some(cmd) } => cmd.run(),
            Self::Studio { command: None } => Cli::command()
                .find_subcommand_mut("studio")
                .unwrap()
                .clone()
                .bin_name("agent360 studio")
                .print_help()
                .map_err(|e| agent360_sdk::Error(e.to_string())),
        }
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let _ = err.print();
            // Keep the original nonzero status for invalid SDK invocations.
            return if err.use_stderr() {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    match cli.command.run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clap_command_tree_is_consistent() {
        Cli::command().debug_assert();
    }
}
