//! Observation never submits work. The journal is the sole source of transitions.
use crate::{Application, Error, GraphRun, Operation, Result, VerifiedCaller};
use agent360_core::{RunStatus, RunStore};
use agent360_runtime::graph::GraphEvent;
use serde::{Deserialize, Serialize};

const WINDOW: usize = 256;
const PAGE: usize = 64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct EventCursor {
    application: String,
    run: String,
    pub sequence: u64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Observation {
    Committed {
        cursor: EventCursor,
        events: Vec<GraphEvent>,
        status: RunStatus,
        has_more: bool,
        transient: Vec<String>,
    },
    HistoryGap {
        cursor: EventCursor,
        earliest: u64,
        status: RunStatus,
    },
}

fn page(app: &str, run: GraphRun, after: Option<EventCursor>) -> Result<Observation> {
    let latest = run.events.last().map_or(0, |e| e.sequence);
    let from = run.events.len().saturating_sub(WINDOW);
    let history = &run.events[from..];
    let earliest = history.first().map_or(1, |e| e.sequence);
    let mut cursor = EventCursor {
        application: app.to_owned(),
        run: run.id,
        sequence: latest,
    };
    let position = match after {
        None => 0,
        Some(c) if c.application == app && c.run == cursor.run && c.sequence <= latest => {
            c.sequence
        }
        _ => return Err(Error("invalid event cursor".into())),
    };
    if position < earliest.saturating_sub(1) {
        return Ok(Observation::HistoryGap {
            cursor,
            earliest,
            status: run.status,
        });
    }
    let events: Vec<_> = history
        .iter()
        .filter(|e| e.sequence > position)
        .take(PAGE)
        .cloned()
        .collect();
    cursor.sequence = events.last().map_or(position, |e| e.sequence);
    Ok(Observation::Committed {
        has_more: cursor.sequence < latest,
        cursor,
        events,
        status: run.status,
        transient: vec!["model_delta".into(), "progress".into()],
    })
}
impl<S: RunStore> Application<'_, S> {
    pub fn observe_run(
        &self,
        id: &str,
        caller: &VerifiedCaller,
        after: Option<EventCursor>,
    ) -> Result<Observation> {
        let check = || self.authorize(caller, Operation::SubscribeRun(id.into()));
        check()?;
        let run = self
            .inspect_run(id, caller)
            .map_err(|_| Error("run unavailable".into()))?;
        let result = page(self.application_key(), run, after)?;
        check()?;
        Ok(result)
    }
}
/// Reply frames have an independent sequence from graph transitions.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OutputCursor {
    application: String,
    run: String,
    sequence: usize,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct OutputPage {
    pub cursor: OutputCursor,
    pub frames: Vec<serde_json::Value>,
    /// Current authorized question IDs, independent of the replay cursor.
    pub pending: Vec<String>,
    pub status: RunStatus,
    pub gap: bool,
    pub has_more: bool,
}
impl OutputPage {
    pub fn idle(&self) -> bool {
        !self.has_more && !matches!(self.status, RunStatus::Running | RunStatus::Queued)
    }
}
impl<S: RunStore> Application<'_, S> {
    /// A short replay window over already authorized Web reply frames.
    /// On a gap inspect the run, then pass the returned cursor to continue.
    pub fn observe_output(
        &self,
        id: &str,
        caller: &VerifiedCaller,
        after: Option<OutputCursor>,
    ) -> Result<OutputPage> {
        let check = || self.authorize(caller, Operation::SubscribeRun(id.into()));
        check()?;
        let run = self.inspect_run(id, caller)?;
        if !self.settings.resumable_streams
            || run.context.caller.is_empty()
            || run.context.caller != caller.id()
        {
            return Err(Error("output unavailable".into()));
        }
        let frames = if run.context.explicit_reply || run.context.content_stream {
            if !run.context.explicit_reply || !run.context.content_stream {
                return Err(Error("output unavailable".into()));
            }
            self.message_frames(caller, id, 0)?
        } else {
            let mut frames: Vec<_> = run.events.iter().map(|e| serde_json::json!({"kind":"step","sequence":e.sequence,"step":e.step,"status":e.status})).collect();
            if let Some(result) = &run.output {
                frames.push(
                    serde_json::json!({"kind":"result","sequence":frames.len()+1,"content":result}),
                );
            }
            frames
        };
        let pending = if run.status == RunStatus::WaitingForInput {
            self.tool_questions(id, caller)?
                .into_iter()
                .map(|q| q.id)
                .collect()
        } else {
            Vec::new()
        };
        let latest = frames.len();
        let invalid = || Error("invalid output cursor".into());
        let start = match after {
            None => 0,
            Some(cursor)
                if cursor.application == self.application_key()
                    && cursor.run == id
                    && cursor.sequence <= latest =>
            {
                cursor.sequence
            }
            _ => return Err(invalid()),
        };
        let expired = run
            .created_ms
            .is_some_and(|time| agent360_core::unix_time_ms() > time.saturating_add(86_400_000));
        let gap = start < latest && (expired || start < latest.saturating_sub(48));
        let end = if gap {
            latest
        } else {
            (start + 16).min(latest)
        };
        let frames = if gap {
            vec![]
        } else {
            frames.into_iter().skip(start).take(end - start).collect()
        };
        check()?;
        Ok(OutputPage {
            cursor: OutputCursor {
                application: self.application_key().into(),
                run: id.into(),
                sequence: end,
            },
            frames,
            pending,
            status: run.status,
            gap,
            has_more: end < latest,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect_and_gap() {
        let mut run:GraphRun=serde_json::from_value(serde_json::json!({"schema_version":1,"id":"run","workflow":"flow","version":"1","release":"a","input":null,"status":"running","steps":{},"events":[],"context":agent360_core::Invocation::default()})).unwrap();
        run.events = (1..=19)
            .map(|sequence| GraphEvent {
                sequence,
                step: "work".into(),
                status: "ok".into(),
            })
            .collect();
        let c = EventCursor {
            application: "app".into(),
            run: "run".into(),
            sequence: 17,
        };
        assert!(page("foreign", run.clone(), Some(c.clone())).is_err());
        let Observation::Committed { events, .. } =
            page("app", run.clone(), Some(c.clone())).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            events.iter().map(|e| e.sequence).collect::<Vec<_>>(),
            [18, 19]
        );
        run.events.extend((20..=300).map(|sequence| GraphEvent {
            sequence,
            step: "work".into(),
            status: "ok".into(),
        }));
        let Observation::HistoryGap {
            cursor, earliest, ..
        } = page("app", run.clone(), Some(c)).unwrap()
        else {
            panic!()
        };
        assert_eq!(earliest, 45);
        assert_eq!(cursor.sequence, 300);
        assert!(
            matches!(page("app",run,Some(cursor)).unwrap(),Observation::Committed{events,..} if events.is_empty())
        );
    }
}
