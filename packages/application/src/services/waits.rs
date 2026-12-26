//! Private connect actions. The adapter owns provider exchange, fixed redirect,
//! PKCE and secret storage. The host binds the callback to the original subject.
use super::*;
use crate::GraphRun;
use agent360_core::{RunStatus, telemetry::TraceContext};
pub struct Challenge<'a> {
    pub state: &'a str,
    pub user: &'a str,
    pub surface: &'a str,
    pub thread: &'a str,
    pub setup: &'a Setup,
    pub need: &'a Need,
    pub expires: u64,
    pub dedupe_key: &'a str,
}
pub struct VerifiedGrant {
    pub account: String,
    pub credential_ref: String,
    pub scopes: Scopes,
    pub expires: u64,
    pub issuer: String,
    pub audience: String,
    pub principal: String,
    pub config: String,
    pub state: String,
}
pub trait ConnectAdapter: Send + Sync {
    /// Private, authenticated web session or private Slack action only. Return
    /// failure when the exact initiating surface cannot be reached privately.
    fn deliver_private(&self, request: Challenge<'_>) -> Result<()>;
    /// Verify state, principal and authorization code with the configured issuer.
    /// Store new credentials externally. Only return the opaque reference.
    fn exchange(&self, request: Challenge<'_>, response: &str) -> Result<VerifiedGrant>;
}
#[derive(Serialize, Deserialize, Clone)]
struct Wait {
    checkpoint: String,
    root: String,
    need: String,
    config: String,
    revision: u64,
    digest: String,
    expires: u64,
    status: String,
    selected: Option<String>,
}
impl<S: RunStore> Application<'_, S> {
    fn wait_scope(&self) -> String {
        format!("{}:connect", self.service_scope())
    }
    fn personal_pin(&self, root: &str, need: &str, id: &str) -> Result<()> {
        let scope = format!("{}:personal", self.service_scope());
        let d = self.service_directory()?;
        for _ in 0..8 {
            let saved = d.store.load(&scope, root)?;
            let mut map: Map<String, String> = if let Some(v) = &saved {
                serde_json::from_value(v.value.clone()).map_err(|_| denied())?
            } else {
                Map::new()
            };
            if let Some(old) = map.get(need) {
                return check(old == id);
            }
            map.insert(need.into(), id.into());
            if d.store
                .compare_exchange(&scope, root, saved.map(|v| v.revision), json!(map))
                .is_ok()
            {
                return Ok(());
            }
        }
        Err(denied())
    }
    pub(crate) fn service_ready(&self, ctx: &Invocation) -> Result<bool> {
        if ctx.service_revision.is_none() {
            return Ok(true);
        }
        let root = ctx.control_root.as_deref().ok_or_else(denied)?;
        let p = self.service_pin(ctx)?;
        let plan = &self.settings.selected.plan;
        let d = self.service_directory()?;
        let r = d.load()?.1;
        let mut pending = vec![];
        for a in &p.assignments {
            let n = &a.need;
            if n.conditional && n.path != ctx.placement_path {
                // Rehydrate the exact selected tool when a callback resumes the step.
                let id = git::digest(&(root, &ctx.run_id, n.id()?, &p.revision))?;
                if !n.path.starts_with(&ctx.placement_path)
                    || d.store.load(&self.wait_scope(), &id)?.is_none()
                {
                    continue;
                }
            }
            if let Some(g) = r.usable(plan, &p, a)? {
                if a.source == Provenance::Personal {
                    self.personal_pin(root, &n.id()?, &g.data.id)?;
                }
            } else {
                check(p.mode == Mode::User && a.source == Provenance::Personal)?;
                pending.push(n);
            }
        }
        if pending.is_empty() {
            return Ok(true);
        }
        let (surface, thread) = p.origin.as_ref().ok_or_else(denied)?;
        let adapter = plan.deployment.connect.as_ref().ok_or_else(denied)?;
        for n in pending {
            let mut matches = r.configs.values().filter(|c| {
                c.owner == Owner::User
                    && c.target == n.target
                    && c.enabled
                    && n.scopes.is_subset(&c.allowed)
            });
            let c = matches.next().ok_or_else(denied)?;
            check(
                matches.next().is_none()
                    && plan
                        .deployment
                        .driver
                        .as_ref()
                        .ok_or_else(denied)?
                        .supports(plan.services.get(&n.target.key())?, n, &c.method),
            )?;
            let effect = git::digest(&(root, &ctx.run_id, n.id()?, &p.revision))?;
            let scope = self.wait_scope();
            let saved = d.store.load(&scope, &effect)?;
            if let Some(s) = &saved {
                let prior: Wait = serde_json::from_value(s.value.clone()).map_err(|_| denied())?;
                if prior.expires > unix_time_ms()
                    && prior.revision == c.revision
                    && matches!(prior.status.as_str(), "issued" | "claiming")
                {
                    continue;
                }
            }
            let nonce = TraceContext::fresh().trace_id;
            let state = format!("{effect}.{nonce}");
            let mut wait = Wait {
                checkpoint: ctx.run_id.clone(),
                root: root.into(),
                need: n.id()?,
                config: c.id.clone(),
                revision: c.revision,
                digest: git::digest(&state)?,
                expires: (unix_time_ms() + 300000).min(ctx.deadline_unix_ms.unwrap_or(u64::MAX)),
                status: "issued".into(),
                selected: None,
            };
            let Ok(rev) =
                d.store
                    .compare_exchange(&scope, &effect, saved.map(|s| s.revision), json!(wait))
            else {
                continue;
            };
            if adapter
                .deliver_private(Challenge {
                    state: &state,
                    user: &p.subject,
                    surface,
                    thread,
                    need: n,
                    setup: c,
                    expires: wait.expires,
                    dedupe_key: &effect,
                })
                .is_err()
            {
                wait.status = "delivery_failed".into();
                d.store
                    .compare_exchange(&scope, &effect, Some(rev), json!(wait))?;
            }
        }
        Ok(false)
    }
    /// Called only after verification of the authenticated session or signed,
    /// installation-scoped Slack action. The opaque state is not a bearer grant.
    pub fn connect_callback(
        &self,
        user: &VerifiedCaller,
        surface: &str,
        thread: &str,
        state: &str,
        response: &str,
    ) -> Result<Option<GraphRun>> {
        let (key, _) = state
            .split_once('.')
            .filter(|(s, n)| s.len() == 64 && n.len() == 32)
            .ok_or_else(denied)?;
        let scope = self.wait_scope();
        let d = self.service_directory()?;
        let v = d.store.load(&scope, key)?.ok_or_else(denied)?;
        let mut w: Wait = serde_json::from_value(v.value).map_err(|_| denied())?;
        check(
            w.status == "issued" && w.digest == git::digest(&state)? && w.expires > unix_time_ms(),
        )?;
        let checkpoint = self.inspect_run(&w.checkpoint, user)?;
        check(
            !self.stop_pending(&checkpoint)?
                && checkpoint.status == RunStatus::Paused
                && checkpoint.context.control_root.as_ref() == Some(&w.root),
        )?;
        let p = self.service_pin(&checkpoint.context)?;
        check(
            p.mode == Mode::User
                && user.id() == p.subject
                && p.origin == Some((surface.into(), thread.into())),
        )?;
        let r = d.load()?.1;
        let c = r.configs.get(&w.config).ok_or_else(denied)?;
        let a = p
            .assignments
            .iter()
            .find(|a| a.need.id().is_ok_and(|n| n == w.need))
            .ok_or_else(denied)?;
        let plan = &self.settings.selected.plan;
        check(
            a.source == Provenance::Personal
                && c.owner == Owner::User
                && c.enabled
                && c.target == a.need.target
                && c.revision == w.revision,
        )?;
        for item in &p.assignments {
            if item.slot.is_some() || item.need == a.need {
                r.usable(plan, &p, item)?;
            }
        }
        w.status = "claiming".into();
        let rev = d
            .store
            .compare_exchange(&scope, key, Some(v.revision), json!(w))?;
        let adapter = plan.deployment.connect.as_ref().ok_or_else(denied)?;
        let auth = adapter
            .exchange(
                Challenge {
                    state,
                    user: user.id(),
                    surface,
                    thread,
                    need: &a.need,
                    setup: c,
                    expires: w.expires,
                    dedupe_key: key,
                },
                response,
            )
            .map_err(|_| denied())?;
        check(
            auth.principal == p.subject
                && auth.state == state
                && auth.config == c.id
                && auth.scopes == a.need.scopes
                && auth.audience == c.audience
                && auth.issuer == c.issuer
                && auth.expires > unix_time_ms()
                && w.expires > unix_time_ms()
                && !self.stop_pending(&checkpoint)?,
        )?;
        let prior = r.personal(&p.subject, &a.need)?;
        if let Some(g) = prior {
            check(auth.account == g.data.account && c.id == g.data.config)?;
        }
        let id = prior.map(|g| g.data.id.clone()).unwrap_or(git::digest(&(
            &c.id,
            &p.subject,
            &auth.account,
        ))?);
        let grant = Authorization {
            id: id.clone(),
            config: c.id.clone(),
            owner: Owner::User,
            principal: p.subject.clone(),
            account: auth.account,
            scopes: auth.scopes,
            version: prior.map_or(1, |g| g.data.version + 1),
            credential_ref: auth.credential_ref,
            expires: auth.expires,
        };
        // Recheck authority after exchange, including races with cancellation.
        let live = d.load()?.1;
        for item in &p.assignments {
            if item.slot.is_some() || item.need == a.need {
                live.usable(plan, &p, item)?;
            }
        }
        check(
            !self.stop_pending(&checkpoint)?
                && self.graph_run(&w.checkpoint)?.status == RunStatus::Paused,
        )?;
        d.authorize(grant, c.revision)?;
        self.personal_pin(&w.root, &w.need, &id)?;
        w.selected = Some(id);
        w.status = "ready".into();
        d.store.compare_exchange(&scope, key, Some(rev), json!(w))?;
        self.resume_connected(&checkpoint)
    }
    fn resume_connected(&self, checkpoint: &GraphRun) -> Result<Option<GraphRun>> {
        if self.stop_pending(checkpoint)? {
            return Err(denied());
        }
        let mut ctx = checkpoint.context.clone();
        let Some((path, step)) = checkpoint
            .steps
            .iter()
            .find(|(_, s)| s.status == "waiting_for_connection")
        else {
            return Ok(None);
        };
        ctx.step_id = path.clone();
        ctx.placement_path
            .push(format!("workflow/{}/{}", checkpoint.workflow, step.node));
        if !self.service_ready(&ctx)? {
            return Ok(None);
        }
        let key = git::digest(&(&checkpoint.id, path, checkpoint.events.len()))?;
        let scope = format!("{}:resume", self.service_scope());
        let d = self.service_directory()?;
        let saved = d.store.load(&scope, &key)?;
        if saved.as_ref().is_some_and(|s| {
            s.value["until"]
                .as_u64()
                .is_some_and(|t| t > unix_time_ms())
        }) {
            return Ok(None);
        }
        if d.store
            .compare_exchange(
                &scope,
                &key,
                saved.map(|s| s.revision),
                json!({"until":unix_time_ms()+60000}),
            )
            .is_err()
        {
            return Ok(None);
        }
        let run = self.resume_workflow(&checkpoint.id)?;
        Ok(Some(run))
    }
    pub fn recover_connections(&self) -> Result<Vec<GraphRun>> {
        let d = self.service_directory()?;
        let mut recovered = vec![];
        for (_, row) in d.store.list(&self.wait_scope())? {
            let w: Wait = serde_json::from_value(row.value).map_err(|_| denied())?;
            if matches!(w.status.as_str(), "ready" | "claiming") || w.expires <= unix_time_ms() {
                let run = self.graph_run(&w.checkpoint)?;
                if run.status == RunStatus::Paused
                    && !self.stop_pending(&run)?
                    && let Some(run) = self.resume_connected(&run)?
                {
                    recovered.push(run)
                }
            }
        }
        Ok(recovered)
    }
}
