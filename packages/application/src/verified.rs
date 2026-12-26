//! A review receives evidence only from the running, pinned placement.
//! The serialized checkpoint holds references and a digest, never this capability.
use crate::{Application, Decision, VerifiedCaller};
use agent360_core::{
    ComponentCall, Error, GraphTask, Invocation, Operation, Result, RunStore, StepHost, TaskOutcome,
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    any::{Any, TypeId},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub struct Verified<T>(T);
impl<T> Verified<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}
pub enum AgentRequest<T> {
    Message(String),
    Review(Verified<T>),
}

fn denied() -> Error {
    Error("unverified workflow result".into())
}
struct Evidence {
    consumer: String,
    scope: String,
    ty: TypeId,
    value: Value,
    consumed: AtomicBool,
}
fn scope(ctx: &Invocation) -> Result<String> {
    crate::git::digest(&(
        &ctx.run_id,
        &ctx.step_id,
        &ctx.application,
        &ctx.caller,
        &ctx.user_id,
        &ctx.release_pin,
        &ctx.composition_revision,
        &ctx.service_revision,
        &ctx.config_generation,
        &ctx.placement_path,
    ))
}
pub(crate) fn request<T: DeserializeOwned + 'static>(
    agent: &str,
    ctx: &Invocation,
    text: String,
) -> Result<AgentRequest<T>> {
    let Some(seal) = &ctx.review_evidence else {
        return Ok(AgentRequest::Message(text));
    };
    let proof = seal.downcast_ref::<Evidence>().ok_or_else(denied)?;
    ctx.check_control()?;
    if proof.ty != TypeId::of::<T>()
        || proof.consumer != agent
        || proof.scope != scope(ctx)?
        || ctx.conversation.is_some()
        || proof.consumed.swap(true, Ordering::AcqRel)
    {
        return Err(denied());
    }
    Ok(AgentRequest::Review(Verified(
        serde_json::from_value(proof.value.clone()).map_err(|_| denied())?,
    )))
}

