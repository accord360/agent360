//! Discovery and append-only release evidence. Discovery never executes an entry.
use crate::{Application, DiscoveryScope, Error, Result, git};
use agent360_core::{RunStore, StateStore, composition::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct PublicDefinition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub description: String,
    pub input: Value,
    pub output: Value,
    pub effects: Vec<String>,
    pub source: Option<String>,
    pub version: String,
}
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Authored {
    pub definitions: BTreeMap<String, PublicDefinition>,
    pub edges: Vec<(String, String, UseRole, String)>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Inventory {
    pub application: String,
    pub release: String,
    pub definitions: BTreeMap<String, PublicDefinition>,
    pub uses: Vec<UseRef>,
}
#[derive(Default, Deserialize)]
pub struct Browse {
    pub key: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
    pub snapshot: Option<String>,
    pub direction: Option<String>,
    pub needs: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum GrantOrigin {
    Local,
    Personal,
    Shared,
    System,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct UsageEvidence {
    pub call: Occurrence,
    pub subject_ref: String,
    pub origin: GrantOrigin,
    pub connection_ref: String,
    pub method: Option<String>,
}
fn missing() -> Error {
    Error("catalog resource not found".into())
}
fn namespace(scope: &str) -> String {
    json!(["composition.v1", scope]).to_string()
}
fn retain(store: &dyn StateStore, namespace: &str, key: &str, data: Value) -> Result<()> {
    if store.load(namespace, key)?.is_none()
        && store
            .compare_exchange(namespace, key, None, data.clone())
            .is_ok()
    {
        return Ok(());
    }
    if store.load(namespace, key)?.is_some_and(|v| v.value == data) {
        Ok(())
    } else {
        Err(Error("immutable composition evidence conflict".into()))
    }
}
impl Inventory {
    pub fn reference(&self, key: &str) -> Result<DefinitionRef> {
        let item = self.definitions.get(key).ok_or_else(missing)?;
        Ok(DefinitionRef {
            application: self.application.clone(),
            key: key.into(),
            revision: item.version.clone(),
        })
    }
    pub fn snapshot_id(&self) -> Result<String> {
        git::digest(self)
    }
    pub fn retain(&self, store: &dyn StateStore, scope: &str) -> Result<String> {
        let id = self.snapshot_id()?;
        retain(store, &namespace(scope), &id, json!(self))?;
        Ok(id)
    }
    pub fn restore(store: &dyn StateStore, scope: &str, id: &str) -> Result<Self> {
        let data = store.load(&namespace(scope), id)?.ok_or_else(missing)?;
        let inv: Self = serde_json::from_value(data.value).map_err(|_| missing())?;
        if inv.snapshot_id()? != id {
            return Err(missing());
        }
        Ok(inv)
    }
    pub fn record(&self, store: &dyn StateStore, scope: &str, event: &UsageEvidence) -> Result<()> {
        if self.release != event.call.release || !self.uses.contains(&event.call.binding) {
            return Err(missing());
        }
        let snapshot = self.retain(store, scope)?;
        let key = git::digest(&(event.call.effect_key()?, event.call.attempt))?;
        retain(
            store,
            &json!(["occurrence.v1", scope, snapshot]).to_string(),
            &key,
            json!(event),
        )
    }
    pub fn occurrences(
        &self,
        store: &dyn StateStore,
        scope: &str,
        binding: &UseRef,
    ) -> Result<Vec<UsageEvidence>> {
        if !self.uses.contains(binding) {
            return Err(missing());
        }
        let mut out = vec![];
        for (_, entry) in
            store.list(&json!(["occurrence.v1", scope, self.snapshot_id()?]).to_string())?
        {
            let item: UsageEvidence = serde_json::from_value(entry.value).map_err(|_| missing())?;
            if item.call.binding == *binding {
                out.push(item)
            }
        }
        out.sort_by_key(|i| (i.call.invocation.clone(), i.call.attempt));
        Ok(out)
    }
    fn page(
        &self,
        scope: &str,
        access: DiscoveryScope<'_>,
        sources: bool,
        q: &Browse,
    ) -> Result<Value> {
        let visible = |k: &str| match access {
            DiscoveryScope::All => true,
            DiscoveryScope::Only(keys) => keys.contains(k),
        };
        let id = self.snapshot_id()?;
        let limit = q.limit.unwrap_or(40);
        if !(1..=100).contains(&limit) {
            return Err(Error("page size must be 1..100".into()));
        }
        let tag = git::digest(&(
            scope,
            &id,
            match access {
                DiscoveryScope::All => None,
                DiscoveryScope::Only(keys) => Some(keys),
            },
            sources,
            &q.key,
            &q.direction,
            limit,
        ))?;
        let offset = match &q.cursor {
            None => 0,
            Some(s) => s
                .split_once('.')
                .filter(|(t, _)| *t == tag)
                .and_then(|(_, n)| n.parse::<usize>().ok())
                .ok_or_else(|| Error("invalid or stale registry cursor".into()))?,
        };
        let project = |k: &String, d: &PublicDefinition| {
            let mut item = d.clone();
            if !sources {
                item.source = None
            }
            json!({"key":k,"definition":item})
        };
        let mut result =
            json!({"snapshot":id,"release":self.release,"application":self.application});
        let mut rows = vec![];
        if let Some(key) = &q.key {
            let d = self
                .definitions
                .get(key)
                .filter(|_| visible(key))
                .ok_or_else(missing)?;
            result["selected"] = project(key, d);
            for edge in &self.uses {
                let matched = match q.direction.as_deref() {
                    Some("incoming") => edge.target.key == *key,
                    Some("outgoing") => edge.owner.key == *key,
                    None => edge.owner.key == *key || edge.target.key == *key,
                    _ => return Err(Error("invalid direction".into())),
                };
                if matched
                    && visible(&edge.owner.key)
                    && visible(&edge.target.key)
                    && (edge.role != UseRole::Route || visible(&edge.placement))
                {
                    rows.push(json!(edge))
                }
            }
        } else {
            rows.extend(
                self.definitions
                    .iter()
                    .filter(|(k, _)| visible(k))
                    .map(|(k, d)| project(k, d)),
            );
        }
        if offset > rows.len() {
            return Err(missing());
        }
        let end = (offset + limit).min(rows.len());
        if end < rows.len() {
            result["next"] = json!(format!("{tag}.{end}"))
        }
        result["items"] = json!(&rows[offset..end]);
        Ok(result)
    }
}
impl<S: RunStore> Application<'_, S> {
    pub fn composition_inventory(&self) -> Result<Inventory> {
        let authored = &self.settings.authored;
        let mut definitions = authored.definitions.clone();
        let app = self.application_name().to_owned();
        let release = self.settings.release.clone();
        let mut edges = authored.edges.clone();
        let catalog = self.definitions();
        for (key, d) in &catalog {
            if matches!(
                d.kind.as_str(),
                "agent" | "workflow" | "tool" | "executor" | "mcp"
            ) {
                let item = definitions.entry(key.clone()).or_default();
                if item.version.is_empty() {
                    item.version = git::digest(&(&release, key, &d.config))?
                }
                if item.description.is_empty() {
                    item.description = d.config["name"].as_str().unwrap_or(&d.id).to_owned()
                }
                if item.input.is_null() {
                    item.input = d.config["input"].clone()
                }
                if item.output.is_null() {
                    item.output = d.config["output"].clone()
                }
            }
            if d.kind == "agent-tool" || d.kind == "step" {
                let [owner, label]: [String; 2] =
                    serde_json::from_str(&d.id).map_err(|_| missing())?;
                let (kind, role) = if d.kind == "step" {
                    ("workflow", UseRole::Step)
                } else {
                    ("agent", UseRole::Tool)
                };
                for target in &d.references {
                    edges.push((
                        format!("{kind}/{owner}"),
                        label.clone(),
                        role,
                        target.clone(),
                    ))
                }
            }
        }
        let mut index = Inventory {
            application: app,
            release,
            definitions,
            uses: vec![],
        };
        let mut seen = BTreeSet::new();
        for (owner, placement, role, target) in edges {
            if !index.definitions.contains_key(&owner) || !index.definitions.contains_key(&target) {
                continue;
            }
            let owner = index.reference(&owner)?;
            let target = index.reference(&target)?;
            let revision = git::digest(&(&owner, &placement, role, &target))?;
            seen.insert(UseRef {
                owner,
                target,
                placement,
                role,
                revision,
            });
        }
        index.uses = seen.into_iter().collect();
        Ok(index)
    }
    pub fn browse_registry(
        &self,
        access: DiscoveryScope<'_>,
        sources: bool,
        request: &Browse,
    ) -> Result<Value> {
        let scope = self.workspace().scope(self.application_name())?;
        if let Some(workflow) = &request.needs {
            if let DiscoveryScope::Only(visible) = access
                && !visible.contains(&format!("workflow/{workflow}"))
            {
                return Err(missing());
            }
            let m = self.service_manifest(workflow)?;
            return Ok(json!({"workflow":workflow,"requirements":m.inspect(access)}));
        }
        let index = if let Some(id) = &request.snapshot {
            Inventory::restore(
                self.runtime.store().state_store().ok_or_else(missing)?,
                &scope,
                id,
            )?
        } else {
            self.composition_inventory()?
        };
        index.page(&scope, access, sources, request)
    }
    pub(crate) fn retain_inventory(&self) -> Result<()> {
        if let Some(store) = self.runtime.store().state_store()
            && !self.settings.authored.definitions.is_empty()
        {
            self.composition_inventory()?
                .retain(store, &self.workspace().scope(self.application_name())?)?;
        }
        Ok(())
    }
}
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn record_composed_call(
        &self,
        ctx: &crate::Invocation,
        target: &agent360_core::ComponentCall,
    ) -> Result<()> {
        use crate::services::{Mode, Provenance};
        if !ctx.durable || ctx.attempt == 0 {
            return Ok(());
        }
        let (Some(pin), Some(place)) = (&ctx.composition_revision, ctx.placement_path.last())
        else {
            return Ok(());
        };
        let key = match target {
            agent360_core::ComponentCall::Mcp { server, tool } => {
                format!("mcp-tool/{server}.{tool}")
            }
            _ => crate::component_target(target.clone()),
        };
        let Some((owner, label)) = place.rsplit_once('/') else {
            return Ok(());
        };
        let store = self.runtime.store().state_store().ok_or_else(missing)?;
        let scope = self.workspace().scope(self.application_name())?;
        let inventory = Inventory::restore(store, &scope, pin)?;
        let Some(edge) = inventory
            .uses
            .iter()
            .find(|u| u.owner.key == owner && u.placement == label && u.target.key == key)
        else {
            return Ok(());
        };
        let (origin, slot) = if ctx.service_revision.is_some() {
            let p = self.service_pin(ctx)?;
            let primary = p.assignments.iter().find(|a| {
                a.need.path == ctx.placement_path && a.need.source == a.need.target.key()
            });
            let origin = match (&p.mode, primary.map(|a| a.source)) {
                (_, Some(Provenance::Shared)) => GrantOrigin::Shared,
                (Mode::User, Some(Provenance::Personal)) => GrantOrigin::Personal,
                (Mode::System { .. }, Some(_)) => GrantOrigin::System,
                _ => GrantOrigin::Local,
            };
            (
                origin,
                primary.and_then(|a| a.slot.clone()).unwrap_or_default(),
            )
        } else {
            (GrantOrigin::Local, String::new())
        };
        let event = UsageEvidence {
            call: Occurrence {
                root: ctx
                    .control_root
                    .clone()
                    .unwrap_or_else(|| ctx.run_id.clone()),
                parent: ctx.run_id.clone(),
                binding: edge.clone(),
                invocation: git::digest(&(&ctx.step_id, &ctx.placement_path))?,
                attempt: ctx.attempt,
                release: inventory.release.clone(),
            },
            subject_ref: git::digest(&(&scope, &ctx.caller))?,
            origin,
            connection_ref: slot,
            method: None,
        };
        inventory.record(store, &scope, &event)
    }
}
