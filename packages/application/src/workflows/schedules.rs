//! Durable named schedules. A due occurrence is claimed before dispatch.
//! Only trusted host code installs definitions and chooses a system subject.
use super::*;
use crate::triggers::Schedule;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Cadence {
    Once { at_ms: u64 },
    Cron { rule: Schedule, end_ms: Option<u64> },
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agenda {
    pub id: String,
    pub workflow: String,
    pub subject: String,
    pub cadence: Cadence,
    pub input: Value,
    #[serde(default = "object")]
    pub state: Value,
    #[serde(default = "object")]
    pub metadata: Value,
    pub timeout_ms: u64,
    #[serde(default = "native")]
    pub runner: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Fire {
    pub run: String,
    pub at_ms: u64,
    pub status: Option<Status>,
    pub attempts: u8,
    pub skipped: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ScheduleView {
    pub id: String,
    pub workflow: String,
    pub paused: bool,
    pub completed: bool,
    pub removed: bool,
    pub metadata: Value,
    pub history: Vec<Fire>,
    pub has_more: bool,
}
#[derive(Serialize, Deserialize)]
struct Row {
    spec: Agenda,
    through: u64,
    paused: bool,
    completed: bool,
    removed: bool,
    history: Vec<Fire>,
    pending: Option<(Start, Plan)>,
}
impl Engine {
    fn schedule_key(&self) -> String {
        format!("{}:schedules", self.scope)
    }
    fn row(&self, id: &str) -> Result<(u64, Row)> {
        check(name(id))?;
        let row = self.db.load(&self.schedule_key(), id)?.ok_or_else(denied)?;
        Ok((row.revision, decode(row.value)?))
    }
    fn put_row(&self, rev: Option<u64>, row: &Row) -> Result<u64> {
        self.db
            .compare_exchange(&self.schedule_key(), &row.spec.id, rev, encode(row)?)
    }
    pub fn install_schedule(
        &self,
        operator: &VerifiedCaller,
        mut spec: Agenda,
        now: u64,
    ) -> Result<()> {
        self.allow(operator.id(), Permission::Schedule, &spec.id)?;
        check(
            name(&spec.id)
                && name(&spec.subject)
                && spec.metadata.is_object()
                && spec.metadata.to_string().len() <= 4096
                && (1..=31_536_000_000).contains(&spec.timeout_ms),
        )?;
        self.allow(&spec.subject, Permission::Start, &spec.workflow)?;
        let plan = self.plan(&spec.workflow, &spec.runner)?;
        let d = &plan.defs[&spec.workflow];
        validate(&d.input, &spec.input)?;
        validate(&d.state, &spec.state)?;
        if let Cadence::Cron { rule, .. } = &mut spec.cadence {
            if rule.expression.split_whitespace().count() == 5 {
                rule.expression = format!("0 {}", rule.expression);
            }
            let from = i64::try_from(now / 1000).map_err(|_| invalid())?;
            rule.batch(from, from)?;
        }
        let old = self.db.load(&self.schedule_key(), &spec.id)?;
        let rev = old.as_ref().map(|v| v.revision);
        let mut row = if let Some(v) = old {
            let mut r: Row = decode(v.value)?;
            check(
                r.spec.workflow == spec.workflow
                    && r.spec.subject == spec.subject
                    && r.pending.is_none(),
            )?;
            if r.spec.cadence != spec.cadence || r.removed {
                r.through = now;
                r.completed = false;
            }
            r.removed = false;
            r.spec = spec;
            r
        } else {
            Row {
                spec,
                through: now,
                paused: false,
                completed: false,
                removed: false,
                history: vec![],
                pending: None,
            }
        };
        row.completed |= match row.spec.cadence {
            Cadence::Once { at_ms } => at_ms <= row.through,
            Cadence::Cron { end_ms, .. } => end_ms.is_some_and(|e| e <= row.through),
        };
        self.put_row(rev, &row)?;
        Ok(())
    }
    pub fn remove_schedule(&self, caller: &VerifiedCaller, id: &str) -> Result<()> {
        self.allow(caller.id(), Permission::Schedule, id)?;
        let (rev, mut r) = self.row(id)?;
        check(r.pending.is_none())?;
        r.removed = true;
        self.put_row(Some(rev), &r)?;
        Ok(())
    }
    pub fn pause_schedule(&self, caller: &VerifiedCaller, id: &str, paused: bool) -> Result<()> {
        self.allow(caller.id(), Permission::Schedule, id)?;
        let (rev, mut r) = self.row(id)?;
        check(!r.removed)?;
        if r.paused != paused {
            r.paused = paused;
            self.put_row(Some(rev), &r)?;
        }
        Ok(())
    }
    pub fn history(
        &self,
        caller: &VerifiedCaller,
        id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<ScheduleView> {
        self.allow(caller.id(), Permission::History, id)?;
        check((1..=64).contains(&limit))?;
        let (_, r) = self.row(id)?;
        let has_more = r.history.len() > offset.saturating_add(limit);
        let mut history = r
            .history
            .into_iter()
            .rev()
            .skip(offset)
            .take(limit)
            .collect::<Vec<_>>();
        for fire in &mut history {
            if fire.status.is_none_or(|s| !s.terminal())
                && let Ok((_, run)) = self.load(&fire.run)
                && run.owner == r.spec.subject
            {
                fire.status = Some(run.status);
            }
        }
        Ok(ScheduleView {
            id: id.into(),
            workflow: r.spec.workflow,
            metadata: r.spec.metadata,
            paused: r.paused,
            completed: r.completed,
            removed: r.removed,
            history,
            has_more,
        })
    }
    pub fn schedules(&self, caller: &VerifiedCaller) -> Result<Vec<ScheduleView>> {
        self.db
            .list(&self.schedule_key())?
            .into_iter()
            .filter(|(id, _)| (self.policy)(caller.id(), Permission::History, id))
            .take(256)
            .map(|(id, _)| self.history(caller, &id, 0, 10))
            .collect()
    }
    /// A host tick admits at most one occurrence. Repeat while a fire is returned to drain a backlog.
    pub fn tick(&self, operator: &VerifiedCaller, id: &str, now: u64) -> Result<Option<Fire>> {
        self.allow(operator.id(), Permission::Tick, id)?;
        let (mut rev, mut r) = self.row(id)?;
        if r.pending.is_none() {
            if r.removed || r.completed || r.paused || now <= r.through {
                return Ok(None);
            }
            let due = match &r.spec.cadence {
                Cadence::Once { at_ms } => {
                    if now >= *at_ms {
                        r.completed = true;
                        Some(*at_ms)
                    } else {
                        None
                    }
                }
                Cadence::Cron { rule, end_ms } => {
                    let end = end_ms.unwrap_or(now).min(now);
                    let first = rule
                        .batch((r.through / 1000) as i64, (end / 1000) as i64)?
                        .first()
                        .map(|t| *t as u64 * 1000);
                    r.completed = end_ms.is_some_and(|e| e <= now && first.is_none_or(|t| t >= e));
                    first
                }
            };
            let Some(at_ms) = due else {
                r.through = now;
                self.put_row(Some(rev), &r)?;
                return Ok(None);
            };
            let key = agent360_core::catalog::git::digest(&(&self.scope, id, at_ms))?;
            let run = format!("scheduled-{key}");
            let s = Start {
                id: run.clone(),
                workflow: r.spec.workflow.clone(),
                input: r.spec.input.clone(),
                state: r.spec.state.clone(),
                deadline_ms: unix_time_ms() + r.spec.timeout_ms,
                runner: r.spec.runner.clone(),
            };
            let plan = self.plan(&s.workflow, &s.runner)?;
            r.through = at_ms;
            r.pending = Some((s, plan));
            r.history.push(Fire {
                run,
                at_ms,
                status: None,
                attempts: 0,
                skipped: false,
            });
            if r.history.len() > 256 {
                r.history.remove(0);
            }
            rev = self.put_row(Some(rev), &r)?;
        }
        let (s, plan) = r.pending.clone().ok_or_else(invalid)?;
        let owner = VerifiedCaller::new(&r.spec.subject)?;
        let result = if self
            .db
            .load(&self.scope, &format!("run:{}", s.id))?
            .is_some()
        {
            self.inspect(&owner, &s.id)
        } else {
            self.admit(&owner, s, plan)
        };
        let f = r.history.last_mut().ok_or_else(invalid)?;
        f.attempts += 1;
        if let Ok(snap) = result {
            f.status = Some(snap.status);
            r.pending = None;
        } else if f.attempts >= 3 {
            f.skipped = true;
            r.pending = None;
        }
        let fire = f.clone();
        self.put_row(Some(rev), &r)?;
        Ok(Some(fire))
    }
}
