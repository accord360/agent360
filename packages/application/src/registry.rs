//! Read-only discovery of registered code, independent of editable Studio settings.
use crate::{
    Application, ComponentDescriptor, ComponentKind, RegistryKind, catalog::public_contract,
};
use agent360_core::{Error, Result, RunStore};
use std::collections::{BTreeMap, BTreeSet};

/// The trusted host supplies authorized catalog keys for the current application.
/// A scope confers discovery only, never execution or editing privileges.
#[derive(Clone, Copy)]
pub enum DiscoveryScope<'a> {
    Only(&'a BTreeSet<String>),
    All,
}

/// A detached view containing only descriptors visible at discovery time.
pub struct Registry(BTreeMap<String, ComponentDescriptor>);

impl Registry {
    pub fn list(&self) -> impl ExactSizeIterator<Item = &ComponentDescriptor> {
        self.0.values()
    }

    /// Look up an exact kind/id key. Denied and unknown keys are indistinguishable.
    pub fn resolve(&self, key: &str) -> Result<&ComponentDescriptor> {
        self.0
            .get(key)
            .ok_or_else(|| Error("catalog resource not found".into()))
    }
}

impl<S: RunStore> Application<'_, S> {
    pub fn registry(&self, scope: DiscoveryScope<'_>) -> Registry {
        let mut entries = BTreeMap::new();
        let release = &self.settings.release;
        let mut add = |kind: RegistryKind, id: &str, version: &str| {
            let key = kind.key(id);
            if matches!(scope, DiscoveryScope::Only(keys) if !keys.contains(&key)) {
                return;
            }
            let contract = if kind == RegistryKind::Tool {
                self.tool_contracts.get(id)
            } else {
                None
            };
            entries.insert(
                key,
                ComponentDescriptor {
                    kind,
                    id: id.into(),
                    release: release.clone(),
                    version: version.into(),
                    input_schema: contract.map(|c| public_contract(c.input.clone())),
                    output_schema: contract.and_then(|c| c.output.clone()).map(public_contract),
                },
            );
        };
        for item in self.components() {
            match item.kind {
                ComponentKind::Agent => add(RegistryKind::Agent, item.key, release),
                ComponentKind::Executor => add(RegistryKind::Executor, item.key, release),
                ComponentKind::Workflow => add(
                    RegistryKind::Workflow,
                    item.key,
                    &self.workflows[item.key].version,
                ),
            }
        }
        for key in self.tool_contracts.keys() {
            add(RegistryKind::Tool, key, release);
        }
        Registry(entries)
    }
}

pub(crate) struct ToolContract {
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
}

impl<S: RunStore> Application<'_, S> {
    // A shared tool can have many owners. An agent cannot attach the same key twice.
    // Stage every contract before mutating the host so an invalid batch leaves no entries.
    pub(crate) fn install_tools(
        &mut self,
        tools: impl IntoIterator<Item = (String, ToolContract)>,
    ) -> Result<()> {
        let mut pending = BTreeMap::new();
        for (key, mut contract) in tools {
            if key.trim().is_empty() || pending.contains_key(&key) {
                return Err(Error("blank or duplicate tool name".into()));
            }
            if let Some(previous) = self.tool_contracts.get(&key) {
                if previous.input != contract.input
                    || matches!((&previous.output, &contract.output), (Some(a), Some(b)) if a != b)
                {
                    return Err(Error(format!("conflicting tool schema: {key}")));
                }
                if contract.output.is_none() {
                    contract.output.clone_from(&previous.output);
                }
            }
            pending.insert(key, contract);
        }
        self.tool_contracts.extend(pending);
        Ok(())
    }
}
