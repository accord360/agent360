//! Read-only Studio and CLI views. Account IDs, credential handles and subject
//! identifiers never appear in the projection.
use super::*;
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub workflow: String,
    pub trigger: String,
    pub target: Option<String>,
    pub revision: String,
    pub proposed: Option<Policy>,
}
// The principal stays server-side. The revision binds this preview to the real subject.
fn display_policy(p: &Policy) -> Policy {
    let mut safe = p.clone();
    if let Mode::System { principal } = &mut safe.mode {
        principal.clear();
    }
    safe
}
impl<S: RunStore> Application<'_, S> {
    pub fn services_overview(&self, access: DiscoveryScope<'_>, assign: bool) -> Result<Value> {
        let plan = &self.settings.selected.plan;
        let all = matches!(access, DiscoveryScope::All);
        let visible = |key: &str| match access {
            DiscoveryScope::All => true,
            DiscoveryScope::Only(keys) => keys.contains(key),
        };
        let records = if plan.services.definitions.is_empty() {
            Records::default()
        } else {
            self.service_directory()?.load()?.1
        };
        let mut services = vec![];
        let mut routes = vec![];
        for (key, def) in &plan.services.definitions {
            if !visible(key) {
                continue;
            }
            let setup = |owner: Owner| {
                records
                    .configs
                    .values()
                    .any(|c| c.owner == owner && c.enabled && c.target == def.target)
            };
            let ready = records.grants.values().any(|g| {
                g.data.owner == Owner::System
                    && records.configs[&g.data.config].target == def.target
                    && records.valid(g, &g.data.scopes)
            });
            let mut view = json!({"key":key,"kind":def.target.kind,"name":def.target.id});
            if all {
                view["operations"] = json!(def.contracts.keys().collect::<Vec<_>>());
                view["apps"] = json!(
                    plan.services
                        .edges
                        .iter()
                        .filter(|e| def.target.kind == Kind::Server && def.target.id == e.server)
                        .map(|e| json!({"name":e.app,"operation":e.selector,"scopes":e.scopes}))
                        .collect::<Vec<_>>()
                );
                view["personalSetup"] = json!(setup(Owner::User));
                view["systemSetup"] = json!(setup(Owner::System));
                view["provisioned"] = json!(ready);
            }
            services.push(view);
        }
        for (key, b) in &self.triggered_workflows {
            let id = route(&b.trigger, b.target.as_deref());
            if !visible(&format!("route/{id}")) || !visible(&format!("workflow/{}", b.workflow)) {
                continue;
            }
            let policy = plan.routes.get(key);
            let mut item = json!({"workflow":b.workflow,"trigger":b.trigger,"target":b.target});
            if all {
                item["mode"] = json!(match policy.map(|p| &p.mode) {
                    Some(Mode::User) => "user",
                    Some(Mode::System { .. }) => "system",
                    None if b.trigger == "user-message" => "verified user",
                    _ => "no service access",
                });
                if let Some(p) = policy {
                    let m = self.service_manifest(&b.workflow)?;
                    item["revision"] = json!(git::digest(&(&m.revision, p))?);
                    item["access"] = self.access_rows(&records, &id, p, &m, assign)?;
                    if assign {
                        item["policy"] = json!(display_policy(p));
                    }
                }
            }
            routes.push(item);
        }
        Ok(json!({"services":services,"routes":routes,"assign":all&&assign}))
    }
    fn access_rows(
        &self,
        r: &Records,
        id: &str,
        p: &Policy,
        m: &Manifest,
        assign: bool,
    ) -> Result<Value> {
        let plan = &self.settings.selected.plan;
        let mut rows = vec![];
        for a in p.assignments(m)? {
            let n = &a.need;
            let mut slots = vec![];
            let mut ready = false;
            for ((route, slot), connection) in &plan.deployment.slots {
                if route != id {
                    continue;
                }
                let Some(g) = r.grants.get(connection) else {
                    continue;
                };
                let c = &r.configs[&g.data.config];
                let Some(driver) = &plan.deployment.driver else {
                    continue;
                };
                let mut candidate = a.clone();
                candidate.slot = Some(slot.clone());
                if p.mode == Mode::User {
                    candidate.source = Provenance::Shared
                }
                if c.target != n.target
                    || g.data.owner != Owner::System
                    || !r.valid(g, &n.scopes)
                    || matches!(&p.mode,Mode::System{principal} if *principal!=g.data.principal)
                    || !driver.assignment_allowed(route, slot, connection, &candidate)
                    || !driver.supports(plan.services.get(&n.target.key())?, n, &c.method)
                {
                    continue;
                }
                if a.slot.as_ref() == Some(slot) {
                    ready = true
                }
                if assign {
                    slots.push(slot)
                }
            }
            let status = if a.source == Provenance::Personal {
                if r.configs.values().any(|c| {
                    c.target == n.target
                        && c.enabled
                        && c.owner == Owner::User
                        && n.scopes.is_subset(&c.allowed)
                }) {
                    "checked at run time"
                } else {
                    "setup required"
                }
            } else if ready {
                "ready"
            } else {
                "assignment unavailable"
            };
            rows.push(json!({"key":n.id()?,"service":n.target.key(),"operation":n.operation,"path":n.path,"resource":n.resource,"reasons":n.reasons,"required":n.scopes,"source":a.source,"slot":a.slot,"eligible":slots,"status":status,"conditional":n.conditional}));
        }
        Ok(json!(rows))
    }
    pub fn preview_policy(&self, review: &Review) -> Result<Value> {
        let plan = &self.settings.selected.plan;
        let key = (review.trigger.clone(), review.target.clone());
        let b = self.triggered_workflows.get(&key).ok_or_else(denied)?;
        check(b.workflow == review.workflow)?;
        let m = self.service_manifest(&b.workflow)?;
        let live = plan.routes.get(&key).ok_or_else(denied)?;
        let mut next = review.proposed.clone().ok_or_else(denied)?;
        check(next.mode == display_policy(live).mode)?;
        next.mode = live.mode.clone();
        check(git::digest(&(&m.revision, live))? == review.revision)?;
        let directory = self.service_directory()?;
        let r = directory.load()?.1;
        let id = route(&review.trigger, review.target.as_deref());
        let before = self.access_rows(&r, &id, live, &m, true)?;
        let after = self.access_rows(&r, &id, &next, &m, true)?;
        check(after.as_array().is_some_and(|a| {
            a.iter()
                .all(|row| row["status"] != "assignment unavailable")
        }))?;
        let changed = before
            .as_array()
            .into_iter()
            .flatten()
            .zip(after.as_array().into_iter().flatten())
            .filter(|(a, b)| a != b)
            .map(|(a, b)| json!({"from":a,"to":b}))
            .collect::<Vec<_>>();
        Ok(json!({"revision":review.revision,"changes":changed,"tested":false}))
    }
}
impl<S: RunStore> Application<'_, S> {
    /// Authorizations already checked by studio_trace. Show the recorded policy,
    /// never a live user account, challenge, credential or pending exchange.
    pub(crate) fn recorded_access(&self, run: &crate::GraphRun) -> Result<Value> {
        let ctx = &run.context;
        let Some(revision) = ctx.service_revision.as_ref() else {
            return Ok(Value::Null);
        };
        let d = self.service_directory()?;
        let root = ctx.control_root.as_deref().ok_or_else(denied)?;
        let row = d
            .store
            .load(&self.service_scope(), root)?
            .ok_or_else(denied)?;
        let pin: Pin = serde_json::from_value(row.value).map_err(|_| denied())?;
        check(revision == &pin.revision && ctx.caller == pin.subject)?;
        let assignments=pin.assignments.iter().map(|a|json!({"service":a.need.target.key(),"operation":a.need.operation,"source":a.source,"path":a.need.path})).collect::<Vec<_>>();
        Ok(
            json!({"mode":if pin.mode==Mode::User{"user"}else{"system"},"waiting":run.steps.values().any(|s|s.status=="waiting_for_connection"),"assignments":assignments}),
        )
    }
}