struct ReviewStep {
    task: Arc<dyn GraphTask>,
    producer: String,
    operation: ComponentCall,
    ty: TypeId,
}
#[doc(hidden)]
pub fn review_step<T: 'static>(
    task: Arc<dyn GraphTask>,
    producer: &str,
    operation: ComponentCall,
) -> Arc<dyn GraphTask> {
    Arc::new(ReviewStep {
        task,
        producer: producer.into(),
        operation,
        ty: TypeId::of::<T>(),
    })
}
impl GraphTask for ReviewStep {
    fn requires_review_proof(&self) -> bool {
        true
    }
    fn references(&self) -> Vec<ComponentCall> {
        self.task.references()
    }
    fn binding(&self) -> Option<&agent360_core::composition::BindingContract> {
        self.task.binding()
    }
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        self.task.boundary_types()
    }
    fn execute(&self, input: Value, host: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        ctx.check_control()?;
        let targets = self.references();
        let [ComponentCall::Agent { key }] = targets.as_slice() else {
            return Err(denied());
        };
        let consumer = key.clone();
        let value = host.review_result(ctx, &input)?;
        let mut child = ctx.clone();
        child.review_evidence = Some(Arc::new(Evidence {
            consumer,
            ty: self.ty,
            value,
            scope: scope(ctx)?,
            consumed: AtomicBool::new(false),
        }));
        self.task.execute(input, host, &child)
    }
}
impl<S: RunStore> Application<'_, S> {
    pub(crate) fn reviewed_result(
        &self,
        ctx: &Invocation,
        input: &Value,
        pin: bool,
    ) -> Result<Value> {
        if !ctx.durable || ctx.conversation.is_some() || ctx.review_evidence.is_some() {
            return Err(denied());
        }
        let run = self.graph_run(&ctx.run_id)?;
        self.check_saved_release(&run)?;
        if run.id != ctx.run_id
            || run.context.caller != ctx.caller
            || run.context.user_id != ctx.user_id
            || run.context.application != ctx.application
            || run.context.release_pin != ctx.release_pin
            || run.context.composition_revision != ctx.composition_revision
            || run.context.service_revision != ctx.service_revision
            || run.context.config_generation != ctx.config_generation
            || run.release != self.execution_release(&ctx.run_id, ctx)?
            || run.context.conversation.is_some()
        {
            return Err(denied());
        }
        if !pin && self.authorizer.is_some() {
            self.authorize(
                &VerifiedCaller::new(&ctx.caller)?,
                Operation::ResumeRun(run.id.clone()),
            )?;
        }
        let graph = self.workflow_at(&run.workflow, &run.release, run.context.explicit_reply)?;
        let step = run.steps.get(&ctx.step_id).ok_or_else(denied)?;
        let node = graph.nodes.get(&step.node).ok_or_else(denied)?;
        let edge = (node.task.as_ref() as &dyn Any)
            .downcast_ref::<ReviewStep>()
            .ok_or_else(denied)?;
        if graph.version != run.version
            || (pin && (step.status != "ready" || step.attempts != 0))
            || (!pin && step.status != "running")
            || step.input != *input
            || step.version != node.version
            || step.attempts != ctx.attempt as usize
            || !pin
                && !matches!((&node.reviewer, &step.approval), (None, None))
                && !matches!((&node.reviewer,&step.approval),(Some(owner),Some(a)) if a.reviewer==*owner && a.decision==Some(true) && a.action==step.action)
        {
            return Err(denied());
        }
        let (prefix, current) = ctx.step_id.rsplit_once('/').ok_or_else(denied)?;
        let i = current
            .split_once(':')
            .and_then(|(n, _)| n.parse::<usize>().ok())
            .filter(|n| *n >= 2)
            .ok_or_else(denied)?;
        // The only supported hand-off is producer -> lossless formatter -> review.
        // Require the exact occurrence, even when a branch or iteration repeats a name.
        let source_path = format!("{prefix}/{}:{}", i - 2, edge.producer);
        let source = run.steps.get(&source_path).ok_or_else(denied)?;
        let producer = graph.nodes.get(&edge.producer).ok_or_else(denied)?;
        let Some(Decision::Next(formatter)) = &source.decision else {
            return Err(denied());
        };
        let middle = run
            .steps
            .get(&format!("{prefix}/{}:{formatter}", i - 1))
            .ok_or_else(denied)?;
        let result = source.output.as_ref().ok_or_else(denied)?;
        let op = json!(edge.operation);
        if producer.version != source.version
            || middle.node != *formatter
            || graph
                .nodes
                .get(formatter)
                .is_none_or(|n| n.version != middle.version)
            || source.action["arguments"] != source.input
            || source.node != edge.producer
            || source.status != "completed"
            || json!(producer.task.references()) != json!([op])
            || source.action["targets"] != json!([op])
            || middle.status != "completed"
            || middle.input != *result
            || middle.output.as_ref() != Some(input)
            || !matches!(&middle.decision,Some(Decision::Next(id)) if id==&step.node)
            || serde_json::from_str::<Value>(input.as_str().ok_or_else(denied)?)
                .map_err(|_| denied())?
                != *result
        {
            return Err(denied());
        }
        if let ComponentCall::Tool { key } = &edge.operation
            && !edge.binding().is_some_and(|c| c.disabled.contains(key))
        {
            return Err(denied());
        }
        let store = self.runtime.store().state_store().ok_or_else(denied)?;
        let namespace = json!(["verified-results.v1", self.application_key(), run.id]).to_string();
        let record = json!({"producer":source_path,"operation":op,"version":source.version,
            "result":crate::git::digest(result)?,"scope":scope(ctx)?,"consumer":ctx.step_id,"release":run.release});
        if let Some(saved) = store.load(&namespace, &ctx.step_id)? {
            if saved.value != record {
                return Err(denied());
            }
        } else if pin {
            store.compare_exchange(&namespace, &ctx.step_id, None, record)?;
        } else {
            return Err(denied());
        }
        ctx.check_control()?;
        Ok(result.clone())
    }
}
