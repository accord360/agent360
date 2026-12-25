//! Opt-in restartable operation journal. One SQL row is the atomic unit of
//! admission, fencing, intent, receipt, progress and next work.
use agent360_core::{Error, Result, StateStore, unix_time_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Model,
    Tool,
    Delivery,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    pub id: String,
    pub kind: Kind,
    pub capability: String,
    pub input_ref: String,
    pub approval: bool,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    pub release: String,
    pub owner: String,
    pub agent: String,
    pub policy: String,
    pub input_ref: String,
    pub calls: u32,
    pub deadline_ms: u64,
    pub grants: BTreeSet<String>,
    pub first: Action,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Ready,
    Waiting,
    InFlight,
    Completed,
    Cancelled,
    Rejected,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub sequence: u64,
    pub phase: Phase,
    pub kind: Kind,
}
#[derive(Clone, Serialize, Deserialize)]
struct Checkpoint {
    format: u8,
    spec: Admission,
    remaining: u32,
    action: Action,
    receipts: BTreeMap<String, String>,
    phase: Phase,
    events: Vec<Event>,
    fence: u64,
    worker: String,
    expires: u64,
    parent: Option<(String, u64)>,
}
impl Checkpoint {
    fn transition(&mut self, phase: Phase) {
        self.phase = phase.clone();
        self.events.push(Event {
            sequence: self.events.len() as u64 + 1,
            phase,
            kind: self.action.kind,
        });
    }
    fn schedule(&mut self) {
        self.transition(if self.action.approval || self.parent.is_some() {
            Phase::Waiting
        } else {
            Phase::Ready
        });
    }
    fn valid(&self, a: &Action) -> bool {
        [&a.id, &a.input_ref, &a.capability]
            .into_iter()
            .all(|x| valid(x))
            && self.spec.grants.contains(&a.capability)
            && !self.receipts.contains_key(&a.id)
    }
}
fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}
fn denied() -> Error {
    Error("durable operation unavailable".into())
}
fn encode<T: Serialize>(value: &T) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(|_| denied())
}
fn key<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| denied())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access<'a> {
    Observe,
    Subscribe(&'a str),
    Admit,
    Claim,
    Execute(&'a str),
    Decide,
    Reconcile,
    Cancel,
    Fork,
}
/// The host installs this check against live principal and release policy.
pub struct Queue<'a> {
    store: &'a dyn StateStore,
    scope: String,
    owner: &'a str,
    release: &'a str,
    policy: &'a str,
    check: &'a dyn Fn(&str, Access<'_>) -> bool,
}
pub struct Lease {
    scope: String,
    run: String,
    worker: String,
    fence: u64,
}
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub revision: u64,
    pub remaining: u32,
    pub phase: Phase,
    pub parent: Option<(String, u64)>,
    pub events: Vec<Event>,
}
/// Build the next action using protected references. The worker must support
/// the pinned format and validate its own typed model or tool contract.
pub struct Outcome {
    pub receipt_ref: String,
    pub next: Option<Action>,
}
pub struct Dispatch<'a> {
    pub action: &'a Action,
    pub previous: &'a BTreeMap<String, String>,
    pub effect_key: String,
}
impl<'a> Queue<'a> {
    pub fn open(
        store: &'a dyn StateStore,
        tenant: &str,
        application: &str,
        owner: &'a str,
        release: &'a str,
        policy: &'a str,
        check: &'a dyn Fn(&str, Access<'_>) -> bool,
    ) -> Result<Self> {
        let caps = store.capabilities();
        if !caps.persistent || !caps.fenced_revisions {
            return Err(Error("durable turns unsupported".into()));
        }
        if ![tenant, application, owner, release, policy]
            .into_iter()
            .all(valid)
        {
            return Err(denied());
        }
        Ok(Self {
            store,
            scope: key(&("agent-turn-v1", tenant, application, owner))?,
            owner,
            release,
            policy,
            check,
        })
    }
    fn permit(&self, run: &str, access: Access<'_>) -> Result<()> {
        if !valid(run) || !(self.check)(run, access) {
            return Err(denied());
        }
        Ok(())
    }
    fn read(&self, run: &str) -> Result<(u64, Checkpoint)> {
        let row = self.store.load(&self.scope, run)?.ok_or_else(denied)?;
        let state: Checkpoint = serde_json::from_value(row.value).map_err(|_| denied())?;
        if state.format != 1
            || state.spec.owner != self.owner
            || state.spec.release != self.release
            || state.spec.policy != self.policy
        {
            return Err(Error("incompatible checkpoint".into()));
        }
        Ok((row.revision, state))
    }
    fn update(&self, run: &str, rev: u64, c: &Checkpoint, lease: bool) -> Result<u64> {
        let until = if lease {
            c.expires.min(c.spec.deadline_ms)
        } else {
            c.spec.deadline_ms
        };
        self.store
            .commit_before(&self.scope, run, rev, until, encode(c)?)
    }
    pub fn admit(&self, id: &str, spec: Admission) -> Result<u64> {
        self.permit(id, Access::Admit)?;
        if spec.owner != self.owner
            || spec.policy != self.policy
            || spec.release != self.release
            || !valid(&spec.agent)
            || !valid(&spec.input_ref)
            || !(1..=1024).contains(&spec.calls)
            || spec.grants.len() > 256
            || spec.deadline_ms <= unix_time_ms()
            || spec.deadline_ms > i64::MAX as u64
        {
            return Err(denied());
        }
        let mut c = Checkpoint {
            format: 1,
            remaining: spec.calls,
            action: spec.first.clone(),
            spec,
            receipts: BTreeMap::new(),
            events: vec![],
            phase: Phase::Ready,
            worker: String::new(),
            expires: 0,
            fence: 0,
            parent: None,
        };
        if !c.valid(&c.action) {
            return Err(denied());
        }
        c.schedule();
        match self
            .store
            .compare_exchange(&self.scope, id, None, encode(&c)?)
        {
            Ok(r) => Ok(r),
            Err(e) => match self.read(id) {
                Ok((rev, existing)) if existing.spec == c.spec && existing.parent.is_none() => {
                    Ok(rev)
                }
                _ => Err(e),
            },
        }
    }
    pub fn inspect(&self, id: &str) -> Result<Snapshot> {
        self.permit(id, Access::Observe)?;
        let (revision, c) = self.read(id)?;
        Ok(Snapshot {
            revision,
            remaining: c.remaining,
            phase: c.phase,
            parent: c.parent,
            events: c.events,
        })
    }
    pub fn claim(&self, id: &str, worker: &str, ttl_ms: u64) -> Result<Lease> {
        self.permit(id, Access::Claim)?;
        let (rev, mut c) = self.read(id)?;
        let now = unix_time_ms();
        if !valid(worker)
            || !(1..=3600000).contains(&ttl_ms)
            || c.expires > now
            || c.phase != Phase::Ready
            || c.remaining == 0
        {
            return Err(denied());
        }
        c.fence = c.fence.checked_add(1).ok_or_else(denied)?;
        c.worker = worker.into();
        c.expires = now.saturating_add(ttl_ms);
        self.update(id, rev, &c, true)?;
        Ok(Lease {
            scope: self.scope.clone(),
            run: id.into(),
            worker: worker.into(),
            fence: c.fence,
        })
    }
    fn finish(
        &self,
        id: &str,
        rev: u64,
        mut c: Checkpoint,
        result: Outcome,
        lease: bool,
    ) -> Result<u64> {
        if c.phase != Phase::InFlight || !valid(&result.receipt_ref) {
            return Err(denied());
        }
        c.receipts.insert(c.action.id.clone(), result.receipt_ref);
        if let Some(next) = result.next {
            if !c.valid(&next) || c.remaining == 0 {
                return Err(denied());
            }
            c.action = next;
            c.schedule();
        } else {
            c.transition(Phase::Completed)
        }
        if !lease {
            c.expires = 0;
        }
        self.update(id, rev, &c, lease)
    }
    /// One callback per durable intent. An interrupted callback, including
    /// paid inference, must be reconciled by an operator before proceeding.
    pub fn recover(
        &self,
        lease: &Lease,
        dispatch: impl FnOnce(Dispatch<'_>) -> Result<Outcome>,
    ) -> Result<u64> {
        let id = &lease.run;
        self.permit(id, Access::Claim)?;
        let (rev, mut c) = self.read(id)?;
        if c.phase == Phase::InFlight {
            return Err(Error("reconciliation required".into()));
        }
        if lease.scope != self.scope
            || c.worker != lease.worker
            || c.fence != lease.fence
            || c.phase != Phase::Ready
            || c.remaining == 0
            || !c.valid(&c.action)
        {
            return Err(denied());
        }
        self.permit(id, Access::Execute(&c.action.capability))?;
        c.remaining -= 1;
        c.transition(Phase::InFlight);
        let intent = self.update(id, rev, &c, true)?;
        let effect_key = key(&(&self.scope, id, &c.action.id))?;
        self.permit(id, Access::Execute(&c.action.capability))?;
        if self.read(id)?.0 != intent || unix_time_ms() >= c.expires.min(c.spec.deadline_ms) {
            return Err(denied());
        }
        let result = dispatch(Dispatch {
            action: &c.action,
            previous: &c.receipts,
            effect_key,
        })?;
        self.finish(id, intent, c, result, true)
    }
    pub fn reconcile(
        &self,
        id: &str,
        expected: u64,
        action: &str,
        verified: Outcome,
    ) -> Result<u64> {
        self.permit(id, Access::Reconcile)?;
        let (rev, c) = self.read(id)?;
        if rev != expected || c.action.id != action || c.expires > unix_time_ms() {
            return Err(denied());
        }
        self.finish(id, rev, c, verified, false)
    }
    pub fn resume(&self, id: &str, expected: u64, action: &str, allow: bool) -> Result<u64> {
        self.permit(id, Access::Decide)?;
        let (rev, mut c) = self.read(id)?;
        if rev != expected || c.phase != Phase::Waiting || c.action.id != action {
            return Err(denied());
        }
        self.permit(id, Access::Execute(&c.action.capability))?;
        c.transition(if allow { Phase::Ready } else { Phase::Rejected });
        c.expires = 0;
        self.update(id, rev, &c, false)
    }
    pub fn cancel(&self, id: &str, expected: u64) -> Result<u64> {
        self.permit(id, Access::Cancel)?;
        let (rev, mut c) = self.read(id)?;
        if rev != expected
            || matches!(
                c.phase,
                Phase::Completed | Phase::Rejected | Phase::Cancelled
            )
        {
            return Err(denied());
        }
        c.transition(Phase::Cancelled);
        self.store
            .compare_exchange(&self.scope, id, Some(rev), encode(&c)?)
    }
    pub fn fork(&self, id: &str, expected: u64, child: &str) -> Result<u64> {
        self.permit(id, Access::Fork)?;
        self.permit(child, Access::Admit)?;
        let (rev, mut c) = self.read(id)?;
        if rev != expected
            || !matches!(c.phase, Phase::Waiting | Phase::Ready)
            || c.spec.deadline_ms <= unix_time_ms()
        {
            return Err(denied());
        }
        c.parent = Some((id.into(), rev));
        c.expires = 0;
        c.worker.clear();
        c.fence = 0;
        c.events.clear();
        c.schedule();
        self.store
            .compare_exchange(&self.scope, child, None, encode(&c)?)
    }
    pub fn subscribe(&self, id: &str, subscriber: &str) -> Result<Subscription<'_>> {
        self.permit(id, Access::Observe)?;
        self.permit(id, Access::Subscribe(subscriber))?;
        if !valid(subscriber) {
            return Err(denied());
        }
        let scope = key(&("offsets", &self.scope, subscriber))?;
        Ok(Subscription {
            queue: self,
            subscriber: subscriber.into(),
            scope,
            run: id.into(),
            delivered: 0,
        })
    }
}
pub struct Subscription<'a> {
    subscriber: String,
    queue: &'a Queue<'a>,
    scope: String,
    run: String,
    delivered: u64,
}
impl Subscription<'_> {
    fn offset(&self) -> Result<(Option<u64>, u64)> {
        self.queue
            .permit(&self.run, Access::Subscribe(&self.subscriber))?;
        match self.queue.store.load(&self.scope, &self.run)? {
            None => Ok((None, 0)),
            Some(row) => Ok((Some(row.revision), row.value.as_u64().ok_or_else(denied)?)),
        }
    }
    pub fn poll(&mut self) -> Result<Vec<Event>> {
        let (_, after) = self.offset()?;
        let events: Vec<_> = self
            .queue
            .inspect(&self.run)?
            .events
            .into_iter()
            .filter(|e| e.sequence > after)
            .take(64)
            .collect();
        self.delivered = events.last().map_or(after, |e| e.sequence);
        Ok(events)
    }
    pub fn acknowledge(&self, sequence: u64) -> Result<()> {
        self.queue.permit(&self.run, Access::Observe)?;
        let (rev, current) = self.offset()?;
        if sequence > self.delivered || sequence < current {
            return Err(denied());
        }
        if sequence > current {
            self.queue
                .store
                .compare_exchange(&self.scope, &self.run, rev, sequence.into())?;
        }
        Ok(())
    }
}
