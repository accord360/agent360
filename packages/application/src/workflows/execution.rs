use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    pub id: String,
    pub workflow: String,
    pub input: Value,
    #[serde(default = "object")]
    pub state: Value,
    pub deadline_ms: u64,
    #[serde(default = "native")]
    pub runner: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub path: String,
    pub revision: u64,
    pub value: Value,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub id: String,
    pub revision: u64,
    pub path: String,
    pub input: Value,
    #[serde(default)]
    pub state: Option<Value>,
    #[serde(default)]
    pub prior_outputs: Map<String, Value>,
}

impl Engine {
    pub fn start(&self, caller: &VerifiedCaller, s: Start) -> Result<Snapshot> {
        self.allow(caller.id(), Permission::Start, &s.workflow)?;
        check(name(&s.id) && s.deadline_ms > unix_time_ms() && s.deadline_ms < i64::MAX as u64)?;
        check(!s.id.starts_with("scheduled-"))?;
        let plan = self.plan(&s.workflow, &s.runner)?;
        self.admit(caller, s, plan)
    }
    pub(super) fn admit(&self, caller: &VerifiedCaller, s: Start, plan: Plan) -> Result<Snapshot> {
        self.allow(caller.id(), Permission::Start, &s.workflow)?;
        self.allow(caller.id(), Permission::Execute, &s.workflow)?;
        self.allow(caller.id(), Permission::Inspect, &s.id)?;
        self.verify_plan(&plan)?;
        check(s.deadline_ms > unix_time_ms())?;
        let d = &plan.defs[&s.workflow];
        validate(&d.input, &s.input)?;
        validate(&d.state, &s.state)?;
        let mut run = Run {
            format: 1,
            owner: caller.id().into(),
            id: s.id,
            plan,
            deadline: s.deadline_ms,
            lease: 0,
            status: Status::Ready,
            initial: s.state.clone(),
            input: s.input,
            state: s.state,
            output: None,
            error: None,
            records: Map::new(),
            events: vec![],
            parent: None,
        };
        run.event("", "admitted");
        self.save(&run, None, None)?;
        self.drive(caller, &run.id)
    }
    fn owned(&self, caller: &VerifiedCaller, id: &str, p: Permission) -> Result<(u64, Run)> {
        self.allow(caller.id(), p, id)?;
        let (rev, r) = self.load(id)?;
        if r.owner != caller.id() {
            return Err(denied());
        }
        Ok((rev, r))
    }
    fn view(&self, caller: &VerifiedCaller, rev: u64, r: &Run) -> Result<Snapshot> {
        self.allow(caller.id(), Permission::Inspect, &r.id)?;
        let mut s = Snapshot {
            id: r.id.clone(),
            workflow: r.plan.workflow.clone(),
            version: r.root().version.clone(),
            status: r.status,
            parent: r.parent.clone(),
            input: r.input.clone(),
            state: r.state.clone(),
            output: r.output.clone(),
            error: r.error.clone(),
            revision: rev,
            questions: Map::new(),
            wakes: Map::new(),
            results: Map::new(),
            selections: Map::new(),
            attempts: Map::new(),
        };
        for (path, rec) in &r.records {
            self.allow(
                caller.id(),
                Permission::ReadStep,
                &format!("{}/{path}", r.id),
            )?;
            if !r.status.terminal() {
                if let Some(q) = &rec.question {
                    s.questions.insert(path.clone(), q.clone());
                }
                if let Some(w) = rec.wake {
                    s.wakes.insert(path.clone(), w);
                }
            }
            if let Some(v) = &rec.output {
                s.results.insert(path.clone(), v.clone());
            }
            if let Some(ids) = &rec.selected {
                s.selections.insert(path.clone(), ids.clone());
            }
            s.attempts.insert(path.clone(), rec.attempts);
        }
        Ok(s)
    }
    pub fn inspect(&self, caller: &VerifiedCaller, id: &str) -> Result<Snapshot> {
        let (rev, r) = self.owned(caller, id, Permission::Inspect)?;
        self.view(caller, rev, &r)
    }
    pub fn observe(&self, caller: &VerifiedCaller, id: &str, after: u64) -> Result<Page> {
        let (rev, r) = self.owned(caller, id, Permission::Observe)?;
        let last = r.events.last().map_or(0, |e| e.sequence);
        check(after <= last)?;
        let gap = r.events.first().is_some_and(|e| e.sequence > after + 1);
        let events: Vec<_> = r
            .events
            .iter()
            .filter(|e| !gap && e.sequence > after)
            .take(64)
            .cloned()
            .collect();
        let cursor = events.last().map_or(last, |e| e.sequence);
        let snapshot = self.view(caller, rev, &r)?;
        self.allow(caller.id(), Permission::Observe, id)?;
        Ok(Page {
            progress: Vec::new(),
            events,
            cursor,
            gap,
            snapshot,
        })
    }
    pub fn answer(&self, caller: &VerifiedCaller, id: &str, a: Answer) -> Result<Snapshot> {
        let (rev, mut r) = self.owned(caller, id, Permission::Answer)?;
        self.allow(
            caller.id(),
            Permission::ReadStep,
            &format!("{id}/{}", a.path),
        )?;
        self.allow(caller.id(), Permission::Execute, &r.plan.workflow)?;
        check(!r.status.terminal() && r.status != Status::Running && unix_time_ms() < r.deadline)?;
        self.verify_plan(&r.plan)?;
        let rec = r.records.get_mut(&a.path).ok_or_else(denied)?;
        let q = rec.question.take().ok_or_else(denied)?;
        check(q.revision == a.revision && rec.answers.len() < 32)?;
        validate(&q.schema, &a.value)?;
        rec.answers.push(a.value);
        r.status = Status::Ready;
        r.event(&a.path, "answered");
        self.save(&r, Some(rev), Some(r.deadline))?;
        self.drive(caller, id)
    }
    pub fn cancel(&self, caller: &VerifiedCaller, id: &str) -> Result<Snapshot> {
        let (rev, mut r) = self.owned(caller, id, Permission::Cancel)?;
        if r.status.terminal() {
            return self.view(caller, rev, &r);
        }
        r.status = Status::Cancelled;
        r.event("", "cancelled");
        let n = self.save(&r, Some(rev), None)?;
        self.notify(id, r.events.last().ok_or_else(invalid)?, None);
        self.view(caller, n, &r)
    }
    pub fn replay(&self, caller: &VerifiedCaller, id: &str, s: Replay) -> Result<Snapshot> {
        let (rev, mut r) = self.owned(caller, id, Permission::Replay)?;
        self.view(caller, rev, &r)?;
        self.allow(caller.id(), Permission::Start, &r.plan.workflow)?;
        self.verify_plan(&r.plan)?;
        self.allow(caller.id(), Permission::Inspect, &s.id)?;
        self.allow(caller.id(), Permission::Execute, &r.plan.workflow)?;
        check(
            name(&s.id)
                && r.id != s.id
                && s.revision == rev
                && unix_time_ms() < r.deadline
                && matches!(
                    r.status,
                    Status::Suspended | Status::Failed | Status::Succeeded
                ),
        )?;
        check(!s.id.starts_with("scheduled-"))?;
        let target = r.records.get(&s.path).ok_or_else(invalid)?.clone();
        check(
            target.input.is_null() == s.input.is_null()
                && std::mem::discriminant(&target.input) == std::mem::discriminant(&s.input),
        )?;
        let mut steps = &r.root().steps;
        let mut parts = s
            .path
            .strip_prefix("root/")
            .ok_or_else(invalid)?
            .split('/')
            .peekable();
        let mut prefix = "root".to_owned();
        let mut parallel = Vec::new();
        let mut schema = &r.root().state;
        let selected = loop {
            let step = steps
                .iter()
                .find(|step| Some(step.id.as_str()) == parts.peek().copied())
                .ok_or_else(invalid)?;
            parts.next();
            prefix.push_str(&format!("/{}", step.id));
            if parts.peek().is_none() {
                break step;
            }
            match &step.op {
                Op::Child { workflow } => {
                    steps = &r.plan.defs[workflow].steps;
                    schema = &r.plan.defs[workflow].state;
                }
                Op::Branch { paths, .. } => {
                    let label = parts.next().ok_or_else(invalid)?;
                    steps = &paths
                        .iter()
                        .find(|p| p.id == label)
                        .ok_or_else(invalid)?
                        .steps;
                    parallel.push((format!("{prefix}/"), format!("{prefix}/{label}/")));
                    prefix.push_str(&format!("/{label}"));
                }
                Op::Repeat { body, .. } | Op::Each { body, .. } => {
                    let index = parts.next().ok_or_else(invalid)?;
                    if matches!(step.op, Op::Each { .. }) {
                        parallel.push((format!("{prefix}/"), format!("{prefix}/{index}/")));
                    }
                    steps = body;
                    prefix.push_str(&format!("/{index}"));
                }
                _ => return Err(invalid()),
            }
        };
        match &selected.op {
            Op::Call { binding } => validate(&self.bindings[binding].input, &s.input)?,
            Op::Child { workflow } => validate(&r.plan.defs[workflow].input, &s.input)?,
            _ if s.path == format!("root/{}", r.root().steps[0].id) => {
                validate(&r.root().input, &s.input)?
            }
            _ => check(target.input == s.input)?,
        }
        if let Some(state) = &s.state {
            validate(schema, state)?;
        }
        // A new answer can change every later data dependency. Never carry an
        // output derived from a previous human decision into the fork.
        let review_order = r
            .records
            .values()
            .filter(|v| !v.answers.is_empty())
            .map(|v| v.order)
            .min();
        // Only a previously successful pure, stateless call in the same
        // sequential block can supply a hypothetical result. Invalidate all
        // later work in that block, even if its input happened to be equal.
        let (block, _) = s.path.rsplit_once('/').ok_or_else(invalid)?;
        let mut replacements = Map::new();
        let mut earliest = target.order;
        for (path, value) in s.prior_outputs {
            let (parent, key) = path.rsplit_once('/').ok_or_else(invalid)?;
            check(parent == block)?;
            let prior = steps
                .iter()
                .take_while(|step| step.id != selected.id)
                .find(|step| step.id == key)
                .ok_or_else(invalid)?;
            let Op::Call { binding } = &prior.op else {
                return Err(denied());
            };
            let b = &self.bindings[binding];
            self.allow(caller.id(), Permission::Execute, binding)?;
            let record = r.records.get(&path).ok_or_else(invalid)?;
            check(
                b.pure
                    && prior.read.is_empty()
                    && prior.write.is_empty()
                    && record.answers.is_empty()
                    && record.output.is_some()
                    && !record.exit
                    && record.order < target.order
                    && review_order.is_none_or(|first| record.order < first),
            )?;
            validate(&b.output, &value)?;
            earliest = earliest.min(record.order);
            replacements.insert(path, value);
        }
        let reviews = r
            .records
            .iter()
            .filter(|(_, v)| !v.answers.is_empty())
            .map(|(p, _)| p.clone())
            .collect::<Vec<_>>();
        r.records.retain(|path, v| {
            (v.order < earliest
                || replacements.contains_key(path)
                || parallel
                    .iter()
                    .any(|(group, chosen)| path.starts_with(group) && !path.starts_with(chosen)))
                && review_order.is_none_or(|first| v.order < first)
                && !s.path.starts_with(&format!("{path}/"))
                && !reviews
                    .iter()
                    .any(|q| q == path || q.starts_with(&format!("{path}/")))
                && v.output.is_some()
                && !v.exit
        });
        for (path, value) in &replacements {
            r.records.get_mut(path).ok_or_else(invalid)?.output = Some(value.clone());
        }
        r.records.insert(
            s.path.clone(),
            Record {
                override_input: Some(s.input),
                after: s.state.unwrap_or_default(),
                ..Default::default()
            },
        );
        r.parent = Some((id.into(), rev, s.path));
        r.id = s.id;
        r.events.clear();
        r.status = Status::Ready;
        r.state = r.initial.clone();
        r.output = None;
        r.error = None;
        r.lease = 0;
        r.event("", "forked");
        for path in replacements.keys() {
            r.event(path, "overridden");
        }
        self.save(&r, None, None)?;
        self.drive(caller, &r.id)
    }
    pub fn drive(&self, caller: &VerifiedCaller, id: &str) -> Result<Snapshot> {
        let (rev, mut r) = self.owned(caller, id, Permission::Inspect)?;
        if r.status.terminal() {
            return self.view(caller, rev, &r);
        }
        self.allow(caller.id(), Permission::Execute, &r.plan.workflow)?;
        self.verify_plan(&r.plan)?;
        let now = unix_time_ms();
        if now >= r.deadline {
            r.status = Status::Cancelled;
            r.error = Some("deadline".into());
            r.event("", "deadline");
            return self.view(caller, self.save(&r, Some(rev), None)?, &r);
        }
        if r.status == Status::Running {
            check(r.lease <= now)?;
        }
        if matches!(r.status, Status::Suspended | Status::Waiting)
            && !r
                .records
                .values()
                .any(|x| x.wake.is_some_and(|t| t <= (self.timer)()))
        {
            return self.view(caller, rev, &r);
        }
        r.lease = r.deadline.min(now + 60_000);
        r.status = Status::Running;
        r.event("", "running");
        let rev = self.save(&r, Some(rev), Some(r.lease))?;
        let lease = r.lease;
        let def = r.root().clone();
        let input = r.input.clone();
        let initial = r.initial.clone();
        let session = Session {
            engine: self,
            id,
            owner: caller.id(),
            lease,
            plan: r.plan.clone(),
            fork: r.parent.is_some(),
            data: Mutex::new((rev, r)),
        };
        let uncertain = session
            .data
            .lock()
            .map_err(|_| invalid())?
            .1
            .records
            .values()
            .any(|v| v.uncertain);
        let result = if uncertain {
            Err(invalid())
        } else {
            session.block(&def, &def.steps, "root", input, initial, 0)
        };
        let (revision, mut run) = session.data.into_inner().map_err(|_| invalid())?;
        if unix_time_ms() >= run.deadline {
            run.status = Status::Cancelled;
            run.error = Some("deadline".into());
        } else if run.records.values().any(|v| v.uncertain) {
            run.status = Status::Uncertain;
            run.error = Some("reconciliation required".into());
        } else {
            match result {
                Ok(Some(done)) if validate(&def.output, &done.value).is_ok() => {
                    run.output = Some(done.value);
                    run.state = done.state;
                    run.status = Status::Succeeded;
                }
                Ok(None) => {
                    run.status = if run.records.values().any(|x| x.question.is_some()) {
                        Status::Suspended
                    } else {
                        Status::Waiting
                    };
                }
                Err(e) if e.0 == "workflow unavailable" => {
                    run.status = Status::PolicyStop;
                    run.error = Some("policy denied".into());
                }
                _ => {
                    run.status = Status::Failed;
                    run.error = Some("workflow step failed".into());
                }
            }
        }
        run.lease = 0;
        let kind = match run.status {
            Status::Succeeded => "finished",
            Status::Waiting => "waiting",
            Status::Suspended => "suspended",
            Status::Cancelled => "cancelled",
            Status::PolicyStop => "policy_stop",
            Status::Uncertain => "uncertain",
            _ => "failed",
        };
        run.event("", kind);
        let n = self.save(
            &run,
            Some(revision),
            if run.status == Status::Cancelled {
                None
            } else {
                Some(lease)
            },
        )?;
        self.notify(id, run.events.last().ok_or_else(invalid)?, None);
        self.view(caller, n, &run)
    }
}
struct Done {
    written: Set<String>,
    value: Value,
    state: Value,
    exit: bool,
}
struct Session<'a> {
    engine: &'a Engine,
    id: &'a str,
    owner: &'a str,
    lease: u64,
    plan: Plan,
    fork: bool,
    data: Mutex<(u64, Run)>,
}
impl Session<'_> {
    fn commit<T>(
        &self,
        path: &str,
        kind: &str,
        f: impl FnOnce(&mut Run) -> Result<T>,
    ) -> Result<T> {
        let mut guard = self.data.lock().map_err(|_| invalid())?;
        let mut next = guard.1.clone();
        let result = f(&mut next)?;
        next.event(path, kind);
        let revision = self.engine.save(&next, Some(guard.0), Some(self.lease))?;
        let event = next.events.last().ok_or_else(invalid)?.clone();
        *guard = (revision, next);
        drop(guard);
        self.engine.notify(self.id, &event, None);
        Ok(result)
    }
    fn block(
        &self,
        d: &Definition,
        steps: &[Step],
        prefix: &str,
        input: Value,
        mut state: Value,
        depth: usize,
    ) -> Result<Option<Done>> {
        check(depth <= 12)?;
        let mut previous = input.clone();
        let mut outputs = Map::new();
        let mut written = Set::new();
        for step in steps {
            let path = format!("{prefix}/{}", step.id);
            let Some(done) = self.step(
                d,
                step,
                &path,
                (&previous, &state, depth),
                || json!({"input":input,"previous":previous,"steps":outputs}),
            )?
            else {
                return Ok(None);
            };
            written.extend(done.written);
            if done.exit {
                return Ok(Some(Done { written, ..done }));
            }
            previous = done.value;
            state = done.state;
            outputs.insert(step.id.clone(), previous.clone());
        }
        Ok(Some(Done {
            written,
            value: previous,
            state,
            exit: false,
        }))
    }
    fn step(
        &self,
        d: &Definition,
        s: &Step,
        path: &str,
        frame: (&Value, &Value, usize),
        source: impl FnOnce() -> Value,
    ) -> Result<Option<Done>> {
        let (previous, state, depth) = frame;
        self.engine.allow(self.owner, Permission::Execute, &d.id)?;
        let saved = self
            .data
            .lock()
            .map_err(|_| invalid())?
            .1
            .records
            .get(path)
            .cloned();
        let input = saved
            .as_ref()
            .and_then(|r| r.override_input.clone())
            .unwrap_or_else(|| previous.clone());
        if let Some(rec) = &saved {
            if let Some(v) = &rec.output {
                return Ok(Some(Done {
                    written: rec.written.clone(),
                    value: v.clone(),
                    state: rec.after.clone(),
                    exit: rec.exit,
                }));
            }
            check(!rec.uncertain)?;
            if rec.question.is_some() || rec.wake.is_some_and(|w| w > (self.engine.timer)()) {
                return Ok(None);
            }
        }
        let rec = self.commit(path, "started", |r| {
            if !r.records.contains_key(path) {
                check(r.records.len() < r.root().max_steps)?;
            }
            let order = r.events.last().map_or(1, |e| e.sequence + 1);
            let v = r.records.entry(path.into()).or_default();
            if v.attempts == 0 {
                v.input = input.clone();
                v.before = state.clone();
                v.order = order;
            }
            check(v.input == input && v.attempts < 128)?;
            v.attempts += 1;
            Ok(v.clone())
        })?;
        let mut next = if rec.after.is_object() {
            rec.after.clone()
        } else {
            state.clone()
        };
        let mut written = rec.written.clone();
        let mut exit = false;
        let output = match &s.op {
            Op::Exit => {
                exit = true;
                input
            }
            Op::Map { fields } => {
                let mut source = source();
                source["previous"] = input;
                let mut out = object();
                for (k, p) in fields {
                    out[k] = source.pointer(p).ok_or_else(invalid)?.clone();
                }
                out
            }
            Op::Ask { prompt, answer } => {
                if let Some(a) = rec.answers.last() {
                    a.clone()
                } else {
                    self.ask(path, prompt.clone(), answer.clone(), &next, &written)?;
                    return Ok(None);
                }
            }
            Op::Sleep { .. } | Op::SleepUntil { .. } => {
                if rec.wake.is_none() {
                    let due = match s.op {
                        Op::Sleep { delay_ms } => (self.engine.timer)().saturating_add(delay_ms),
                        Op::SleepUntil { at_ms } => at_ms,
                        _ => unreachable!(),
                    };
                    if due > (self.engine.timer)() {
                        self.sleep(path, due)?;
                        return Ok(None);
                    }
                }
                input
            }
            Op::Child { workflow } => {
                let child = &self.plan.defs[workflow];
                validate(&child.input, &input)?;
                let mut fields = object();
                for k in &s.read {
                    if let Some(v) = next.get(k) {
                        fields[k] = v.clone();
                    }
                }
                validate(&child.state, &fields)?;
                let Some(done) = self.block(child, &child.steps, path, input, fields, depth + 1)?
                else {
                    return Ok(None);
                };
                validate(&child.output, &done.value)?;
                for k in s.write.intersection(&done.written) {
                    written.insert(k.clone());
                    if let Some(v) = done.state.get(k) {
                        next[k] = v.clone();
                    }
                }
                done.value
            }
            Op::Repeat {
                body,
                pointer,
                equals,
                until,
                limit,
            } => {
                let mut v = input;
                let mut finished = false;
                for i in 0..*limit {
                    let Some(done) =
                        self.block(d, body, &format!("{path}/{i}"), v, next, depth + 1)?
                    else {
                        return Ok(None);
                    };
                    v = done.value;
                    written.extend(done.written);
                    next = done.state;
                    exit = done.exit;
                    if exit || (v.pointer(pointer).ok_or_else(invalid)? == equals) == *until {
                        finished = true;
                        break;
                    }
                }
                check(finished)?;
                v
            }
            Op::Each {
                body,
                concurrency,
                limit,
            } => {
                let items = input.as_array().ok_or_else(invalid)?;
                check(items.len() <= *limit)?;
                let expected = match &body.first().ok_or_else(invalid)?.op {
                    Op::Call { binding } => Some(&self.engine.bindings[binding].input),
                    Op::Child { workflow } => Some(&self.plan.defs[workflow].input),
                    _ => None,
                };
                if let Some(schema) = expected {
                    for item in items {
                        validate(schema, item)?;
                    }
                }
                let mut values = vec![];
                let mut waiting = false;
                for (batch, chunk) in items.chunks(*concurrency).enumerate() {
                    let results = std::thread::scope(|scope| {
                        let jobs = chunk
                            .iter()
                            .enumerate()
                            .map(|(i, item)| {
                                let p = format!("{path}/{}", batch * concurrency + i);
                                let child_state = next.clone();
                                scope.spawn(move || {
                                    self.block(d, body, &p, item.clone(), child_state, depth + 1)
                                })
                            })
                            .collect::<Vec<_>>();
                        jobs.into_iter()
                            .map(|j| j.join().map_err(|_| invalid())?)
                            .collect::<Result<Vec<_>>>()
                    })?;
                    for result in results {
                        if let Some(done) = result {
                            check(!done.exit)?;
                            values.push(done.value)
                        } else {
                            waiting = true
                        }
                    }
                    if waiting {
                        return Ok(None);
                    }
                }
                Value::Array(values)
            }
            Op::Branch { paths, .. } => {
                let selected = match rec.selected {
                    Some(ids) => ids,
                    None => {
                        check(
                            paths
                                .iter()
                                .all(|p| p.always || input.pointer(&p.pointer).is_some()),
                        )?;
                        let ids = paths
                            .iter()
                            .filter(|p| p.always || input.pointer(&p.pointer) == Some(&p.equals))
                            .map(|p| p.id.clone())
                            .collect::<Vec<_>>();
                        self.commit(path, "selected", |r| {
                            r.records.get_mut(path).ok_or_else(invalid)?.selected =
                                Some(ids.clone());
                            Ok(())
                        })?;
                        ids
                    }
                };
                let results = std::thread::scope(|scope| {
                    let jobs = paths
                        .iter()
                        .filter(|p| selected.contains(&p.id))
                        .map(|p| {
                            let prefix = format!("{path}/{}", p.id);
                            let v = input.clone();
                            let branch_state = next.clone();
                            (
                                &p.id,
                                scope.spawn(move || {
                                    self.block(d, &p.steps, &prefix, v, branch_state, depth + 1)
                                }),
                            )
                        })
                        .collect::<Vec<_>>();
                    jobs.into_iter()
                        .map(|(k, j)| Ok((k, j.join().map_err(|_| invalid())??)))
                        .collect::<Result<Vec<_>>>()
                })?;
                let mut map = object();
                for (key, res) in results {
                    let Some(done) = res else { return Ok(None) };
                    check(!done.exit)?;
                    for (k, v) in done.state.as_object().ok_or_else(invalid)? {
                        if done.written.contains(k) {
                            written.insert(k.clone());
                            next[k] = v.clone();
                        }
                    }
                    map[key] = done.value;
                }
                map
            }
            Op::Call { binding } => {
                let b = &self.engine.bindings[binding];
                validate(&b.input, &input)?;
                self.engine
                    .allow(self.owner, Permission::Execute, binding)?;
                if !b.pure {
                    if self.fork {
                        return Err(denied());
                    }
                    self.commit(path, "intent", |r| {
                        r.records.get_mut(path).ok_or_else(invalid)?.uncertain = true;
                        Ok(())
                    })?;
                }
                let mut fields = object();
                for k in &s.read {
                    if let Some(v) = next.get(k) {
                        fields[k] = v.clone();
                    }
                }
                let progress = |v: Value| -> Result<()> {
                    check(v.to_string().len() <= 8192)?;
                    self.engine.allow(
                        self.owner,
                        Permission::ReadStep,
                        &format!("{}/{path}", self.id),
                    )?;
                    self.engine.notify(
                        self.id,
                        &Event {
                            sequence: 0,
                            path: path.into(),
                            kind: "progress".into(),
                            time_ms: unix_time_ms(),
                        },
                        Some(&v),
                    );
                    Ok(())
                };
                let mut c = Context {
                    subject: self.owner,
                    run: self.id,
                    path,
                    metadata: &s.metadata,
                    attempt: rec.attempts,
                    deadline_ms: self.lease,
                    answers: &rec.answers,
                    fields,
                    writes: &s.write,
                    schema: &d.state,
                    changes: Map::new(),
                    progress: &progress,
                };
                let mut called = false;
                let mut task = || {
                    check(!called && unix_time_ms() < self.lease)?;
                    called = true;
                    self.engine
                        .allow(self.owner, Permission::Execute, binding)?;
                    let (n, run) = self.engine.load(self.id)?;
                    check(n > 0 && run.status == Status::Running && run.lease == self.lease)?;
                    (b.call)(input.clone(), &mut c)
                };
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if self.plan.runner == "native" {
                        task()
                    } else {
                        self.engine.runners[&self.plan.runner]
                            .execute(self.id, path, self.lease, &mut task)
                    }
                }))
                .map_err(|_| invalid())??;
                check(called)?;
                let policy = s.retry.as_ref().unwrap_or(&d.retry);
                if b.pure
                    && (matches!(outcome, Outcome::Fail)
                        || (matches!(outcome, Outcome::Retry)
                            && rec.attempts > u32::from(policy.retries)))
                {
                    self.commit(path, "error", |_| Ok(()))?;
                }
                let outcome = match outcome {
                    Outcome::Fail if b.pure => {
                        c.changes.clear();
                        Outcome::Complete(s.on_failure.clone().ok_or_else(invalid)?)
                    }
                    Outcome::Retry if b.pure && rec.attempts > u32::from(policy.retries) => {
                        c.changes.clear();
                        Outcome::Complete(s.on_failure.clone().ok_or_else(invalid)?)
                    }
                    other => other,
                };
                for (k, v) in c.changes {
                    written.insert(k.clone());
                    next[k] = v;
                }
                validate(&d.state, &next)?;
                match outcome {
                    Outcome::Complete(v) => {
                        validate(&b.output, &v)?;
                        v
                    }
                    Outcome::Exit(v) => {
                        validate(&d.output, &v)?;
                        exit = true;
                        v
                    }
                    Outcome::Question { prompt, schema } if b.pure => {
                        self.ask(path, prompt, schema, &next, &written)?;
                        return Ok(None);
                    }
                    Outcome::Retry if b.pure => {
                        self.sleep(path, (self.engine.timer)().saturating_add(policy.delay_ms))?;
                        return Ok(None);
                    }
                    Outcome::PolicyStop => return Err(denied()),
                    _ => return Err(invalid()),
                }
            }
        };
        validate(&d.state, &next)?;
        self.commit(path, if exit { "exit" } else { "completed" }, |run| {
            let v = run.records.get_mut(path).ok_or_else(invalid)?;
            v.written = written.clone();
            v.after = next.clone();
            v.output = Some(output.clone());
            v.uncertain = false;
            v.exit = exit;
            v.wake = None;
            if depth == 0 {
                run.state = next.clone();
            }
            Ok(())
        })?;
        Ok(Some(Done {
            written,
            value: output,
            state: next,
            exit,
        }))
    }
    fn sleep(&self, path: &str, due: u64) -> Result<()> {
        self.commit(path, "waiting", |r| {
            r.records.get_mut(path).ok_or_else(invalid)?.wake = Some(due);
            Ok(())
        })
    }
    fn ask(
        &self,
        path: &str,
        prompt: Value,
        schema: Value,
        state: &Value,
        written: &Set<String>,
    ) -> Result<()> {
        check(prompt.to_string().len() <= 8192)?;
        crate::agent_schema::compile("answer", &schema)?;
        self.commit(path, "suspended", |r| {
            let rec = r.records.get_mut(path).ok_or_else(invalid)?;
            rec.wake = None;
            rec.written = written.clone();
            rec.after = state.clone();
            rec.question = Some(Question {
                prompt,
                schema,
                revision: u64::from(rec.attempts),
            });
            if path.matches('/').count() == 1 {
                r.state = state.clone();
            }
            Ok(())
        })
    }
}

