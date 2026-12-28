//! An authorized agent placement. It has no access to a Reply capability.
use super::*;
use agent360_core::composition::BindingContract;
use serde::{Serialize, de::DeserializeOwned};
use std::any::{Any, TypeId};

// Preserve the original schema address for previously reviewed settings.
pub(crate) const KEY: &str = "generate-response";
pub(crate) const SCHEMA: &str = "Generate Response";
pub(crate) struct CallAgent {
    task: Arc<dyn GraphTask>,
    scope: Arc<()>,
    retry_preflight: bool,
}
impl GraphTask for CallAgent {
    fn tracks_model_attempt(&self) -> bool {
        true
    }
    fn retry_preflight(&self) -> bool {
        self.retry_preflight
    }
    fn definition_id(&self) -> Option<&str> {
        Some(SCHEMA)
    }
    fn binding(&self) -> Option<&BindingContract> {
        self.task.binding()
    }
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        let b = self.task.binding().expect("typed agent call");
        (Some(&b.input), Some(&b.output))
    }
    fn references(&self) -> Vec<ComponentCall> {
        self.task.references()
    }
    fn execute(&self, input: Value, host: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        ctx.check_control()?;
        self.task.execute(input, host, ctx)
    }
}
pub(crate) fn operation(node: &Node) -> Option<&CallAgent> {
    (node.task.as_ref() as &dyn Any).downcast_ref()
}
impl ProjectBindings<'_> {
    /// Use the selected agent's model budget, permissions and typed result contract.
    /// No credential, tool grant or delivery route is introduced by this placement.
    pub fn call_agent<I, O>(&mut self, name: &str) -> Result<TypedStep<I, O>>
    where
        I: Serialize + DeserializeOwned + JsonSchema + 'static,
        O: Serialize + DeserializeOwned + JsonSchema + 'static,
    {
        self.call_agent_at(KEY, name)
    }

    /// Place a Call Agent step under a workflow-local ID. Each placement uses
    /// the same definition, contracts and authorization as `call_agent`.
    pub fn call_agent_at<I, O>(&mut self, id: &str, name: &str) -> Result<TypedStep<I, O>>
    where
        I: Serialize + DeserializeOwned + JsonSchema + 'static,
        O: Serialize + DeserializeOwned + JsonSchema + 'static,
    {
        self.require_step(KEY)?;
        let agent_key = format!("agent/{name}");
        let Some(Definition::Agent(agent)) = self
            .definitions
            .iter()
            .find(|(k, _)| k == &agent_key)
            .map(|(_, d)| &d.value)
        else {
            return Err(Error(format!("Call Agent requires selected {agent_key}")));
        };
        if agent.handler.is_some()
            && (TypeId::of::<I>() != TypeId::of::<String>()
                || TypeId::of::<O>() != TypeId::of::<String>())
        {
            return Err(Error(format!(
                "{agent_key}: message handler needs a String request and result"
            )));
        }
        let call = Callable::<I, O>::agent(name)
            .as_step(id, Effect::Reconcile)
            .into_node();
        Ok(TypedStep::bound(
            id,
            CallAgent {
                task: call.task,
                scope: self.scope.clone(),
                retry_preflight: agent.handler.is_none() && agent.processors.is_empty(),
            },
            Effect::Reconcile,
        ))
    }
}
pub(super) fn validate(graph: &Graph, owner: Option<&Arc<()>>) -> Result<()> {
    for node in graph.nodes.values() {
        if let Some(call) = operation(node)
            && (!owner.is_some_and(|s| Arc::ptr_eq(s, &call.scope))
                || node.effect != Effect::Reconcile
                || node.output.name != call.binding().unwrap().output)
        {
            return Err(Error(format!(
                "workflow/{}: foreign or incompatible Call Agent placement",
                graph.id
            )));
        }
    }
    Ok(())
}
/// Explicitly derive a text-only entry from a linear chat flow, never a
/// delivery-capable graph. No other workflow is implicitly adapted.
pub fn generation_only(chat: &Graph) -> Result<Graph> {
    let mut direct = chat.clone();
    let invalid = || {
        Error(format!(
            "workflow/{} needs a terminal Reply after Call Agent",
            chat.id
        ))
    };
    let mut calls = chat.nodes.values().filter(|n| operation(n).is_some());
    let call = calls.next().ok_or_else(invalid)?;
    let Transition::Next(end) = &call.next else {
        return Err(invalid());
    };
    let reply = direct.nodes.remove(end).ok_or_else(invalid)?;
    if calls.next().is_some()
        || !matches!(reply.next, Transition::End)
        || !agent360_application::messaging::builtin(&reply)
            .is_some_and(|m| m.kind == agent360_application::messaging::Kind::Reply)
        || call.output.name != std::any::type_name::<String>()
        || reply.reviewer.is_some()
        || direct
            .nodes
            .values()
            .any(|n| agent360_application::messaging::builtin(n).is_some())
    {
        return Err(invalid());
    }
    direct.nodes.get_mut(&call.id).ok_or_else(invalid)?.next = Transition::End;
    direct.output = call.output.clone();
    direct.version.push_str("-generation");
    direct.validate()?;
    Ok(direct)
}
