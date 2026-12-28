//! Typed sequential composition over the existing durable graph.
use crate::*;
mod controls;
pub use controls::{Branch, ConditionalPaths, Each, Indexed, ItemOutcome, map};
use serde::de::DeserializeOwned;
use std::{marker::PhantomData, sync::Arc};

/// A step whose input and output types come from its annotated handler.
pub struct TypedStep<I, O> {
    node: Node,
    signature: PhantomData<fn(I) -> O>,
}
impl TypedStep<String, String> {
    /// Accept a typed tool receipt through an immediately preceding lossless formatter.
    pub fn verified_from<T: 'static>(mut self, source: &str, tool: &str) -> Self {
        self.node.task = agent360_application::review_step::<T>(
            self.node.task,
            source,
            ComponentCall::Tool { key: tool.into() },
        );
        self
    }
}
impl<I, O> TypedStep<I, O> {
    #[doc(hidden)]
    pub fn from_handler(effect: Effect, register: fn(StepOptions) -> Node) -> Self {
        Self {
            node: register(StepOptions {
                version: "1".into(),
                input: Input::Root,
                next: Transition::End,
                effect,
                reviewer: None,
                references: vec![],
            }),
            signature: PhantomData,
        }
    }
    /// Share a library identity across workflows without merging their bindings.
    pub fn definition(mut self, id: impl Into<String>) -> Self {
        if self.node.task.tracks_model_attempt()
            || agent360_application::messaging::builtin(&self.node).is_some()
        {
            // Built-ins have fixed identity. Reject attempts to hide them behind project definitions during assembly.
            self.node.version.clear();
            return self;
        }
        self.node.task = Arc::new(StepDefinition {
            id: id.into(),
            task: self.node.task,
        });
        self
    }
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.node.version = version.into();
        self
    }
    pub fn review_if(mut self, required: bool, reviewer: impl Into<String>) -> Self {
        self.node.reviewer = required.then(|| reviewer.into());
        self
    }
}

impl TypedStep<String, String> {
    /// Choose a registered agent by its stable key, independently of its display name.
    pub fn agent(id: impl Into<String>, agent: &AgentRegistration<'_>, effect: Effect) -> Self {
        Self::agent_key(id, agent.key(), effect)
    }
    /// A forward reference checked against the project during graph validation.
    pub fn agent_key(id: impl Into<String>, agent: &str, effect: Effect) -> Self {
        Self {
            node: Node {
                id: id.into(),
                version: "1".into(),
                input: Input::Root,
                output: Contract::typed::<String>(),
                task: Arc::new(tasks::CallTask(ComponentCall::Agent {
                    key: agent.to_owned(),
                })),
                next: Transition::End,
                effect,
                reviewer: None,
            },
            signature: PhantomData,
        }
    }
}

/// A chain enforces compatibility between each output and the next input.
///
/// ```compile_fail
/// use agent360_sdk::{Sequence, TypedStep};
/// fn incompatible(chain: Sequence<String,u32>, step: TypedStep<String,String>) {
///     chain.then(step);
/// }
/// ```
pub struct Sequence<I, O> {
    builder: WorkflowBuilder,
    prefix: Vec<Node>,
    last: Node,
    signature: PhantomData<fn(I) -> O>,
}
/// After START, the next placement must be an executable typed step.
pub struct StartedWorkflow(WorkflowBuilder);

impl StartedWorkflow {
    pub fn then<I, O>(self, step: TypedStep<I, O>) -> Sequence<I, O> {
        self.0.then(step)
    }
}

impl WorkflowBuilder {
    /// Place the SDK START step before the typed workflow input.
    pub fn start(self, _: builtins::Start) -> StartedWorkflow {
        StartedWorkflow(self)
    }

    /// Start a typed chain. The first step consumes the root input.
    pub fn then<I, O>(self, step: TypedStep<I, O>) -> Sequence<I, O> {
        Sequence {
            builder: self,
            prefix: vec![],
            last: step.node,
            signature: PhantomData,
        }
    }
}
impl<I, O> Sequence<I, O> {
    pub fn then<T>(mut self, mut step: TypedStep<O, T>) -> Sequence<I, T> {
        self.last.next = Transition::Next(step.node.id.clone());
        self.prefix.push(self.last);
        step.node.input = Input::Previous;
        Sequence {
            builder: self.builder,
            prefix: self.prefix,
            last: step.node,
            signature: PhantomData,
        }
    }
    pub fn max_steps(mut self, n: usize) -> Self {
        self.builder = self.builder.max_steps(n);
        self
    }
}
impl<I: DeserializeOwned, O: DeserializeOwned> Sequence<I, O> {
    /// Place the SDK END step after the final typed output and build the graph.
    pub fn end(self, _: builtins::End) -> Result<Graph> {
        self.build()
    }

    pub fn build(self) -> Result<Graph> {
        if self.builder.has_explicit_graph() {
            return Err(Error(
                "use either explicit graph contracts/nodes or a typed sequence".into(),
            ));
        }
        self.builder
            .contract::<I, O>()
            .steps(self.prefix)
            .step(self.last)
            .build()
    }
}

