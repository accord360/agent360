use super::policy::Pin;
use super::*;
use crate::{IncomingEvent, TriggeredWorkflow};

pub fn route(trigger: &str, target: Option<&str>) -> String {
    json!([trigger, target]).to_string()
}
fn safe_input(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.iter().all(|(k, v)| {
            !matches!(
                k.as_str(),
                "subject"
                    | "connection_id"
                    | "credential_ref"
                    | "principal"
                    | "execution_identity"
                    | "connection_slot"
                    | "as_user"
                    | "account_override"
            ) && safe_input(v)
        }),
        Value::Array(a) => a.iter().all(safe_input),
        _ => true,
    }
}
impl Records {
    pub(super) fn personal<'a>(&'a self, subject: &str, n: &Need) -> Result<Option<&'a Grant>> {
        let mut all = self.grants.values().filter(|g| {
            g.data.owner == Owner::User
                && g.data.principal == subject
                && self
                    .configs
                    .get(&g.data.config)
                    .is_some_and(|c| c.target == n.target)
        });
        let first = all.next();
        if all.next().is_some() {
            return Err(Error(
                "choose a single personal account in connection settings".into(),
            ));
        }
        Ok(first)
    }
    pub(super) fn usable<'a>(
        &'a self,
        plan: &Plan,
        pin: &Pin,
        a: &Assignment,
    ) -> Result<Option<&'a Grant>> {
        let driver = plan.deployment.driver.as_ref().ok_or_else(denied)?;
        let n = &a.need;
        let def = plan.services.get(&n.target.key())?;
        check(
            def.target == n.target
                && def.audience == n.audience
                && driver.permits(&pin.subject, &pin.mode, n),
        )?;
        let id = n.id()?;
        let personal = a.source == Provenance::Personal;
        let g = if let Some(connection) = pin.selected.get(&id) {
            self.grants.get(connection).ok_or_else(denied)?
        } else {
            check(personal && pin.mode == Mode::User)?;
            let Some(g) = self.personal(&pin.subject, n)? else {
                return Ok(None);
            };
            g
        };
        let config = self.configs.get(&g.data.config).ok_or_else(denied)?;
        check(
            config.target == n.target
                && config.enabled
                && n.scopes.is_subset(&config.allowed)
                && driver.supports(def, n, &config.method),
        )?;
        match &pin.mode {
            Mode::User if personal => {
                check(g.data.owner == Owner::User && g.data.principal == pin.subject)?
            }
            Mode::User => check(a.source == Provenance::Shared && g.data.owner == Owner::System)?,
            Mode::System { principal } => check(
                !personal
                    && g.data.owner == Owner::System
                    && g.data.principal == *principal
                    && pin.subject == *principal,
            )?,
        }
        if !personal {
            let slot = a.slot.as_deref().ok_or_else(denied)?;
            check(driver.assignment_allowed(&pin.route, slot, &g.data.id, a))?;
        }
        if !self.valid(g, &n.scopes) {
            check(personal)?;
            return Ok(None);
        }
        Ok(Some(g))
    }
}
impl Plan {
    fn pin(
        &self,
        r: &Records,
        b: &TriggeredWorkflow,
        m: &Manifest,
        caller: &VerifiedCaller,
        event: &IncomingEvent,
    ) -> Result<Pin> {
        let policy = self
            .routes
            .get(&(b.trigger.clone(), b.target.clone()))
            .ok_or_else(|| Error("missing trigger execution policy".into()))?;
        check(safe_input(&event.payload))?;
        let subject = match &policy.mode {
            Mode::User => {
                check(event.surface.is_some() && event.thread.is_some())?;
                caller.id().to_owned()
            }
            Mode::System { principal } => {
                check(event.surface.is_none())?;
                principal.clone()
            }
        };
        let route = route(&b.trigger, b.target.as_deref());
        let mut selected = Map::new();
        let assignments = policy.assignments(m)?;
        for a in &assignments {
            if let Some(slot) = &a.slot {
                let id = self
                    .deployment
                    .slots
                    .get(&(route.clone(), slot.clone()))
                    .ok_or_else(denied)?;
                selected.insert(a.need.id()?, id.clone());
            } else if let Some(g) = r.personal(&subject, &a.need)? {
                selected.insert(a.need.id()?, g.data.id.clone());
            }
        }
        let revision = git::digest(&(&route, policy, &m.revision))?;
        let pin = Pin {
            subject,
            mode: policy.mode.clone(),
            assignments,
            selected,
            revision,
            route,
            origin: event.surface.clone().zip(event.thread.clone()),
        };
        for a in &pin.assignments {
            if a.slot.is_some() || !a.need.conditional {
                r.usable(self, &pin, a)?;
            }
        }
        Ok(pin)
    }
}
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn service_admission(
        &self,
        b: &TriggeredWorkflow,
        caller: &VerifiedCaller,
        event: &IncomingEvent,
    ) -> Result<Option<Pin>> {
        let plan = &self.settings.selected.plan;
        if plan.access.is_empty() && plan.routes.is_empty() {
            return Ok(None);
        }
        let m = self.service_manifest(&b.workflow)?;
        if m.needs.is_empty()
            && !plan
                .routes
                .contains_key(&(b.trigger.clone(), b.target.clone()))
        {
            return Ok(None);
        }
        let d = self.service_directory()?;
        Ok(Some(plan.pin(&d.load()?.1, b, &m, caller, event)?))
    }
    pub(crate) fn service_activate(&self) -> Result<()> {
        let plan = &self.settings.selected.plan;
        if plan.access.is_empty() && plan.routes.is_empty() {
            return Ok(());
        }
        let d = self.service_directory()?;
        let r = d.load()?.1;
        for key in plan.routes.keys() {
            check(self.triggered_workflows.contains_key(key))?;
        }
        for b in self.triggered_workflows.values() {
            let m = self.service_manifest(&b.workflow)?;
            let Some(policy) = plan.routes.get(&(b.trigger.clone(), b.target.clone())) else {
                if m.needs.is_empty() {
                    continue;
                }
                return Err(Error(format!(
                    "trigger requires an execution policy for {}",
                    b.workflow
                )));
            };
            let assignments = policy.assignments(&m)?;
            let user = policy.mode == Mode::User;
            check(
                user == matches!(
                    self.triggers.get(&b.trigger),
                    Some(crate::Trigger::UserMessage)
                ),
            )?;
            for a in &assignments {
                if let Some(slot) = &a.slot {
                    let route = route(&b.trigger, b.target.as_deref());
                    let conn = plan
                        .deployment
                        .slots
                        .get(&(route.clone(), slot.clone()))
                        .ok_or_else(|| {
                            Error(format!(
                                "missing authorized assignment for {}",
                                a.need.target.key()
                            ))
                        })?;
                    let g = r.grants.get(conn).ok_or_else(|| {
                        Error(format!(
                            "provision a system connection for {}",
                            a.need.target.key()
                        ))
                    })?;
                    let c = r.configs.get(&g.data.config).ok_or_else(denied)?;
                    let driver = plan.deployment.driver.as_ref().ok_or_else(denied)?;
                    if !(c.target == a.need.target
                        && g.data.owner == Owner::System
                        && r.valid(g, &a.need.scopes)
                        && driver.assignment_allowed(&route, slot, conn, a)
                        && driver.supports(plan.services.get(&c.target.key())?, &a.need, &c.method))
                    {
                        return Err(Error(format!(
                            "review access and scopes for {}",
                            a.need.target.key()
                        )));
                    }
                    if let Mode::System { principal } = &policy.mode {
                        check(g.data.principal == *principal)?;
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn service_scope(&self) -> String {
        json!(["service-run.v1", self.application_key()]).to_string()
    }
    pub(crate) fn retain_service_pin(&self, run: &str, p: &Pin) -> Result<()> {
        let d = self.service_directory()?;
        let scope = self.service_scope();
        if let Some(v) = d.store.load(&scope, run)? {
            return check(v.value == json!(p));
        }
        if d.store
            .compare_exchange(&scope, run, None, json!(p))
            .is_err()
        {
            check(
                d.store
                    .load(&scope, run)?
                    .is_some_and(|v| v.value == json!(p)),
            )?
        }
        Ok(())
    }
    pub(crate) fn service_pin(&self, ctx: &Invocation) -> Result<Pin> {
        let root = ctx.control_root.as_ref().ok_or_else(denied)?;
        let d = self.service_directory()?;
        let mut p: Pin = serde_json::from_value(
            d.store
                .load(&self.service_scope(), root)?
                .ok_or_else(denied)?
                .value,
        )
        .map_err(|_| denied())?;
        check(
            ctx.caller == p.subject
                && ctx.service_revision.as_ref() == Some(&p.revision)
                && ctx.application == self.application_key(),
        )?;
        let plan = &self.settings.selected.plan;
        let key: (String, Option<String>) = serde_json::from_str(&p.route).map_err(|_| denied())?;
        let b = self.triggered_workflows.get(&key).ok_or_else(denied)?;
        let policy = plan.routes.get(&key).ok_or_else(denied)?;
        let m = self.service_manifest(&b.workflow)?;
        check(git::digest(&(&p.route, policy, &m.revision))? == p.revision)?;
        if let Some(saved) = d
            .store
            .load(&format!("{}:personal", self.service_scope()), root)?
        {
            let extra: Map<String, String> =
                serde_json::from_value(saved.value).map_err(|_| denied())?;
            for (k, v) in extra {
                p.selected.entry(k).or_insert(v);
            }
        }
        Ok(p)
    }
    pub(crate) fn protected_call(
        &self,
        service: &str,
        operation: &str,
        input: Value,
        ctx: &Invocation,
    ) -> Result<Value> {
        ctx.check_control()?;
        check(safe_input(&input))?;
        let p = self.service_pin(ctx)?;
        let plan = &self.settings.selected.plan;
        let d = self.service_directory()?;
        let (version, r) = d.load()?;
        let driver = plan.deployment.driver.as_ref().ok_or_else(denied)?;
        let mut leases = vec![];
        for a in p.assignments.iter().filter(|a| {
            a.need.path == ctx.placement_path
                && a.need.source == service
                && a.need.operation == operation
        }) {
            let g = r.usable(plan, &p, a)?.ok_or_else(denied)?;
            check(p.selected.get(&a.need.id()?) == Some(&g.data.id))?;
            let c = &r.configs[&g.data.config];
            leases.push(Lease {
                need: &a.need,
                source: a.source,
                credential_ref: &g.data.credential_ref,
                method: &c.method,
                version: g.data.version,
            });
        }
        check(!leases.is_empty())?;
        let key = git::digest(&(
            &p.subject,
            &p.revision,
            &ctx.control_root,
            &ctx.run_id,
            &ctx.step_id,
            &ctx.placement_path,
            service,
            operation,
            &input,
        ))?;
        let receipt = format!("{}:operations", self.service_scope());
        let audit = json!({"subject":git::digest(&p.subject)?,"mode":if p.mode==Mode::User{"user"}else{"system"},"path":ctx.placement_path,"service":service,"operation":operation,"revision":p.revision,"dependencies":leases.iter().map(|v|json!({"target":v.need.target.key(),"provenance":v.source,"version":v.version})).collect::<Vec<_>>()});
        if let Some(v) = d.store.load(&receipt, &key)? {
            check(v.value["completed"] == true)?;
            return Ok(v.value["result"].clone());
        }
        d.store.compare_exchange(
            &receipt,
            &key,
            None,
            json!({"audit":audit,"completed":false}),
        )?;
        ctx.check_control()?;
        check(version == d.load()?.0)?;
        let result = if let Some(invoke) = plan.local.get(service) {
            check(leases.len() == 1)?;
            invoke(
                operation,
                input,
                &leases[0].need.resource,
                leases[0].credential_ref,
            )
        } else {
            driver.execute(Request {
                subject: &p.subject,
                mode: &p.mode,
                operation,
                service,
                input: &input,
                idempotency_key: &key,
                leases: &leases,
            })
        }
        .map_err(|_| Error("service outcome requires reconciliation".into()))?;
        check(version == d.load()?.0 && result.to_string().len() <= 65536)?;
        for a in p.assignments.iter().filter(|a| {
            a.need.path == ctx.placement_path
                && a.need.source == service
                && a.need.operation == operation
        }) {
            r.usable(plan, &p, a)?.ok_or_else(denied)?;
        }
        ctx.check_control()?;
        d.store.compare_exchange(
            &receipt,
            &key,
            Some(1),
            json!({"audit":audit,"completed":true,"result":result}),
        )?;
        Ok(result)
    }
}
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn read_skill_resource(
        &self,
        ctx: &Invocation,
        id: &str,
        file: Option<&str>,
    ) -> Result<String> {
        ctx.check_control()?;
        let pin = self.service_pin(ctx)?;
        let records = self.service_directory()?.load()?.1;
        let plan = &self.settings.selected.plan;
        let access = plan
            .access
            .iter()
            .find(|a| {
                a.skill.as_ref().is_some_and(|s| s.0 == id)
                    && file.is_none_or(|f| a.files.contains(f))
                    && ctx.placement_path.last() == Some(&format!("{}/{}", a.owner, a.placement))
            })
            .ok_or_else(denied)?;
        let mut found = false;
        for a in pin.assignments.iter().filter(|a| {
            a.need.path == ctx.placement_path
                && a.need.source == access.service
                && a.need.operation == access.operation
        }) {
            let g = records.usable(plan, &pin, a)?.ok_or_else(denied)?;
            check(pin.selected.get(&a.need.id()?) == Some(&g.data.id))?;
            found = true;
        }
        check(found)?;
        plan.skills.get(id).ok_or_else(denied)?(
            &access.skill.as_ref().ok_or_else(denied)?.1,
            &access.capability(),
            file,
        )
    }
}
