//! Durable, explicitly provisioned trigger sources. The host provides verified source identities.
use crate::{Application, Error, IncomingEvent, Result, Trigger, VerifiedCaller};
use agent360_core::{RunStore, StateStore};
use chrono::{DateTime, FixedOffset, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::str::FromStr;

fn invalid() -> Error {
    Error("durable trigger unavailable".into())
}
fn id<T: Serialize>(t: &T) -> Result<String> {
    serde_json::to_string(t).map_err(|_| invalid())
}
fn check(store: &dyn StateStore, ids: &[&str]) -> Result<()> {
    if !store.capabilities().persistent || ids.iter().any(|s| s.trim().is_empty() || s.len() > 256)
    {
        return Err(invalid());
    }
    Ok(())
}
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Missed {
    CatchUp,
    Skip,
}
/// Offset table pinned by the host, indexed by UTC start second. The first entry
/// must cover the first tick. New rules require an explicit revision.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Schedule {
    pub timezone: String,
    pub offsets: BTreeMap<i64, i32>,
    pub expression: String,
    pub missed: Missed,
}
#[derive(Serialize, Deserialize)]
struct Cursor {
    schedule: Schedule,
    through: i64,
    pending: Vec<i64>,
}
impl Schedule {
    pub(crate) fn batch(&self, from: i64, to: i64) -> Result<Vec<i64>> {
        if from > to
            || self.timezone.trim().is_empty()
            || self.offsets.len() > 4096
            || self.offsets.range(..=from).next_back().is_none()
        {
            return Err(invalid());
        }
        let schedule = cron::Schedule::from_str(&self.expression).map_err(|_| invalid())?;
        let mut out = vec![];
        let mut start = match self.missed {
            Missed::CatchUp => from,
            Missed::Skip => from.max(to.saturating_sub(1)),
        };
        while start < to && out.len() < 64 {
            let first = start.checked_add(1).ok_or_else(invalid)?;
            let (_, offset) = self
                .offsets
                .range(..=first)
                .next_back()
                .ok_or_else(invalid)?;
            let end = self
                .offsets
                .range((std::ops::Bound::Excluded(first), std::ops::Bound::Unbounded))
                .next()
                .map_or(to, |(k, _)| to.min(k - 1));
            let zone = FixedOffset::east_opt(*offset).ok_or_else(invalid)?;
            let time = DateTime::<Utc>::from_timestamp(start, 0)
                .ok_or_else(invalid)?
                .with_timezone(&zone);
            out.extend(
                schedule
                    .after(&time)
                    .map(|t| t.timestamp())
                    .take_while(|t| *t <= end)
                    .take(64 - out.len()),
            );
            start = end;
        }
        Ok(out)
    }
}
/// Persist a bounded outbox before dispatch. A second observer gets the same
/// pending identities until acknowledgement. Dispatch deduplicates by event id.
pub struct ScheduleStore<'a> {
    db: &'a dyn StateStore,
    scope: String,
    key: String,
}
impl<'a> ScheduleStore<'a> {
    pub fn new(db: &'a dyn StateStore, app: &str, key: &str) -> Result<Self> {
        check(db, &[app, key])?;
        Ok(Self {
            db,
            scope: id(&("occurrences-v1", app))?,
            key: key.into(),
        })
    }
    pub fn due(&self, schedule: &Schedule, now: i64) -> Result<(u64, Vec<i64>)> {
        let saved = self.db.load(&self.scope, &self.key)?;
        let revision = saved.as_ref().map(|r| r.revision);
        let from = if let Some(row) = saved {
            let c: Cursor = serde_json::from_value(row.value).map_err(|_| invalid())?;
            if &c.schedule != schedule {
                return Err(invalid());
            }
            if !c.pending.is_empty() || now <= c.through {
                return Ok((row.revision, c.pending));
            }
            c.through
        } else {
            now.checked_sub(1).ok_or_else(invalid)?
        };
        let pending = schedule.batch(from, now)?;
        let through = if pending.len() == 64 {
            pending[63]
        } else {
            now
        };
        let rev = self.db.compare_exchange(
            &self.scope,
            &self.key,
            revision,
            json!(Cursor {
                schedule: schedule.clone(),
                through,
                pending: pending.clone()
            }),
        )?;
        Ok((rev, pending))
    }
    pub fn acknowledge(&self, revision: u64) -> Result<()> {
        let row = self
            .db
            .load(&self.scope, &self.key)?
            .filter(|r| r.revision == revision)
            .ok_or_else(invalid)?;
        let mut c: Cursor = serde_json::from_value(row.value).map_err(|_| invalid())?;
        c.pending.clear();
        self.db
            .compare_exchange(&self.scope, &self.key, Some(revision), json!(c))?;
        Ok(())
    }
}
impl<S: RunStore> Application<'_, S> {
    /// Opt in per cron trigger. Do not drive the same trigger with the legacy UTC ticker.
    pub fn enqueue_due(&self, trigger: &str, schedule: &Schedule, now: i64) -> Result<Vec<String>> {
        if !matches!(self.trigger(trigger)?,Trigger::Cron{expression} if expression==&schedule.expression)
        {
            return Err(invalid());
        }
        let db = self.runtime.store().state_store().ok_or_else(invalid)?;
        let queue = ScheduleStore::new(db, self.application_key(), trigger)?;
        let (revision, batch) = queue.due(schedule, now)?;
        let mut admitted = Vec::new();
        for at in batch {
            let result = self.enqueue_event(
                IncomingEvent {
                    trigger: trigger.into(),
                    event_id: at.to_string(),
                    target: None,
                    surface: None,
                    thread: None,
                    conversation: None,
                    payload: json!({"scheduled_at":at}),
                },
                &VerifiedCaller::new("scheduler")?,
                None,
            )?;
            admitted.push(result.run.id);
        }
        if !admitted.is_empty() {
            queue.acknowledge(revision)?;
        }
        Ok(admitted)
    }
}

pub struct Inbox<'a> {
    db: &'a dyn StateStore,
    tenant: &'a str,
    source: &'a str,
    authorize: &'a dyn Fn(&str, &str, &str) -> bool,
}
impl<'a> Inbox<'a> {
    pub fn new(
        db: &'a dyn StateStore,
        tenant: &'a str,
        source: &'a str,
        authorize: &'a dyn Fn(&str, &str, &str) -> bool,
    ) -> Result<Self> {
        check(db, &[tenant, source])?;
        Ok(Self {
            db,
            tenant,
            source,
            authorize,
        })
    }
    pub fn push(
        &self,
        tenant: &str,
        target: &str,
        signal: &str,
        payload_ref: &str,
    ) -> Result<String> {
        check(self.db, &[target, signal, payload_ref])?;
        if tenant != self.tenant || !(self.authorize)(tenant, self.source, target) {
            return Err(invalid());
        }
        let scope = id(&("inbox-v1", tenant, target))?;
        let key = id(&(self.source, signal))?;
        let ack = agent360_core::telemetry::TraceContext::fresh().trace_id;
        if self
            .db
            .compare_exchange(&scope, &key, None, json!({"ack":ack,"ref":payload_ref}))
            .is_ok()
        {
            return Ok(ack);
        }
        let row = self.db.load(&scope, &key)?.ok_or_else(invalid)?;
        if row.value["ref"] != payload_ref {
            return Err(invalid());
        }
        row.value["ack"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(invalid)
    }
}
