//! A narrow versioned protocol. No execution verb on the observation path.
use crate::{Application, EventCursor, Observation, Operation, VerifiedCaller};
use agent360_core::{RunStatus, RunStore};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u16,
    pub run: String,
    pub command: Command,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Inspect,
    Observe { after: Option<EventCursor> },
    Cancel { key: String },
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Reply {
    pub version: u16,
    pub run: String,
    pub status: RunStatus,
    pub observation: Option<Observation>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Denied,
    Conflict,
    Invalid,
    Version,
    Unavailable,
}
impl<S: RunStore> Application<'_, S> {
    pub fn command(&self, caller: &VerifiedCaller, r: Request) -> Result<Reply, Failure> {
        if r.version != 1 {
            return Err(Failure::Version);
        }
        if r.run.trim().is_empty() || r.run.len() > 256 {
            return Err(Failure::Invalid);
        }
        let run = &r.run;
        let snapshot = self.inspect_run(run, caller).map_err(|_| Failure::Denied)?;
        let mut reply = Reply {
            version: 1,
            run: run.clone(),
            status: snapshot.status,
            observation: None,
        };
        match r.command {
            Command::Inspect => (),
            Command::Observe { after } => {
                let page = self.observe_run(run, caller, after).map_err(|e| {
                    if e.0 == "invalid event cursor" {
                        Failure::Invalid
                    } else {
                        Failure::Denied
                    }
                })?;
                reply.status = match &page {
                    Observation::HistoryGap { status, .. }
                    | Observation::Committed { status, .. } => *status,
                };
                reply.observation = Some(page);
            }
            Command::Cancel { key } => {
                if key.trim().is_empty() || key.len() > 128 || snapshot.context.parent_run.is_some()
                {
                    return Err(Failure::Invalid);
                }
                self.authorize(caller, Operation::CancelRun(run.clone()))
                    .map_err(|_| Failure::Denied)?;
                let db = self
                    .runtime
                    .store()
                    .state_store()
                    .ok_or(Failure::Unavailable)?;
                let scope = serde_json::json!(["operator-v1", self.application_key(), caller.id()])
                    .to_string();
                let intent = serde_json::json!({"run":run,"kind":"cancel"});
                if db
                    .compare_exchange(&scope, &key, None, intent.clone())
                    .is_err()
                {
                    let row = db
                        .load(&scope, &key)
                        .map_err(|_| Failure::Unavailable)?
                        .ok_or(Failure::Unavailable)?;
                    if row.value["run"] != *run || row.value["kind"] != "cancel" {
                        return Err(Failure::Conflict);
                    }
                    return serde_json::from_value(row.value["reply"].clone())
                        .map_err(|_| Failure::Unavailable);
                }
                reply.status = self
                    .cancel_run(run, caller)
                    .map_err(|_| Failure::Unavailable)?
                    .status;
                db.compare_exchange(
                    &scope,
                    &key,
                    Some(1),
                    serde_json::json!({"run":run,"kind":"cancel","reply":reply}),
                )
                .map_err(|_| Failure::Unavailable)?;
            }
        }
        Ok(reply)
    }
}
/// Only strings authored by the host are rendered. Action input stays server side.
#[derive(Debug, PartialEq, Eq)]
pub enum Notice {
    Tool,
    Approval,
}
#[derive(PartialEq, Eq)]
pub struct Audience {
    pub run: String,
    pub actor: String,
    pub surface: String,
    pub thread: String,
}
pub struct Action {
    audience: Audience,
    expires: u64,
}
pub fn present(
    event: Notice,
    audience: Audience,
    interactive: bool,
    expires: u64,
) -> (&'static str, Option<Action>) {
    match event {
        Notice::Tool => ("Tool activity recorded.", None),
        Notice::Approval => (
            "An approval is required.",
            (interactive && agent360_core::unix_time_ms() < expires)
                .then_some(Action { audience, expires }),
        ),
    }
}
impl Action {
    pub fn submit<T>(
        self,
        current: &Audience,
        decide: impl FnOnce() -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        if current != &self.audience || agent360_core::unix_time_ms() >= self.expires {
            return Err(Failure::Denied);
        }
        decide()
    }
}
