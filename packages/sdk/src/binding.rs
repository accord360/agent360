//! One typed target and independent, narrowly scoped uses.
use crate::{
    ComponentCall, Effect, Error, GraphTask, Invocation, JsonSchema, Result, StepHost, TaskOutcome,
    Tool, ToolDefinition, TypedStep, function_authoring::component_metadata,
};
use agent360_core::composition::{BindingContract, RunProject};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{marker::PhantomData, sync::Arc};

type Map = Arc<dyn Fn(Value) -> Result<Value> + Send + Sync>;
/// Maps must be typed Rust functions, not scripts or a model-selected target.
pub struct Callable<I, O> {
    body: Body,
    signature: PhantomData<fn(I) -> O>,
}
#[derive(Clone)]
struct Body {
    target: ComponentCall,
    contract: BindingContract,
    input: Map,
    output: Map,
}
fn bad() -> Error {
    Error("invalid component boundary".into())
}
fn adapter<A: DeserializeOwned + 'static, B: Serialize + 'static>(
    apply: fn(A) -> Result<B>,
) -> Map {
    Arc::new(move |v| {
        let source = serde_json::from_value(v).map_err(|_| bad())?;
        serde_json::to_value(apply(source)?).map_err(|_| bad())
    })
}
impl<I, O> Callable<I, O>
where
    I: JsonSchema + DeserializeOwned + Serialize + 'static,
    O: JsonSchema + DeserializeOwned + Serialize + 'static,
{
    fn new(target: ComponentCall) -> Self {
        let m = component_metadata::<I, O>("", "");
        let contract = BindingContract {
            input: std::any::type_name::<I>().into(),
            output: std::any::type_name::<O>().into(),
            input_schema: m.input_schema,
            output_schema: m.output_schema,
            disabled: Default::default(),
            limit: 32,
        };
        Self {
            body: Body {
                target,
                contract,
                input: adapter::<I, I>(Ok),
                output: adapter::<O, O>(Ok),
            },
            signature: PhantomData,
        }
    }
    pub fn agent(name: &str) -> Self {
        Self::new(ComponentCall::Agent { key: name.into() })
    }
    pub fn workflow(name: &str) -> Self {
        Self::new(ComponentCall::Workflow { key: name.into() })
    }
    pub fn tool(name: &str) -> Self {
        Self::new(ComponentCall::Tool { key: name.into() })
    }
    pub fn function(name: &str) -> Self {
        Self::tool(&format!("function/{name}"))
    }
    pub fn step(name: &str) -> Self {
        Self::tool(&format!("step-definition/{name}"))
    }
    pub fn app(app: &str, operation: &str) -> Self {
        Self::new(ComponentCall::ConnectedApp {
            app: app.into(),
            operation: operation.into(),
        })
    }
    pub fn mcp(server: &str, operation: &str) -> Self {
        Self::new(ComponentCall::Mcp {
            server: server.into(),
            tool: operation.into(),
        })
    }
    pub fn disable_tool(mut self, id: &str) -> Self {
        self.body.contract.disabled.insert(id.into());
        self
    }
    pub fn max_depth(mut self, depth: usize) -> Self {
        self.body.contract.limit = depth;
        self
    }
    pub fn map<A, B>(self, input: fn(A) -> Result<I>, output: fn(O) -> Result<B>) -> Callable<A, B>
    where
        A: DeserializeOwned + Serialize + JsonSchema + 'static,
        B: DeserializeOwned + Serialize + JsonSchema + 'static,
    {
        let mut body = self.body;
        let (before, after) = (body.input, body.output);
        let (to, from) = (adapter(input), adapter(output));
        body.input = Arc::new(move |v| before(to(v)?));
        body.output = Arc::new(move |v| from(after(v)?));
        Callable {
            body,
            signature: PhantomData,
        }
    }
    pub fn as_tool(self, id: &str, description: &str) -> (String, Arc<dyn Tool>) {
        let m = component_metadata::<I, O>(id, description);
        (
            id.into(),
            Arc::new(ToolUse {
                body: self.body,
                metadata: m,
            }),
        )
    }
    pub fn as_step(self, id: &str, effect: Effect) -> TypedStep<I, O> {
        TypedStep::bound(id, self.body, effect)
    }
    pub fn node(self, id: &str, next: crate::Transition, effect: Effect) -> crate::Node {
        let mut node = self.as_step(id, effect).into_node();
        node.input = crate::Input::Previous;
        node.next = next;
        node
    }
}
impl Body {
    fn run(&self, project: RunProject<'_>, input: Value) -> Result<TaskOutcome> {
        let input = (self.input)(input)?;
        let result = project
            .target(&self.target)?
            .invoke_bound(input, &self.contract)?;
        let TaskOutcome::Completed(mut value) = result else {
            return Ok(result);
        };
        if matches!(self.target, ComponentCall::Agent { .. })
            && self.contract.output != std::any::type_name::<String>()
        {
            value = serde_json::from_str(value.as_str().ok_or_else(bad)?).map_err(|_| bad())?;
        }
        (self.output)(value).map(TaskOutcome::Completed)
    }
}
impl GraphTask for Body {
    fn references(&self) -> Vec<ComponentCall> {
        vec![self.target.clone()]
    }
    fn binding(&self) -> Option<&BindingContract> {
        Some(&self.contract)
    }
    fn execute(&self, input: Value, host: &dyn StepHost, ctx: &Invocation) -> Result<TaskOutcome> {
        self.run(
            RunProject::new(host, ctx, std::slice::from_ref(&self.target)),
            input,
        )
    }
}
struct ToolUse {
    body: Body,
    metadata: crate::ComponentMetadata,
}
impl Tool for ToolUse {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: self.metadata.name.clone(),
            description: self.metadata.description.clone(),
            input_schema: self.metadata.input_schema.clone(),
        }
    }
    fn output_schema(&self) -> Option<Value> {
        Some(self.metadata.output_schema.clone())
    }
    fn validate_input(&self, v: &Value) -> Result<()> {
        (self.body.input)(v.clone()).map(drop)
    }
    fn references(&self) -> Vec<ComponentCall> {
        vec![self.body.target.clone()]
    }
    fn binding(&self) -> Option<&BindingContract> {
        Some(&self.body.contract)
    }
    fn invoke(&self, _: Value) -> Result<Value> {
        Err(Error("binding requires an authorized project call".into()))
    }
    fn invoke_scoped(&self, v: Value, _: &Invocation, project: RunProject<'_>) -> Result<Value> {
        match self.body.run(project, v)? {
            TaskOutcome::Completed(value) => Ok(value),
            TaskOutcome::Failed { error, .. } => Err(Error(error)),
            _ => Err(Error("nested call suspended".into())),
        }
    }
}