/// The same registered agent can be called with typed JSON without exposing a surface.
impl<I: DeserializeOwned, O: DeserializeOwned> TypedStep<I, O> {
    pub fn structured_agent(
        id: impl Into<String>,
        agent: &AgentRegistration<'_>,
        effect: Effect,
    ) -> Self {
        let call = ComponentCall::Agent {
            key: agent.key().to_owned(),
        };
        Self {
            node: Node {
                id: id.into(),
                version: "1".into(),
                input: Input::Root,
                output: Contract::typed::<O>(),
                next: Transition::End,
                reviewer: None,
                effect,
                task: Arc::new(StructuredCall {
                    call,
                    input: Contract::typed::<I>(),
                }),
            },
            signature: PhantomData,
        }
    }
}
struct StructuredCall {
    call: ComponentCall,
    input: Contract,
}
impl GraphTask for StructuredCall {
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (Some(&self.input.name), None)
    }
    fn references(&self) -> Vec<ComponentCall> {
        vec![self.call.clone()]
    }
    fn execute(
        &self,
        input: serde_json::Value,
        host: &dyn StepHost,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        self.input.validate(&input)?;
        let outcome = host.call(
            &self.call,
            serde_json::Value::String(input.to_string()),
            context,
        )?;
        match outcome {
            TaskOutcome::Completed(serde_json::Value::String(text)) => Ok(TaskOutcome::Completed(
                serde_json::from_str(&text)
                    .map_err(|_| Error("expected structured JSON from agent".into()))?,
            )),
            other => Ok(other),
        }
    }
}

/// Opt a trusted deterministic, side-effect-free function into Studio tests.
/// The identical handler executes in the graph and in isolation.
pub struct IsolatedStep(pub agent360_core::IsolatedHandler);
impl GraphTask for IsolatedStep {
    fn isolated_handler(&self) -> Option<agent360_core::IsolatedHandler> {
        Some(self.0)
    }
    fn execute(
        &self,
        input: serde_json::Value,
        _: &dyn StepHost,
        _: &Invocation,
    ) -> Result<TaskOutcome> {
        (self.0)(input).map(TaskOutcome::Completed)
    }
}

/// A pure handler with registered JSON input and output contracts.
pub struct TypedIsolatedStep(pub IsolatedStep, pub Contract, pub Contract);
impl GraphTask for TypedIsolatedStep {
    fn isolated_contracts(&self) -> Option<(&Contract, &Contract)> {
        Some((&self.1, &self.2))
    }
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (Some(&self.1.name), Some(&self.2.name))
    }
    fn isolated_handler(&self) -> Option<agent360_core::IsolatedHandler> {
        self.0.isolated_handler()
    }
    fn execute(
        &self,
        input: serde_json::Value,
        host: &dyn StepHost,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        self.1.validate(&input)?;
        let result = self.0.execute(input, host, context)?;
        if let TaskOutcome::Completed(v) = &result {
            self.2.validate(v)?
        }
        Ok(result)
    }
}
/// An explicit library identity for a task registered in one or more workflows.
pub struct StepDefinition {
    id: String,
    task: Arc<dyn GraphTask>,
}
impl StepDefinition {
    pub fn new(id: impl Into<String>, task: impl GraphTask + 'static) -> Self {
        Self {
            id: id.into(),
            task: Arc::new(task),
        }
    }
}
impl GraphTask for StepDefinition {
    fn binding(&self) -> Option<&agent360_core::composition::BindingContract> {
        self.task.binding()
    }
    fn parameter_limits(&self) -> std::collections::BTreeMap<String, u64> {
        self.task.parameter_limits()
    }
    fn isolated_contracts(&self) -> Option<(&Contract, &Contract)> {
        self.task.isolated_contracts()
    }
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        self.task.boundary_types()
    }
    fn definition_id(&self) -> Option<&str> {
        Some(&self.id)
            .filter(|id| !id.trim().is_empty())
            .map(String::as_str)
    }
    fn references(&self) -> Vec<ComponentCall> {
        self.task.references()
    }
    fn isolated_handler(&self) -> Option<agent360_core::IsolatedHandler> {
        self.task.isolated_handler()
    }
    fn execute(
        &self,
        input: serde_json::Value,
        host: &dyn StepHost,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        self.task.execute(input, host, context)
    }
}
use agent360_application::messaging::{Content, MessagingTask, Mode, Producer, Reply};
impl<I, O> TypedStep<I, O> {
    pub(crate) fn messaging(task: MessagingTask, id: String) -> Self {
        Self {
            node: task.node(id),
            signature: PhantomData,
        }
    }
}
impl TypedStep<Content, Reply> {
    pub fn text(self) -> TypedStep<String, Reply> {
        TypedStep {
            node: self.node,
            signature: PhantomData,
        }
    }
    pub fn producer(self, producer: Producer) -> TypedStep<String, Reply> {
        let mut step = self.text();
        step.configure_message(|task| task.producer = Some(producer));
        step
    }
}
impl<I> TypedStep<I, Reply> {
    fn configure_message(&mut self, f: impl FnOnce(&mut MessagingTask)) {
        if let Some(task) = Arc::get_mut(&mut self.node.task)
            .and_then(|t| (t as &mut dyn std::any::Any).downcast_mut::<MessagingTask>())
        {
            f(task);
        }
    }
    pub fn mode(mut self, mode: Mode) -> Self {
        self.configure_message(|task| task.mode = mode);
        self
    }
}

impl<I, O: DeserializeOwned> TypedStep<I, O> {
    pub(crate) fn bound(id: &str, body: impl GraphTask + 'static, effect: Effect) -> Self {
        Self {
            signature: PhantomData,
            node: Node {
                id: id.into(),
                version: "1".into(),
                input: Input::Root,
                output: Contract::typed::<O>(),
                next: Transition::End,
                effect,
                reviewer: None,
                task: Arc::new(body),
            },
        }
    }
    pub fn into_node(self) -> Node {
        self.node
    }
}
