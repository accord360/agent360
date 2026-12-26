//! Direct access to the running implementation. Discovery never returns these handles.
use crate::{Application, ComponentHandle, Error, Graph, Result, Tool};
use agent360_core::{ComponentCall, McpServer, RunStore};
use std::{collections::BTreeMap, sync::Arc};

/// Shared by all host configurations compiled from one project, never serialized.
#[derive(Default, Clone)]
pub struct Selected {
    pub plan: crate::services::Plan,
    pub instance: Arc<()>,
    pub prior_tools: BTreeMap<(String, String), Arc<dyn Tool>>,
    pub bodies: BTreeMap<String, Arc<dyn Tool>>,
    pub servers: BTreeMap<String, Arc<dyn McpServer>>,
}
impl std::fmt::Debug for Selected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Selected").finish_non_exhaustive()
    }
}
fn missing() -> Error {
    Error("component unavailable".into())
}
pub struct Server<'a> {
    name: &'a str,
    implementation: &'a dyn McpServer,
}
impl<'a> Server<'a> {
    pub fn new(name: &'a str, implementation: &'a dyn McpServer) -> Self {
        Self {
            name,
            implementation,
        }
    }
    /// Select the server-qualified operation. Only the host dispatches this call.
    pub fn operation(&self, name: &str) -> Result<ComponentCall> {
        if !self.implementation.tools()?.iter().any(|t| t.name == name) {
            return Err(missing());
        }
        Ok(ComponentCall::Mcp {
            server: self.name.into(),
            tool: name.into(),
        })
    }
}
impl<'resources, S: RunStore> Application<'resources, S> {
    pub fn from_selection(&self, instance: &Arc<()>) -> bool {
        Arc::ptr_eq(instance, &self.settings.selected.instance)
    }
    pub fn agent(&self, key: &str) -> Result<ComponentHandle<'_, 'resources, S>> {
        self.agent_definition(key)?;
        self.get(key)
    }
    pub fn agents(&self) -> impl Iterator<Item = &str> {
        self.components
            .iter()
            .filter(|(_, v)| v.agent.is_some())
            .map(|(k, _)| k.as_str())
    }
    pub fn workflows(&self) -> impl Iterator<Item = &Graph> {
        self.workflows.values().map(AsRef::as_ref)
    }
    pub fn tools(&self) -> impl Iterator<Item = &dyn Tool> {
        self.tools.values().map(AsRef::as_ref)
    }
    pub fn mcp_server(&self, name: &str) -> Result<Server<'_>> {
        let (name, server) = self
            .settings
            .selected
            .servers
            .get_key_value(name)
            .or_else(|| self.mcp.get_key_value(name))
            .ok_or_else(missing)?;
        Ok(Server::new(name, server.as_ref()))
    }
    pub fn step(&self, name: &str) -> Result<&dyn Tool> {
        self.settings
            .selected
            .bodies
            .get(&format!("step-definition/{name}"))
            .map(AsRef::as_ref)
            .ok_or_else(missing)
    }
    pub fn function(&self, name: &str) -> Result<&dyn Tool> {
        self.settings
            .selected
            .bodies
            .get(&format!("function/{name}"))
            .map(AsRef::as_ref)
            .ok_or_else(missing)
    }
}

impl<S: RunStore> Application<'_, S> {
    pub(crate) fn validate_binding(
        &self,
        call: &ComponentCall,
        b: &agent360_core::composition::BindingContract,
        release: &str,
    ) -> Result<()> {
        let ok = match call {
            ComponentCall::Workflow { key } => {
                let g = self.workflow_at(key, release, false)?;
                g.input.name == b.input && g.output.name == b.output
            }
            ComponentCall::Tool { key } => {
                // Use the same release-scoped resolution order as dispatch. A prior tool
                // must never satisfy a new project's dependency.
                let selected = &self.settings.selected;
                let prior = if release != self.settings.release {
                    selected.prior_tools.get(&(release.to_owned(), key.clone()))
                } else {
                    None
                };
                let t = prior
                    .or_else(|| selected.bodies.get(key))
                    .or_else(|| self.tools.get(key))
                    .ok_or_else(missing)?;
                t.definition().input_schema == b.input_schema
                    && t.output_schema().as_ref() == Some(&b.output_schema)
            }
            ComponentCall::Agent { key } => {
                if b.output != std::any::type_name::<String>() {
                    let mut schema = b.output_schema.clone();
                    if let Some(o) = schema.as_object_mut() {
                        o.remove("$schema");
                    }
                    crate::agent_schema::compile("requested output", &schema)?;
                }
                self.agent_definition(key).is_ok()
            }
            ComponentCall::ConnectedApp { app, operation } => self
                .settings
                .selected
                .plan
                .services
                .get(&format!("connected-app/{app}"))?
                .contracts
                .get(operation)
                .is_some_and(|c| {
                    crate::git::digest(&(&b.input_schema, &b.output_schema))
                        .ok()
                        .as_ref()
                        == Some(&c.schema)
                }),
            ComponentCall::Mcp { server, tool } => {
                self.mcp_server(server)?.operation(tool)?;
                self.settings
                    .selected
                    .plan
                    .services
                    .definitions
                    .get(&format!("mcp-server/{server}"))
                    .is_none_or(|d| {
                        d.contracts.get(tool).is_some_and(|c| {
                            crate::git::digest(&(&b.input_schema, &b.output_schema))
                                .ok()
                                .as_ref()
                                == Some(&c.schema)
                        })
                    })
            }
            _ => false,
        };
        if !ok || !(1..=32).contains(&b.limit) {
            return Err(Error("incompatible binding contract or limit".into()));
        }
        Ok(())
    }
}
