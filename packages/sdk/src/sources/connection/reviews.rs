//! Server policy is supplied separately from the untrusted repository and request.
use super::*;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Hosting {
    Local,
    SelfHosted,
    Managed,
}

/// A trusted builder binds generated metadata and all impacted owners to exact proposed bytes.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckedEdit {
    pub base: ObjectId,
    pub path: String,
    pub after_digest: String,
    pub index: String,
    pub affected: BTreeSet<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewPolicy {
    pub scope: ReviewScope,
    pub hosting: Hosting,
    pub owners: BTreeSet<String>,
    #[serde(default)]
    pub checks: Vec<CheckedEdit>,
}
impl SourceHost {
    pub fn enable_reviews(&mut self, policy: ReviewPolicy) -> Reply<()> {
        let s = &policy.scope;
        let c = ExecutionControl::default();
        let a = self.access(&s.instance, &c)?;
        s.authorize(a.grant(), &c)?;
        check(
            !policy.owners.is_empty()
                && self.policy[&s.instance].iter().any(|p| {
                    p.repository == s.repository.id
                        && p.project.id == s.project
                        && p.project.root == s.root
                }),
        )?;
        if policy.hosting == Hosting::Local {
            check(a.info().local_apply)?;
        } else {
            check(
                !a.info().provider.local
                    && a.info()
                        .review
                        .is_some_and(|r| r.expected_head && r.reconciliation),
            )?;
        }
        let key = (s.instance.clone(), s.project.clone());
        check(!self.reviews.contains_key(&key))?;
        self.reviews.insert(key, policy);
        Ok(())
    }
}
mod edit;
pub(super) const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS git_intents(
 scope TEXT NOT NULL, id TEXT NOT NULL, fingerprint TEXT NOT NULL,
 base TEXT NOT NULL, branch TEXT NOT NULL, created INTEGER NOT NULL, head TEXT, remote TEXT,
 owners TEXT NOT NULL, submitted INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(scope,id), UNIQUE(scope,fingerprint));