impl Engine {
    /// Recover interrupted or due work under the original subject. Each claim is revision-fenced.
    /// Hosts should partition large deployments by application and poll off the async executor.
    pub fn recover_due(
        &self,
        worker: &VerifiedCaller,
        limit: usize,
    ) -> Result<Vec<(String, Result<Status>)>> {
        self.allow(worker.id(), Permission::Recover, &self.scope)?;
        check((1..=256).contains(&limit))?;
        let now = unix_time_ms();
        let mut candidates = Vec::new();
        for (key, row) in self.db.list(&self.scope)? {
            let Some(id) = key.strip_prefix("run:") else {
                continue;
            };
            let Ok(r) = decode::<Run>(row.value) else {
                candidates.push((u64::MAX, id.to_owned(), String::new()));
                continue;
            };
            if r.format != 1 || r.id != id {
                candidates.push((u64::MAX, id.to_owned(), String::new()));
                continue;
            }
            if !r.status.terminal()
                && (r.deadline <= now
                    || r.status == Status::Ready
                    || (r.status == Status::Running && r.lease <= now)
                    || (r.status != Status::Running
                        && r.records
                            .values()
                            .any(|v| v.wake.is_some_and(|t| t <= (self.timer)()))))
            {
                candidates.push((r.deadline, id.to_owned(), r.owner));
            }
        }
        candidates.sort();
        Ok(candidates
            .into_iter()
            .take(limit)
            .map(|(_, id, owner)| {
                let result = VerifiedCaller::new(&owner)
                    .and_then(|who| self.drive(&who, &id))
                    .map(|s| s.status);
                (id, result)
            })
            .collect())
    }
}
