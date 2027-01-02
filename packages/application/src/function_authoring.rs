//! Runtime support for function-attached authoring attributes.
use crate::{Agent, AgentRegistration, Effect, Graph, Input, Node, Transition};
use agent360_core::{
    ComponentCall, Contract, Error, ExecutionReport, Executor, GraphTask, Invocation,
    ModelProvider, Result, StepHost, TaskOutcome, Tool, ToolExchange,
};
use schemars::JsonSchema;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, marker::PhantomData, sync::Arc};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ComponentMetadata {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub output_schema: Value,
}

pub fn component_metadata<I: JsonSchema, O: JsonSchema>(
    name: impl Into<String>,
    description: impl Into<String>,
) -> ComponentMetadata {
    ComponentMetadata {
        name: name.into(),
        description: description.into(),
        input_schema: schemars::schema_for!(I).to_value(),
        output_schema: schemars::generate::SchemaSettings::default()
            .with(|settings| settings.contract = schemars::generate::Contract::Serialize)
            .into_generator()
            .into_root_schema_for::<O>()
            .to_value(),
    }
}

/// Execution choices are supplied at registration, never inferred from a handler.
pub struct StepOptions {
    pub version: String,
    pub input: Input,
    pub next: Transition,
    pub effect: Effect,
    pub reviewer: Option<String>,
    pub references: Vec<ComponentCall>,
}

/// The verified invocation and explicitly declared component calls of a step.
pub struct StepContext<'a> {
    pub invocation: &'a Invocation,
    host: &'a dyn StepHost,
    references: &'a [ComponentCall],
}
impl<'a> StepContext<'a> {
    pub fn project(&self) -> agent360_core::composition::RunProject<'_> {
        agent360_core::composition::RunProject::new(self.host, self.invocation, self.references)
    }
    pub fn new(
        host: &'a dyn StepHost,
        invocation: &'a Invocation,
        references: &'a [ComponentCall],
    ) -> Self {
        Self {
            invocation,
            host,
            references,
        }
    }
    /// Invoke one declared synchronous component. Use CallTask for pausable children.
    pub fn call<I: Serialize, O: DeserializeOwned>(&self, index: usize, input: I) -> Result<O> {
        let target = self
            .references
            .get(index)
            .ok_or_else(|| Error("undeclared step component reference".into()))?;
        let input = serde_json::to_value(input).map_err(|e| Error(e.to_string()))?;
        match self.host.call(target, input, self.invocation)? {
            TaskOutcome::Completed(value) => serde_json::from_value(value).map_err(|e| Error(format!("step call output: {e}"))),
            TaskOutcome::Failed { error, .. } => Err(Error(error)),
            TaskOutcome::Awaiting { .. } | TaskOutcome::AwaitingChildren { .. } => Err(Error("typed synchronous step cannot await a child; use CallTask for pausable workflow calls".into())),
        }
    }
}

