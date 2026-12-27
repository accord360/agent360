//! Versioned identities. A retry is a new attempt of the same occurrence.
use serde::{Deserialize, Serialize};

/// Ordered by minimum recovery protection. Reconciliation is the most restrictive.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    Pure,
    Idempotent,
    Reconcile,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DefinitionRef {
    pub application: String,
    pub key: String,
    pub revision: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UseRole {
    Tool,
    Step,
    Skill,
    Dependency,
    Route,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UseRef {
    pub owner: DefinitionRef,
    pub placement: String,
    pub role: UseRole,
    pub target: DefinitionRef,
    pub revision: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occurrence {
    pub release: String,
    pub root: String,
    pub parent: String,
    pub binding: UseRef,
    pub invocation: String,
    pub attempt: u32,
}
impl Occurrence {
    /// Stable on retry. Separate loop iterations supply distinct invocation IDs.
    pub fn effect_key(&self) -> crate::Result<String> {
        if [&self.release, &self.root, &self.parent, &self.invocation]
            .iter()
            .any(|v| v.trim().is_empty() || v.len() > 256)
            || self.attempt == 0
        {
            return Err(crate::Error("invalid invocation identity".into()));
        }
        serde_json::to_string(&(
            &self.release,
            &self.root,
            &self.parent,
            &self.binding,
            &self.invocation,
        ))
        .map_err(|_| crate::Error("invalid occurrence".into()))
    }
}

use crate::{ComponentCall, Error, Invocation, Result, StepHost, TaskOutcome};
use serde_json::Value;

/// An execution-scoped view. Only declared edges can be resolved. It cannot be
/// serialized, detached from the caller or used to manufacture a new subject.
#[derive(Clone, Copy)]
pub struct RunProject<'a> {
    host: &'a dyn StepHost,
    context: &'a Invocation,
    targets: &'a [ComponentCall],
}
impl<'a> RunProject<'a> {
    pub fn new(
        host: &'a dyn StepHost,
        context: &'a Invocation,
        targets: &'a [ComponentCall],
    ) -> Self {
        Self {
            host,
            context,
            targets,
        }
    }
    /// Access only the reviewed resources for this particular placement.
    pub fn skill(self, id: &str, resource: Option<&str>) -> Result<String> {
        self.context.check_control()?;
        self.host.read_skill(self.context, id, resource)
    }
    fn resolve(self, match_target: impl Fn(&ComponentCall) -> bool) -> Result<RunComponent<'a>> {
        self.context.check_control()?;
        let target = self
            .targets
            .iter()
            .find(|v| match_target(v))
            .ok_or_else(|| Error("component unavailable in this placement".into()))?;
        Ok(RunComponent {
            host: self.host,
            context: self.context,
            target,
        })
    }
    pub fn agent(self, id: &str) -> Result<RunComponent<'a>> {
        self.resolve(|t| matches!(t,ComponentCall::Agent{key} if key==id))
    }
    pub fn workflow(self, id: &str) -> Result<RunComponent<'a>> {
        self.resolve(|t| matches!(t,ComponentCall::Workflow{key} if key==id))
    }
    pub fn tool(self, id: &str) -> Result<RunComponent<'a>> {
        self.resolve(|t| matches!(t,ComponentCall::Tool{key} if key==id))
    }
    pub fn step(self, name: &str) -> Result<RunComponent<'a>> {
        self.tool(&format!("step-definition/{name}"))
    }
    pub fn function(self, name: &str) -> Result<RunComponent<'a>> {
        self.tool(&format!("function/{name}"))
    }
    pub fn operation(self, id: &str, name: &str) -> Result<RunComponent<'a>> {
        self.resolve(|t| matches!(t,ComponentCall::Mcp{server,tool} if server==id && tool==name))
    }
    pub fn target(self, call: &ComponentCall) -> Result<RunComponent<'a>> {
        match call {
 ComponentCall::Tool{key}=>self.tool(key),
 ComponentCall::Workflow{key}=>self.workflow(key),
 ComponentCall::Agent{key}=>self.agent(key),
 ComponentCall::ConnectedApp{..}=>self.resolve(|t|matches!((call,t),(ComponentCall::ConnectedApp{app:a,operation:b},ComponentCall::ConnectedApp{app:c,operation:d}) if a==c&&b==d)),
 ComponentCall::Mcp{server,tool}=>self.operation(server,tool),
 _=>Err(Error("not a reusable callable".into()))
 }
    }
}
pub struct RunComponent<'a> {
    host: &'a dyn StepHost,
    context: &'a Invocation,
    target: &'a ComponentCall,
}
impl RunComponent<'_> {
    pub fn invoke(&self, input: Value) -> Result<TaskOutcome> {
        self.context.check_control()?;
        self.host.reserve_call(self.context, self.target)?;
        self.host.call(self.target, input, self.context)
    }
    pub fn call<I: Serialize, O: serde::de::DeserializeOwned>(&self, input: I) -> Result<O> {
        match self
            .invoke(serde_json::to_value(input).map_err(|_| Error("invalid call input".into()))?)?
        {
            TaskOutcome::Completed(v) => {
                serde_json::from_value(v).map_err(|_| Error("invalid call output".into()))
            }
            TaskOutcome::Failed { error, .. } => Err(Error(error)),
            _ => Err(Error("nested call suspended".into())),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BindingContract {
    pub input: String,
    pub output: String,
    pub input_schema: Value,
    pub output_schema: Value,
    pub disabled: std::collections::BTreeSet<String>,
    pub limit: usize,
}
impl RunComponent<'_> {
    pub fn invoke_bound(&self, input: Value, contract: &BindingContract) -> Result<TaskOutcome> {
        let mut child = self.context.clone();
        child.check_control()?;
        child
            .disabled_tools
            .extend(contract.disabled.iter().cloned());
        let remaining = child.depth_remaining.unwrap_or(32).min(contract.limit);
        child.depth_remaining = Some(
            remaining
                .checked_sub(1)
                .ok_or_else(|| Error("binding depth exhausted".into()))?,
        );
        child.requested_result = (matches!(self.target, ComponentCall::Agent { .. })
            && contract.output != std::any::type_name::<String>())
        .then(|| contract.output_schema.clone());
        if let Some(schema) = &mut child.requested_result
            && let Some(obj) = schema.as_object_mut()
        {
            obj.remove("$schema");
        }
        self.host.reserve_call(&child, self.target)?;
        let result = self.host.call(self.target, input, &child)?;
        if let TaskOutcome::Awaiting { child_run } = &result {
            *self
                .context
                .waiting_child
                .lock()
                .map_err(|_| Error("call interrupted".into()))? = Some(child_run.clone());
        }
        Ok(result)
    }
}
