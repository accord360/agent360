use super::constants::{POSTGRES, SQLITE};
use crate::incoming::api::slack_connection::SlackConnectionMode;
use agent360_core::{Error, Result};
use std::{collections::BTreeSet, net::SocketAddr, path::PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum SlackMode {
    Off,
    Fixture,
    Live(SlackConnectionMode),
}

impl SlackMode {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "fixture" => Some(Self::Fixture),
            "http" => Some(Self::Live(SlackConnectionMode::HttpEvents)),
            "socket" => Some(Self::Live(SlackConnectionMode::SocketMode)),
            _ => None,
        }
    }
}

pub(crate) fn manifest_mode(value: &str) -> Option<SlackConnectionMode> {
    match SlackMode::parse(value)? {
        SlackMode::Live(mode) => Some(mode),
        _ => None,
    }
}

pub(crate) struct ApiCommand {
    pub(crate) listen: SocketAddr,
    pub(crate) slack: Option<SlackMode>,
    pub(crate) manifest: Option<SlackConnectionMode>,
    pub(crate) flags: BTreeSet<String>,
}

pub(crate) enum Command {
    Help,
    Template(Option<(PathBuf, bool)>),
    Discover(ApiCommand, Option<&'static str>),
    Api(ApiCommand),
    Cli(Vec<String>),
    Link {
        agent: Option<String>,
        member: String,
    },
    Demo(Vec<String>),
}

impl Command {
    pub(crate) fn parse(
        args: Vec<String>,
        listen: SocketAddr,
        api_flags: &BTreeSet<String>,
    ) -> Result<Self> {
        let mut args = args.into_iter();
        match args.next().as_deref() {
            None => Ok(Self::Demo(vec![])),
            Some("demo") => Ok(Self::Demo(args.collect())),
            Some("help" | "-h" | "--help") => Ok(Self::Help),
            Some("env-example") => match (args.next().as_deref(), args.next(), args.next()) {
                (None, None, None) => Ok(Self::Template(None)),
                (Some("--write"), Some(path), None) => {
                    Ok(Self::Template(Some((path.into(), false))))
                }
                (Some("--check"), Some(path), None) => {
                    Ok(Self::Template(Some((path.into(), true))))
                }
                _ => Err(Error(
                    "use env-example [--write PATH | --check PATH]".into(),
                )),
            },
            Some("discover-env") => {
                let (api, storage) = parse_api(args.collect(), listen, api_flags, true)?;
                Ok(Self::Discover(api, storage))
            }
            Some("start-api") => Ok(Self::Api(
                parse_api(args.collect(), listen, api_flags, false)?.0,
            )),
            Some("start-cli") => Ok(Self::Cli(args.collect())),
            Some("link-slack-user") => match (args.next(), args.next(), args.next()) {
                (Some(member), None, None) => Ok(Self::Link {
                    agent: None,
                    member,
                }),
                (Some(agent), Some(member), None) => Ok(Self::Link {
                    agent: Some(agent),
                    member,
                }),
                _ => Err(Error(
                    "use link-slack-user [agent] <verified Slack member ID>".into(),
                )),
            },
            Some(_) => Err(Error("unknown launch mode; use help".into())),
        }
    }
}

fn parse_api(
    args: Vec<String>,
    listen: SocketAddr,
    api_flags: &BTreeSet<String>,
    discover: bool,
) -> Result<(ApiCommand, Option<&'static str>)> {
    let mut result = ApiCommand {
        listen,
        slack: None,
        manifest: None,
        flags: BTreeSet::new(),
    };
    let mut storage = None;
    let mut args = args.into_iter().peekable();
    if args.peek().is_some_and(|arg| !arg.starts_with("--")) {
        result.listen = args
            .next()
            .unwrap()
            .parse()
            .map_err(|_| Error("invalid API listen address".into()))?;
    }
    while let Some(option) = args.next() {
        match option.as_str() {
            "--slack-mode" if result.slack.is_none() => {
                result.slack = Some(
                    args.next()
                        .as_deref()
                        .and_then(SlackMode::parse)
                        .ok_or_else(|| {
                            Error("--slack-mode must be fixture, http, socket or off".into())
                        })?,
                );
            }
            "--slack-manifest-mode" if result.manifest.is_none() => {
                result.manifest = Some(
                    args.next()
                        .as_deref()
                        .and_then(manifest_mode)
                        .ok_or_else(|| {
                            Error("--slack-manifest-mode must be http or socket".into())
                        })?,
                );
            }
            "--storage" if discover && storage.is_none() => {
                storage = Some(match args.next().as_deref() {
                    Some("memory") => "memory",
                    Some(SQLITE) => SQLITE,
                    Some(POSTGRES) => POSTGRES,
                    _ => return Err(Error("--storage must be memory, sqlite or postgres".into())),
                });
            }
            flag if api_flags.contains(flag) && result.flags.insert(option.clone()) => {}
            _ => return Err(Error("unknown or repeated API option; use help".into())),
        }
    }
    Ok((result, storage))
}
