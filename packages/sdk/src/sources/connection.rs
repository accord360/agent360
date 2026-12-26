//! Durable, session-scoped connection metadata. Only the trusted host supplies authority.
use super::{planner::*, *};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

mod reviews;
pub use reviews::*;
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    List,
    Repositories {
        instance: String,
    },
    Refs {
        instance: String,
        locator: String,
    },
    Projects {
        target: Target,
    },
    Open {
        target: Target,
        project: String,
    },
    Status,
    Refresh,
    Disconnect,
    Review {
        ticket: String,
        operation: ReviewAction,
    },
}
#[derive(Serialize, Deserialize)]
struct Active {
    binding: Binding,
    expires: u64,
    ticket: String,
}
pub struct SourceHost {
    registry: Registry,
    policy: BTreeMap<String, Vec<Allow>>,
    tenant: String,
    principal: String,
    runtime: Option<Runtime>,
    db: Connection,
    reviews: BTreeMap<(String, String), ReviewPolicy>,
}
fn db(_: rusqlite::Error) -> Failure {
    Failure::Unavailable
}
pub fn nonce() -> Reply<String> {
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(|_| Failure::Unavailable)?;
    Ok(format!("{:032x}", u128::from_be_bytes(random)))
}
impl SourceHost {
    /// The host config and state path must be private and outside any checkout.
    pub fn new(
        tenant: String,
        principal: String,
        state: &Path,
        runtime: Option<Runtime>,
    ) -> Reply<Self> {
        check(name(&tenant) && name(&principal) && state.is_absolute())?;
        let dbconn = Connection::open(state).map_err(db)?;
        dbconn.execute_batch("CREATE TABLE IF NOT EXISTS source_sessions(slot TEXT PRIMARY KEY, epoch TEXT NOT NULL, binding TEXT, expires INTEGER NOT NULL)").map_err(db)?;
        dbconn.execute_batch(reviews::SCHEMA).map_err(db)?;
        dbconn
            .execute(
                "DELETE FROM source_sessions WHERE expires <= ?1",
                [unix_time_ms() as i64],
            )
            .map_err(db)?;
        Ok(Self {
            registry: Registry::default(),
            policy: Default::default(),
            tenant,
            principal,
            runtime,
            db: dbconn,
            reviews: Default::default(),
        })
    }
    pub fn register(
        &mut self,
        g: Grant,
        grants: Vec<Allow>,
        provider: impl Provider + 'static,
    ) -> Reply<()> {
        check(
            g.tenant == self.tenant
                && g.principal == self.principal
                && !grants.is_empty()
                && grants.len() <= 128
                && g.repositories
                    .iter()
                    .all(|r| grants.iter().any(|a| a.repository == r.id)),
        )?;
        let instance = g.instance.clone();
        self.registry.register(g, provider)?;
        self.policy.insert(instance, grants);
        Ok(())
    }
    fn slot(&self, session: &str) -> Reply<String> {
        check(name(session))?;
        hash(&(&self.tenant, &self.principal, session))
    }
    fn access(&self, instance: &str, c: &ExecutionControl) -> Reply<&Access> {
        self.registry
            .access(&self.tenant, &self.principal, instance, c)
    }
    fn resolve<'a>(
        &'a self,
        t: &Target,
        refresh: bool,
        c: &ExecutionControl,
    ) -> Reply<Resolution<'a>> {
        let a = self.access(&t.instance, c)?;
        Resolution::load(a, &self.policy[&t.instance], t, refresh, c)
    }
    fn active(&self, slot: &str) -> Reply<Active> {
        let record:Option<String>=self.db.query_row("SELECT binding FROM source_sessions WHERE slot=?1 AND binding IS NOT NULL AND expires>?2",params![slot,unix_time_ms() as i64],|r|r.get(0)).optional().map_err(db)?;
        let a: Active =
            serde_json::from_str(&record.ok_or(Failure::Denied)?).map_err(|_| Failure::Denied)?;
        if a.expires <= unix_time_ms() {
            return Err(Failure::Denied);
        }
        Ok(a)
    }
    fn reopen(&self, a: &Active, refresh: bool, c: &ExecutionControl) -> Reply<SourceView> {
        let b = &a.binding;
        let t = Target {
            instance: b.identity.instance.clone(),
            locator: b.locator.clone(),
            branch: b.revision.name.clone(),
            commit: b.revision.commit.clone(),
        };
        let resolved = self.resolve(&t, refresh, c)?;
        let view = resolved.inspect(&b.identity.project.id, self.runtime.as_ref(), c)?;
        if view.binding.identity != b.identity || (!refresh && view.binding != *b) {
            return Err(Failure::Stale);
        }
        Ok(view)
    }
    /// For a separate planner only. A binding is not permission to write.
    pub fn recheck(&self, session: &str, ticket: &str, c: &ExecutionControl) -> Reply<SourceView> {
        let slot = self.slot(session)?;
        let a = self.active(&slot)?;
        if a.ticket != ticket {
            return Err(Failure::Stale);
        }
        let view = self.reopen(&a, false, c)?;
        if self.active(&slot)?.ticket != ticket {
            return Err(Failure::Stale);
        }
        Ok(view)
    }
    pub fn execute(&self, session: &str, req: Request, c: &ExecutionControl) -> Reply<Value> {
        let slot = self.slot(session)?;
        if let Request::Review { ticket, operation } = req {
            let view = self.recheck(session, &ticket, c)?;
            let data = self.review(&slot, &ticket, &view, operation, c)?;
            if self.active(&slot)?.ticket != ticket {
                return Err(Failure::Stale);
            }
            return Ok(json!({"review":data}));
        }
        if matches!(req, Request::Disconnect) {
            self.db
                .execute("DELETE FROM source_sessions WHERE slot=?1", [slot])
                .map_err(db)?;
            return Ok(json!({"disconnected":true}));
        }
        c.check().map_err(|_| Failure::Cancelled)?;
        let epoch = nonce()?;
        // Invalidate the old ticket before I/O. A reload can interrupt refresh, so
        // retain the old pin for a fully reauthorized status read. Switching to
        // another project clears it instead. The epoch fences delayed replies.
        let opening = matches!(req, Request::Open { .. });
        let refreshing = matches!(req, Request::Refresh);
        self.db
            .execute(
                "INSERT INTO source_sessions(slot,epoch,expires) VALUES (?1,?2,?3)
             ON CONFLICT(slot) DO UPDATE SET epoch=excluded.epoch, binding=CASE
                WHEN ?4 THEN NULL
                WHEN ?5 AND binding IS NOT NULL THEN json_set(binding,'$.ticket',?6)
                ELSE binding END",
                params![
                    slot,
                    epoch,
                    unix_time_ms() as i64 + 900_000,
                    opening,
                    refreshing,
                    nonce()?
                ],
            )
            .map_err(db)?;
        let switch = opening || refreshing;
        let prior = if matches!(req, Request::Refresh | Request::Status) {
            match self.active(&slot) {
                Ok(a) => Some(a),
                Err(Failure::Denied) if matches!(req, Request::Status) => return Ok(json!({})),
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        let mut saved = None;
        let result = match req {
            Request::List => {
                json!({"installations":self.registry.list(&self.tenant,&self.principal,c)})
            }
            Request::Repositories { instance } => {
                json!({"repositories":self.access(&instance,c)?.repositories(c)?})
            }
            Request::Refs { instance, locator } => {
                let a = self.access(&instance, c)?;
                let r = a.lookup(&locator, c)?;
                json!({"repository":r,"refs":a.refs(&r,c)?})
            }
            Request::Projects { target } => {
                let res = self.resolve(&target, false, c)?;
                res.confirm(c)?;
                json!({"projects":res.roots.iter().map(|p|&p.project).collect::<Vec<_>>()})
            }
            Request::Disconnect => unreachable!(),
            action => {
                let view =
                    match action {
                        Request::Open { target, project } => self
                            .resolve(&target, false, c)?
                            .inspect(&project, self.runtime.as_ref(), c)?,
                        Request::Status | Request::Refresh => {
                            self.reopen(prior.as_ref().ok_or(Failure::Denied)?, switch, c)?
                        }
                        _ => unreachable!(),
                    };
                let a = self.access(&view.binding.identity.instance, c)?;
                let expires = prior
                    .as_ref()
                    .map_or(unix_time_ms() + 900_000, |p| p.expires)
                    .min(a.grant().expires_ms);
                if expires <= unix_time_ms() {
                    return Err(Failure::Denied);
                }
                let ticket = if switch {
                    nonce()?
                } else {
                    prior.ok_or(Failure::Denied)?.ticket
                };
                let review_enabled = self.review_policy(&view).is_ok();
                let output = json!({"view":view,"ticket":ticket,"expires":expires,"review_enabled":review_enabled});
                saved = Some((
                    serde_json::to_string(&Active {
                        binding: view.binding,
                        expires,
                        ticket,
                    })
                    .map_err(|_| Failure::Invalid)?,
                    expires,
                ));
                output
            }
        };
        c.check().map_err(|_| Failure::Cancelled)?;
        if serde_json::to_vec(&result)
            .map_err(|_| Failure::Invalid)?
            .len()
            > 1_048_576
        {
            return Err(Failure::Limit);
        }
        let n = if let Some((data, expires)) = saved {
            self.db.execute(
                "UPDATE source_sessions SET binding=?1,expires=?2 WHERE slot=?3 AND epoch=?4",
                params![data, expires as i64, slot, epoch],
            )
        } else {
            self.db.execute(
                "UPDATE source_sessions SET epoch=?2 WHERE slot=?1 AND epoch=?2",
                params![slot, epoch],
            )
        }
        .map_err(db)?;
        if n != 1 {
            return Err(Failure::Stale);
        }
        Ok(result)
    }
}