type StepHandler<I, O> = fn(I, &StepContext<'_>) -> Result<O>;
struct FunctionTask<I, O> {
    handler: StepHandler<I, O>,
    references: Vec<ComponentCall>,
}
impl<I: DeserializeOwned + 'static, O: Serialize + 'static> GraphTask for FunctionTask<I, O> {
    fn boundary_types(&self) -> (Option<&str>, Option<&str>) {
        (
            Some(std::any::type_name::<I>()),
            Some(std::any::type_name::<O>()),
        )
    }
    fn references(&self) -> Vec<ComponentCall> {
        self.references.clone()
    }
    fn execute(
        &self,
        input: Value,
        host: &dyn StepHost,
        invocation: &Invocation,
    ) -> Result<TaskOutcome> {
        let input =
            serde_json::from_value(input).map_err(|e| Error(format!("invalid step input: {e}")))?;
        let context = StepContext::new(host, invocation, &self.references);
        let output = (self.handler)(input, &context)?;
        serde_json::to_value(output)
            .map(TaskOutcome::Completed)
            .map_err(|e| Error(format!("invalid step output: {e}")))
    }
}

pub fn function_step<I, O>(
    metadata: ComponentMetadata,
    handler: StepHandler<I, O>,
    options: StepOptions,
) -> Node
where
    I: DeserializeOwned + 'static,
    O: DeserializeOwned + Serialize + 'static,
{
    Node {
        id: metadata.name,
        version: options.version,
        task: Arc::new(FunctionTask {
            handler,
            references: options.references,
        }),
        input: options.input,
        output: Contract::typed::<O>(),
        next: options.next,
        effect: options.effect,
        reviewer: options.reviewer,
    }
}

/// The annotated workflow function is the graph's executable entry handler.
/// Its successful output type is also the required final graph output contract.
pub struct WorkflowOptions {
    pub version: String,
    pub entry: StepOptions,
    pub nodes: Vec<Node>,
    pub max_steps: usize,
}
pub fn function_workflow<I, O>(
    metadata: ComponentMetadata,
    handler: StepHandler<I, O>,
    options: WorkflowOptions,
) -> Result<(String, Graph)>
where
    I: DeserializeOwned + 'static,
    O: DeserializeOwned + Serialize + 'static,
{
    if !matches!(options.entry.input, Input::Root) {
        return Err(Error("workflow entry input must be Input::Root".into()));
    }
    let key = metadata.name.clone();
    let entry = function_step(metadata, handler, options.entry);
    let mut nodes = BTreeMap::from([(entry.id.clone(), entry)]);
    for node in options.nodes {
        if nodes.contains_key(&node.id) {
            return Err(Error(format!("duplicate workflow node: {}", node.id)));
        }
        nodes.insert(node.id.clone(), node);
    }
    let graph = Graph {
        id: key.clone(),
        version: options.version,
        start: key.clone(),
        nodes,
        input: Contract::typed::<I>(),
        output: Contract::typed::<O>(),
        max_steps: options.max_steps,
    };
    graph.validate()?;
    Ok((key, graph))
}

pub struct AgentOptions {
    pub instructions: String,
    pub model: String,
    pub provider: Arc<dyn ModelProvider>,
    pub tools: Vec<Arc<dyn Tool>>,
    pub max_model_calls: usize,
    pub model_options: agent360_core::GenerationOptions,
    pub policy: crate::AgentPolicy,
}

/// A handler can prepare input and validate output around the owned model/tool loop.
/// Every loop call retains its tool exchanges and the invocation's trace context.
pub struct AgentContext<'a> {
    pub invocation: &'a Invocation,
    agent: &'a Agent,
    options: &'a AgentOptions,
    tools: RefCell<Vec<ToolExchange>>,
    nested: std::cell::Cell<usize>,
    host: Option<&'a dyn StepHost>,
}
impl AgentContext<'_> {
    pub fn request<T: DeserializeOwned + 'static>(
        &self,
        text: String,
    ) -> Result<crate::AgentRequest<T>> {
        crate::verified::request(&self.agent.name, self.invocation, text)
    }
    pub fn project(&self) -> AgentProject<'_> {
        AgentProject(self)
    }
    pub fn new<'a>(
        agent: &'a Agent,
        options: &'a AgentOptions,
        invocation: &'a Invocation,
    ) -> AgentContext<'a> {
        AgentContext {
            agent,
            options,
            invocation,
            tools: RefCell::new(Vec::new()),
            nested: Default::default(),
            host: None,
        }
    }

    pub fn complete(&self, input: &str) -> Result<String> {
        let tools: Vec<&dyn Tool> = self.options.tools.iter().map(AsRef::as_ref).collect();
        let report = crate::model_loop::execute_report_in(
            self.agent,
            self.options.provider.as_ref(),
            &tools,
            input,
            self.invocation,
            self.host,
        );
        self.tools.borrow_mut().extend(report.tools);
        report.result
    }
}
type AgentHandler<I, O> = dyn Fn(I, &AgentContext<'_>) -> Result<O> + Send + Sync;
struct FunctionAgent<I, O> {
    agent: Agent,
    options: AgentOptions,
    handler: Box<AgentHandler<I, O>>,
    marker: PhantomData<fn(I) -> O>,
}
impl<I: DeserializeOwned, O: Serialize> Executor for FunctionAgent<I, O> {
    fn tool_contracts(&self) -> Vec<(agent360_core::ToolDefinition, Option<serde_json::Value>)> {
        self.options
            .tools
            .iter()
            .map(|tool| (tool.definition(), tool.output_schema()))
            .collect()
    }
    fn tool_definitions(&self) -> Vec<agent360_core::ToolDefinition> {
        self.options.tools.iter().map(|t| t.definition()).collect()
    }
    fn execute(&self, input: &str) -> Result<String> {
        self.execute_report(input, &Invocation::default()).result
    }
    fn execute_with_context(&self, input: &str, invocation: &Invocation) -> Result<String> {
        self.execute_report(input, invocation).result
    }
    fn execute_report(&self, input: &str, invocation: &Invocation) -> ExecutionReport {
        self.execute_in(input, invocation, None)
    }
    fn execute_in(
        &self,
        input: &str,
        invocation: &Invocation,
        host: Option<&dyn StepHost>,
    ) -> ExecutionReport {
        let context = AgentContext {
            invocation,
            agent: &self.agent,
            options: &self.options,
            tools: RefCell::new(vec![]),
            nested: Default::default(),
            host,
        };
        let result = (|| {
            let input = serde_json::from_value(Value::String(input.into()))
                .or_else(|_| serde_json::from_str(input))
                .map_err(|e| Error(format!("invalid agent input: {e}")))?;
            let output = serde_json::to_value((self.handler)(input, &context)?)
                .map_err(|e| Error(format!("invalid agent output: {e}")))?;
            Ok(match output {
                Value::String(text) => text,
                other => other.to_string(),
            })
        })();
        ExecutionReport {
            result,
            tools: context.tools.into_inner(),
        }
    }
}
pub fn function_agent<I, O>(
    metadata: ComponentMetadata,
    options: AgentOptions,
    handler: impl Fn(I, &AgentContext<'_>) -> Result<O> + Send + Sync + 'static,
) -> AgentRegistration<'static>
where
    I: DeserializeOwned + 'static,
    O: Serialize + 'static,
{
    let mut agent = Agent::new(&metadata.name, &options.instructions, &options.model)
        .with_description(metadata.description);
    agent.max_model_calls = options.max_model_calls;
    agent.model_options = Box::new(options.model_options.clone());
    agent.policy = options.policy.clone();
    AgentRegistration::Handler {
        key: metadata.name,
        agent: agent.clone(),
        executor: Box::new(FunctionAgent {
            agent,
            options,
            handler: Box::new(handler),
            marker: PhantomData,
        }),
    }
}

/// A handler can only resolve approved placements of this agent. It cannot
/// request another caller, install a tool or obtain the underlying host.
pub struct AgentProject<'a>(&'a AgentContext<'a>);
pub struct AgentUse<'a>(&'a AgentContext<'a>, String);
impl<'a> AgentProject<'a> {
    fn select(&self, accept: impl Fn(&dyn Tool) -> bool) -> Result<AgentUse<'a>> {
        let ctx = self.0;
        let tools = ctx
            .options
            .tools
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>();
        let allowed = crate::ToolRegistry::new(ctx.agent, &tools, ctx.invocation)?.definitions();
        let mut matches = tools
            .into_iter()
            .filter(|t| allowed.iter().any(|d| d.name == t.definition().name) && accept(*t));
        let unavailable = || Error("component unavailable or ambiguous".into());
        let tool = matches.next().ok_or_else(unavailable)?;
        if matches.next().is_some() {
            return Err(unavailable());
        }
        Ok(AgentUse(ctx, tool.definition().name))
    }
    pub fn tool(&self, name: &str) -> Result<AgentUse<'a>> {
        self.select(|t| t.definition().name == name)
    }
    pub fn workflow(&self, name: &str) -> Result<AgentUse<'a>> {
        self.select(|t| matches!(&t.references()[..],[ComponentCall::Workflow{key}] if key==name))
    }
    pub fn agent(&self, name: &str) -> Result<AgentUse<'a>> {
        self.select(|t| matches!(&t.references()[..],[ComponentCall::Agent{key}] if key==name))
    }
    pub fn operation(&self, id: &str, name: &str) -> Result<AgentUse<'a>> {
        self.select(|t|matches!(&t.references()[..],[ComponentCall::Mcp{server,tool}] if server==id&&tool==name))
    }
}
impl AgentUse<'_> {
    pub fn call<I: Serialize, O: DeserializeOwned>(&self, input: I) -> Result<O> {
        let ctx = self.0;
        let tools = ctx
            .options
            .tools
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>();
        let mut registry = crate::ToolRegistry::new(ctx.agent, &tools, ctx.invocation)?;
        let count = ctx.tools.borrow().len();
        if count
            >= ctx
                .agent
                .policy
                .execution
                .limits
                .max_tool_calls
                .unwrap_or(32)
                .min(32)
        {
            return Err(Error("tool budget exceeded".into()));
        }
        let request = crate::ToolCall {
            id: format!("handler-{count}"),
            name: self.1.clone(),
            arguments: serde_json::to_value(input)
                .map_err(|_| Error("invalid handler input".into()))?,
        };
        let call = registry
            .authorize_batch(vec![request.clone()])?
            .pop()
            .ok_or_else(|| Error("missing handler use".into()))?;
        let limits = ctx.agent.policy.execution.limits;
        let total = count + 1 + ctx.nested.get() + call.nested_calls();
        if total
            > limits
                .max_tool_calls
                .unwrap_or(32)
                .min(32)
                .min(limits.max_calls.unwrap_or(32))
        {
            return Err(Error("tool budget exceeded".into()));
        }
        ctx.nested.set(ctx.nested.get() + call.nested_calls());
        let receipt = crate::ToolRegistry::invoke_in(call, ctx.host)?;
        ctx.tools.borrow_mut().push(ToolExchange {
            span_id: None,
            call_id: request.id,
            tool: self.1.clone(),
            arguments: receipt.request.call.arguments,
            result: receipt.result.as_ref().ok().cloned(),
            error: receipt.result.as_ref().err().map(ToString::to_string),
        });
        serde_json::from_value(receipt.result?).map_err(|_| Error("invalid handler result".into()))
    }
}