CREATE TABLE IF NOT EXISTS git_deliveries(scope TEXT NOT NULL, delivery TEXT NOT NULL, PRIMARY KEY(scope,delivery));
";
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReviewAction {
    /// Preview additive SDK modules, or confirm the exact previous proposal.
    Create {
        modules: BTreeMap<String, String>,
        declarations: Vec<String>,
        imports: Vec<String>,
        confirmation: Option<String>,
    },
    Read {
        path: String,
    },
    Preview {
        path: String,
        after: String,
        previous: Option<String>,
    },
    Submit {
        path: String,
        after: String,
        previous: Option<String>,
        confirmation: String,
    },
    Inspect {
        id: String,
    },
    History,
}
struct Intent {
    branch: String,
    base: ObjectId,
    created: u64,
    head: Option<ObjectId>,
    remote: Option<RemoteReview>,
    owners: BTreeSet<String>,
}
fn encode(s: &impl Serialize) -> Reply<String> {
    serde_json::to_string(s).map_err(|_| Failure::Invalid)
}
fn scope_key(p: &ReviewPolicy, b: &Binding) -> Reply<String> {
    hash(&(&p.scope, p.hosting, &b.identity))
}
impl SourceHost {
    pub(super) fn review_policy(&self, v: &SourceView) -> Reply<&ReviewPolicy> {
        let b = &v.binding;
        let p = self
            .reviews
            .get(&(b.identity.instance.clone(), b.identity.project.id.clone()))
            .ok_or(Failure::Denied)?;
        let s = &p.scope;
        if !v.verified
            || v.runtime_mismatch
            || b.revision.detached
            || s.repository.id != b.identity.repository
            || s.repository.locator != b.locator
            || s.root != b.identity.project.root
            || b.revision.name != s.target
            || !(if p.hosting == Hosting::Local {
                v.local_apply
            } else {
                v.remote_review
            })
        {
            return Err(Failure::Denied);
        }
        Ok(p)
    }
    fn intent(&self, key: &str, id: &str, p: &ReviewPolicy) -> Reply<Intent> {
        let (branch, base, created, head, record, owners) = self
            .db
            .query_row(
                "SELECT branch, base, created, head, remote, owners FROM git_intents
             WHERE scope=?1 AND id=?2 AND submitted=1",
                params![key, id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get::<_, i64>(2)? as u64,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()
            .map_err(db)?
            .ok_or(Failure::Denied)?;
        let owners: BTreeSet<String> =
            serde_json::from_str(&owners).map_err(|_| Failure::Invalid)?;
        if !owners.is_subset(&p.owners) {
            return Err(Failure::Denied);
        }
        Ok(Intent {
            branch,
            base: ObjectId(base),
            created,
            head: head.map(ObjectId),
            remote: record
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(|_| Failure::Invalid)?,
            owners,
        })
    }
    fn record(&self, key: &str, id: &str, head: &ObjectId, remote: &RemoteReview) -> Reply<()> {
        remote.validate(head)?;
        let count = self
            .db
            .execute(
                "UPDATE git_intents SET remote=?1 WHERE scope=?2 AND id=?3 AND head=?4
             AND (remote IS NULL OR json_extract(remote,'$.id')=?5)",
                params![encode(remote)?, key, id, head.0, remote.id],
            )
            .map_err(db)?;
        if count != 1 {
            return Err(Failure::Stale);
        }
        Ok(())
    }
    pub(super) fn review(
        &self,
        slot: &str,
        ticket: &str,
        v: &SourceView,
        op: ReviewAction,
        c: &ExecutionControl,
    ) -> Reply<Value> {
        let p = self.review_policy(v)?;
        let b = &v.binding;
        let s = &p.scope;
        let a = self.access(&s.instance, c)?;
        s.authorize(a.grant(), c)?;
        let key = scope_key(p, b)?;
        let (plan, previous, confirmation) = match op {
            ReviewAction::Create {
                modules,
                declarations,
                imports,
                confirmation,
            } => (
                self.creation(
                    v,
                    p,
                    edit::Additions {
                        modules,
                        declarations,
                        imports,
                    },
                    c,
                )?,
                None,
                confirmation,
            ),
            ReviewAction::Read { path } => return Ok(json!({"plan":self.edit(v,p,&path,None,c)?})),
            ReviewAction::History => {
                let mut stmt = self
                    .db
                    .prepare(
                        "SELECT id FROM git_intents WHERE scope=?1 AND submitted=1
                     ORDER BY created DESC,rowid DESC LIMIT 20",
                    )
                    .map_err(db)?;
                let mut history = vec![];
                for id in stmt
                    .query_map([&key], |r| r.get::<_, String>(0))
                    .map_err(db)?
                {
                    let id = id.map_err(db)?;
                    if let Ok(i) = self.intent(&key, &id, p) {
                        history.push(json!({"id":id,"base":i.base,"branch":i.branch,"head":i.head,"remote":i.remote}));
                    }
                }
                return Ok(json!({"history":history}));
            }
            ReviewAction::Inspect { id } => return self.reconcile(p, &key, &id, None, c),
            ReviewAction::Preview {
                path,
                after,
                previous,
            } => (self.edit(v, p, &path, Some(&after), c)?, previous, None),
            ReviewAction::Submit {
                path,
                after,
                previous,
                confirmation,
            } => (
                self.edit(v, p, &path, Some(&after), c)?,
                previous,
                Some(confirmation),
            ),
        };
        if p.hosting == Hosting::Local {
            if confirmation.is_some() {
                return Err(Failure::Denied);
            }
            return Ok(json!({"plan":plan}));
        }
        let parent = previous
            .as_ref()
            .map(|id| self.intent(&key, id, p))
            .transpose()?;
        let base = &b.revision.commit;
        if let Some(prev) = &parent {
            check(
                prev.base == *base
                    && prev
                        .remote
                        .as_ref()
                        .is_some_and(|r| r.state == ReviewState::Open)
                    && prev.owners == plan.affected,
            )?;
        }
        let fingerprint = hash(&(b, p, &plan, &previous))?;
        let branch = parent
            .as_ref()
            .map(|i| i.branch.clone())
            .unwrap_or_else(|| format!("agent360/{fingerprint}"));
        let Some(confirmation) = confirmation else {
            self.db.execute(
                "INSERT OR IGNORE INTO git_intents(scope,id,fingerprint,branch,base,created,owners)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![key,nonce()?,fingerprint,branch,base.0,unix_time_ms() as i64,encode(&plan.affected)?]).map_err(db)?;
            let id: String = self
                .db
                .query_row(
                    "SELECT id FROM git_intents WHERE scope=?1 AND fingerprint=?2",
                    params![key, fingerprint],
                    |r| r.get(0),
                )
                .map_err(db)?;
            return Ok(json!({"plan":plan,"confirmation":id,"branch":branch,"target":s.target}));
        };
        // Intent survives termination at any subsequent instruction. Never store source or tokens.
        let n = self
            .db
            .execute(
                "UPDATE git_intents SET submitted=1 WHERE scope=?1 AND id=?2 AND fingerprint=?3",
                params![key, confirmation, fingerprint],
            )
            .map_err(db)?;
        if n != 1 {
            return Err(Failure::Stale);
        }
        let intent = self.intent(&key, &confirmation, p)?;
        let ctx = ReviewContext {
            scope: s,
            grant: a.grant(),
            base,
            branch: &branch,
            control: c,
        };
        let authorize = || {
            if self.active(slot)?.ticket != ticket
                || a.resolve(&s.repository, &s.target, c)? != b.revision
            {
                return Err(Failure::Stale);
            }
            a.review_extension(s, c)
        };
        let head = if let Some(h) = intent.head {
            h
        } else {
            if let Some(prev) = &parent {
                let r = authorize()?.find(&ctx)?.ok_or(Failure::Stale)?;
                // A retry may already have pushed the deterministic replacement.
                if r.state != ReviewState::Open
                    || prev.remote.as_ref().is_none_or(|old| old.id != r.id)
                {
                    return Err(Failure::Stale);
                }
            }
            let files = plan
                .files
                .into_iter()
                .map(|f| (path(&b.identity.project, &f.path), f.after))
                .collect();
            let patch = ReviewPatch {
                files,
                expected: parent.as_ref().and_then(|i| i.head.clone()),
                created_ms: intent.created,
            };
            let head = authorize()?.write(&ctx, &patch)?;
            check(
                head.format()? == b.format
                    && head != *base
                    && Some(&head) != patch.expected.as_ref(),
            )?;
            let count = self
                .db
                .execute(
                    "UPDATE git_intents SET head=?1 WHERE scope=?2 AND id=?3
                 AND (head IS NULL OR head=?1)",
                    params![head.0, key, confirmation],
                )
                .map_err(db)?;
            if count != 1 {
                return Err(Failure::Stale);
            }
            head
        };
        // Serialize the lookup/create gap across connector processes sharing this journal.
        let tx = self.db.unchecked_transaction().map_err(db)?;
        tx.execute(
            "UPDATE git_intents SET submitted=1 WHERE scope=?1 AND id=?2",
            params![key, confirmation],
        )
        .map_err(db)?;
        let remote = match authorize()?.find(&ctx)? {
            Some(found) => found,
            None if parent.is_none() && self.intent(&key, &confirmation, p)?.remote.is_none() => {
                authorize()?.open(&ctx, &head)?
            }
            None => return Err(Failure::Stale),
        };
        if let Some(prev) = parent
            && prev.remote.is_none_or(|r| r.id != remote.id)
        {
            return Err(Failure::Stale);
        }
        self.record(&key, &confirmation, &head, &remote)?;
        tx.commit().map_err(db)?;
        a.check(c)?;
        Ok(json!({"id":confirmation,"branch":branch,"remote":remote}))
    }
    fn reconcile(
        &self,
        p: &ReviewPolicy,
        key: &str,
        id: &str,
        delivery: Option<&str>,
        c: &ExecutionControl,
    ) -> Reply<Value> {
        let i = self.intent(key, id, p)?;
        let head = i.head.ok_or(Failure::Stale)?;
        let s = &p.scope;
        let a = self.access(&s.instance, c)?;
        let ctx = ReviewContext {
            scope: s,
            grant: a.grant(),
            base: &i.base,
            branch: &i.branch,
            control: c,
        };
        let ext = a.review_extension(s, c)?;
        let tx = self.db.unchecked_transaction().map_err(db)?;
        if let Some(d) = delivery {
            check(ext.support().verified_events)?;
            if tx
                .execute(
                    "INSERT OR IGNORE INTO git_deliveries(scope,delivery) VALUES(?1,?2)",
                    params![key, d],
                )
                .map_err(db)?
                == 0
            {
                return Ok(json!({"duplicate":true}));
            }
        }
        let remote = ext.find(&ctx)?.ok_or(Failure::Missing)?;
        a.check(c)?;
        self.record(key, id, &head, &remote)?;
        tx.commit().map_err(db)?;
        Ok(json!({"id":id,"branch":i.branch,"remote":remote}))
    }
}

/// A trusted ingress verifies the provider-native delivery, binds it to an installation,
/// and signs these exact bytes. Event payloads never supply an approval or a commit.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEvent {
    pub identity: Identity,
    pub hosting: Hosting,
    pub delivery: String,
    pub branch: String,
    pub timestamp_ms: u64,
}
impl SourceHost {
    /// Server-side entry point only. Keep the installation relay key outside the browser RPC.
    pub fn review_event(
        &self,
        secret: &[u8],
        body: &[u8],
        signature: &[u8],
        c: &ExecutionControl,
    ) -> Reply<Value> {
        use hmac::{Hmac, KeyInit, Mac};
        if secret.len() < 32 || body.len() > 8192 {
            return Err(Failure::Denied);
        }
        let mut verifier =
            Hmac::<sha2::Sha256>::new_from_slice(secret).map_err(|_| Failure::Denied)?;
        verifier.update(body);
        verifier
            .verify_slice(signature)
            .map_err(|_| Failure::Denied)?;
        let event: ReviewEvent = serde_json::from_slice(body).map_err(|_| Failure::Invalid)?;
        if unix_time_ms().abs_diff(event.timestamp_ms) > 300_000 || !name(&event.delivery) {
            return Err(Failure::Denied);
        }
        let i = &event.identity;
        let p = self
            .reviews
            .get(&(i.instance.clone(), i.project.id.clone()))
            .ok_or(Failure::Denied)?;
        let a = self.access(&i.instance, c)?;
        let s = &p.scope;
        s.authorize(a.grant(), c)?;
        if p.hosting != event.hosting
            || i.tenant != s.tenant
            || i.installation != s.installation
            || i.provider != a.info().provider.key
            || i.repository != s.repository.id
            || !self.policy[&i.instance]
                .iter()
                .any(|x| x.repository == i.repository && x.project == i.project)
        {
            return Err(Failure::Denied);
        }
        let key = hash(&(s, p.hosting, i))?;
        let id: String = self
            .db
            .query_row(
                "SELECT id FROM git_intents WHERE scope=?1 AND branch=?2
             AND submitted=1 AND head IS NOT NULL ORDER BY created DESC,rowid DESC LIMIT 1",
                params![key, event.branch],
                |row| row.get(0),
            )
            .optional()
            .map_err(db)?
            .ok_or(Failure::Denied)?;
        self.reconcile(p, &key, &id, Some(&event.delivery), c)
    }
}

/// Apply the same source safety policy to an isolated local comparison.
pub fn validate_source_text(text: &str) -> Reply<()> {
    edit::safe(text)
}
/// Validate a local settings edit against the registered schema.
pub fn validate_source_fields(schema: &Value, data: &Value) -> Reply<()> {
    edit::fields(schema, data)
}
/// Register newly generated modules without replacing existing project code.
/// The caller must independently authorize every path and verify absence on disk.
pub fn register_modules(
    before: &str,
    modules: &BTreeMap<String, String>,
    imports: Vec<String>,
    declarations: Vec<String>,
) -> Reply<String> {
    edit::safe(before)?;
    for (file, body) in modules {
        check(crate::valid_source_path(file) && !body.trim().is_empty())?;
        edit::safe(body)?;
    }
    let next = edit::Additions {
        modules: modules.clone(),
        imports,
        declarations,
    }
    .insert(before)?;
    edit::safe(&next)?;
    Ok(next)
}
