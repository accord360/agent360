//! Portable service definitions and environment-owned connection state.
//! A directory is a trusted provisioning boundary, never passed to model code.
use crate::{Application, DiscoveryScope, Error, Invocation, Result, VerifiedCaller, git};
use agent360_core::{RunStore, StateStore, unix_time_ms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    sync::Arc,
};

fn denied() -> Error {
    Error("service authorization unavailable".into())
}
fn check(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(denied()) }
}
fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-:@".contains(&c))
}
fn strings(values: &Set<String>) -> bool {
    !values.is_empty() && values.len() <= 64 && values.iter().all(|v| name(v))
}
pub type Scopes = Set<String>;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Eq, PartialEq, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    App,
    Server,
}
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Ord, PartialOrd)]
pub struct Target {
    pub kind: Kind,
    pub id: String,
    pub revision: String,
}
impl Target {
    pub fn key(&self) -> String {
        format!(
            "{}/{}",
            match self.kind {
                Kind::App => "connected-app",
                Kind::Server => "mcp-server",
            },
            self.id
        )
    }
    fn identity(&self) -> String {
        format!("{}@{}", self.key(), self.revision)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Definition {
    #[serde(flatten)]
    pub target: Target,
    pub audience: String,
    pub contracts: Map<String, Contract>,
    pub source_digest: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Contract {
    pub schema: String,
    pub scopes: Scopes,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub server: String,
    pub server_revision: String,
    pub app: String,
    pub app_revision: String,
    pub selector: String,
    pub scopes: Scopes,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Services {
    pub definitions: Map<String, Definition>,
    pub edges: Set<Edge>,
}
impl Services {
    pub fn declare(
        &mut self,
        kind: Kind,
        id: &str,
        audience: &str,
        contracts: Map<String, Contract>,
        source_digest: &str,
    ) -> Result<Target> {
        check(
            name(id)
                && name(audience)
                && !source_digest.is_empty()
                && !contracts.is_empty()
                && contracts
                    .iter()
                    .all(|(n, c)| name(n) && !c.schema.is_empty() && strings(&c.scopes)),
        )?;
        let revision = git::digest(&(kind, id, audience, &contracts, source_digest))?;
        let target = Target {
            kind,
            id: id.into(),
            revision,
        };
        check(
            self.definitions
                .insert(
                    target.key(),
                    Definition {
                        target: target.clone(),
                        audience: audience.into(),
                        contracts,
                        source_digest: source_digest.into(),
                    },
                )
                .is_none(),
        )?;
        Ok(target)
    }
    pub fn edge(&mut self, server: &str, app: &str, selector: &str, scopes: Scopes) -> Result<()> {
        let s = self.get(&format!("mcp-server/{server}"))?;
        let a = self.get(&format!("connected-app/{app}"))?;
        check(
            (selector == "*" || s.contracts.contains_key(selector))
                && strings(&scopes)
                && a.contracts.values().any(|c| scopes.is_subset(&c.scopes))
                && !self
                    .edges
                    .iter()
                    .any(|e| e.server == server && e.app == app && e.selector == selector),
        )?;
        self.edges.insert(Edge {
            server: server.into(),
            server_revision: s.target.revision.clone(),
            app: app.into(),
            app_revision: a.target.revision.clone(),
            selector: selector.into(),
            scopes,
        });
        Ok(())
    }
    pub fn get(&self, key: &str) -> Result<&Definition> {
        self.definitions.get(key).ok_or_else(denied)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    User,
    System,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Setup {
    pub id: String,
    pub target: Target,
    pub revision: u64,
    pub owner: Owner,
    pub enabled: bool,
    pub method: String,
    pub issuer: String,
    pub audience: String,
    pub client_ref: String,
    pub secret_ref: Option<String>,
    pub allowed: Scopes,
    pub designated: Option<(String, String)>,
}
impl Setup {
    fn authority(&self) -> Result<String> {
        git::digest(&(
            &self.target,
            self.owner,
            &self.method,
            &self.issuer,
            &self.audience,
            &self.client_ref,
            &self.secret_ref,
            &self.designated,
        ))
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Authorization {
    pub id: String,
    pub config: String,
    pub owner: Owner,
    pub principal: String,
    pub account: String,
    pub version: u64,
    pub scopes: Scopes,
    pub expires: u64,
    pub credential_ref: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Grant {
    #[serde(flatten)]
    data: Authorization,
    authorized_revision: u64,
    authority: String,
    revoked_at: Option<u64>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Records {
    definitions: Map<String, Definition>,
    edges: Set<Edge>,
    configs: Map<String, Setup>,
    grants: Map<String, Grant>,
    history: Vec<(String, u64, String)>,
}
pub struct Directory<'a> {
    store: &'a dyn StateStore,
    scope: String,
}
const SCOPE: &str = "service-catalog.v1";
impl<'a> Directory<'a> {
    pub fn new(
        store: &'a dyn StateStore,
        workspace: &crate::Workspace,
        application: &str,
    ) -> Result<Self> {
        Ok(Self {
            store,
            scope: workspace.scope(application)?,
        })
    }
    fn load(&self) -> Result<(Option<u64>, Records)> {
        match self.store.load(SCOPE, &self.scope)? {
            None => Ok((None, Records::default())),
            Some(v) => Ok((
                Some(v.revision),
                serde_json::from_value(v.value).map_err(|_| denied())?,
            )),
        }
    }
    fn update(&self, f: impl Fn(&mut Records) -> Result<()>) -> Result<()> {
        for _ in 0..12 {
            let (rev, mut rows) = self.load()?;
            f(&mut rows)?;
            match self
                .store
                .compare_exchange(SCOPE, &self.scope, rev, json!(rows))
            {
                Ok(_) => return Ok(()),
                Err(_) if self.load()?.0 != rev => continue,
                Err(_) => break,
            }
        }
        Err(denied())
    }
    pub fn project(&self, defs: &Services) -> Result<()> {
        if defs.definitions.is_empty() && defs.edges.is_empty() {
            return Ok(());
        }
        let mut verified = Services::default();
        for d in defs.definitions.values() {
            check(
                verified.declare(
                    d.target.kind,
                    &d.target.id,
                    &d.audience,
                    d.contracts.clone(),
                    &d.source_digest,
                )? == d.target,
            )?;
        }
        for edge in &defs.edges {
            verified.edge(&edge.server, &edge.app, &edge.selector, edge.scopes.clone())?;
        }
        check(verified.edges == defs.edges && verified.definitions == defs.definitions)?;
        let existing = self.load()?.1;
        if defs.definitions.values().all(|d| {
            existing.definitions.get(&d.target.identity()) == Some(d)
                && (d.target.kind != Kind::Server
                    || existing
                        .edges
                        .iter()
                        .filter(|e| {
                            e.server == d.target.id && e.server_revision == d.target.revision
                        })
                        .eq(defs.edges.iter().filter(|e| e.server == d.target.id)))
        }) {
            return Ok(());
        }
        self.update(|r| {
            for d in defs.definitions.values() {
                let old: Set<_> = r
                    .edges
                    .iter()
                    .filter(|e| {
                        d.target.kind == Kind::Server
                            && e.server == d.target.id
                            && e.server_revision == d.target.revision
                    })
                    .collect();
                let new: Set<_> = defs
                    .edges
                    .iter()
                    .filter(|e| {
                        d.target.kind == Kind::Server
                            && e.server == d.target.id
                            && e.server_revision == d.target.revision
                    })
                    .collect();
                if r.definitions.contains_key(&d.target.identity()) {
                    check(old == new)?;
                }
                r.definitions.insert(d.target.identity(), d.clone());
            }
            r.edges.extend(defs.edges.clone());
            Ok(())
        })
    }
    pub fn configure(&self, c: Setup) -> Result<()> {
        self.update(|r| {
            let def = r.definitions.get(&c.target.identity()).ok_or_else(denied)?;
            check(
                name(&c.id)
                    && c.audience == def.audience
                    && strings(&c.allowed)
                    && name(&c.method)
                    && name(&c.client_ref)
                    && name(&c.issuer)
                    && c.secret_ref
                        .as_deref()
                        .is_none_or(|s| s.starts_with("vault:") && name(s))
                    && match (&c.owner, &c.designated) {
                        (Owner::User, None) => true,
                        (Owner::System, Some((p, a))) => name(p) && name(a),
                        _ => false,
                    },
            )?;
            let allowed: Scopes = def
                .contracts
                .values()
                .flat_map(|op| op.scopes.iter().cloned())
                .collect();
            check(c.allowed.is_subset(&allowed))?;
            if let Some(old) = r.configs.get(&c.id) {
                check(
                    c.revision == old.revision + 1
                        && c.target == old.target
                        && c.owner == old.owner
                        && c.designated == old.designated,
                )?;
            } else {
                check(c.revision == 1)?
            }
            r.history.push((c.id.clone(), c.revision, git::digest(&c)?));
            r.configs.insert(c.id.clone(), c.clone());
            Ok(())
        })
    }
    pub fn authorize(&self, a: Authorization, revision: u64) -> Result<()> {
        self.update(|r| r.authorize(&a, revision))
    }
    pub fn revoke(&self, id: &str, expected: u64) -> Result<()> {
        self.update(|r| {
            let g = r.grants.get_mut(id).ok_or_else(denied)?;
            check(g.data.version == expected && g.revoked_at.is_none())?;
            g.revoked_at = Some(unix_time_ms());
            g.data.version += 1;
            Ok(())
        })
    }
    pub fn ready(&self, id: &str) -> Result<bool> {
        let r = self.load()?.1;
        let g = r.grants.get(id).ok_or_else(denied)?;
        Ok(r.valid(g, &g.data.scopes))
    }
}
impl Records {
    fn authorize(&mut self, a: &Authorization, revision: u64) -> Result<()> {
        let c = self.configs.get(&a.config).ok_or_else(denied)?;
        check(
            c.enabled
                && c.revision == revision
                && c.owner == a.owner
                && name(&a.id)
                && name(&a.account)
                && name(&a.principal)
                && a.credential_ref.starts_with("vault:")
                && name(&a.credential_ref)
                && a.expires > unix_time_ms()
                && strings(&a.scopes)
                && a.scopes.is_subset(&c.allowed)
                && c.designated
                    .as_ref()
                    .is_none_or(|(p, b)| *p == a.principal && *b == a.account),
        )?;
        if let Some(g) = self.grants.get(&a.id) {
            check(
                g.data.version + 1 == a.version
                    && g.data.config == a.config
                    && g.data.principal == a.principal
                    && g.data.account == a.account,
            )?;
        } else {
            check(
                a.version == 1
                    && !self.grants.values().any(|g| {
                        g.data.config == a.config
                            && (c.owner == Owner::System
                                || g.data.account == a.account && g.data.principal == a.principal)
                    }),
            )?;
        }
        self.grants.insert(
            a.id.clone(),
            Grant {
                data: a.clone(),
                authority: c.authority()?,
                authorized_revision: c.revision,
                revoked_at: None,
            },
        );
        Ok(())
    }
    fn valid(&self, g: &Grant, scopes: &Scopes) -> bool {
        self.configs.get(&g.data.config).is_some_and(|c| {
            c.enabled
                && c.authority().ok().as_ref() == Some(&g.authority)
                && g.data.expires > unix_time_ms()
                && g.revoked_at.is_none()
                && scopes.is_subset(&c.allowed)
                && scopes.is_subset(&g.data.scopes)
        })
    }
}
impl<S: RunStore> Application<'_, S> {
    pub fn service_directory(&self) -> Result<Directory<'_>> {
        Directory::new(
            self.runtime.store().state_store().ok_or_else(denied)?,
            self.workspace(),
            self.application_name(),
        )
    }
}
mod manifest;
mod policy;
pub use manifest::*;
pub use policy::*;
mod execution;
pub use execution::route;
pub(crate) use policy::Pin;
mod waits;
pub use waits::*;
mod inspect;
pub use inspect::Review as PolicyReview;
