use crate::{Agent, AgentRegistration, ModelProvider, Result, Tool, ToolDefinition, TypedTool};
use serde::{Serialize, de::DeserializeOwned};
use std::sync::Arc;

impl AgentRegistration<'static> {
    pub fn owned(
        key: impl Into<String>,
        agent: Agent,
        provider: Arc<dyn ModelProvider>,
        tools: Vec<Arc<dyn Tool>>,
    ) -> Self {
        Self::Owned {
            key: key.into(),
            agent,
            provider,
            tools,
        }
    }
}

pub fn named_tool<I, O, F>(
    key: impl Into<String>,
    description: impl Into<String>,
    input_schema: serde_json::Value,
    handler: F,
) -> (String, Arc<dyn Tool>)
where
    I: DeserializeOwned + 'static,
    O: Serialize + 'static,
    F: Fn(I) -> Result<O> + Send + Sync + 'static,
{
    let key = key.into();
    let tool = TypedTool::new(
        ToolDefinition {
            name: key.clone(),
            description: description.into(),
            input_schema,
        },
        handler,
    );
    (key, Arc::new(tool))
}

/// Build a named tool and infer its JSON schemas from the handler's input
/// and successful result types. The handler's errors remain execution errors.
pub fn inferred_tool<I, O, F>(
    key: impl Into<String>,
    description: impl Into<String>,
    handler: F,
) -> (String, Arc<dyn Tool>)
where
    I: DeserializeOwned + schemars::JsonSchema + 'static,
    O: Serialize + schemars::JsonSchema + 'static,
    F: Fn(I) -> Result<O> + Send + Sync + 'static,
{
    let generator = schemars::SchemaGenerator::default();
    let input = generator.into_root_schema_for::<I>().to_value();
    let output = schemars::generate::SchemaSettings::default()
        .with(|settings| settings.contract = schemars::generate::Contract::Serialize)
        .into_generator()
        .into_root_schema_for::<O>()
        .to_value();
    let (key, tool) = named_tool(key, description, input, handler);
    (key, Arc::new(ToolSchema { tool, output }))
}

struct ToolSchema {
    tool: Arc<dyn Tool>,
    output: serde_json::Value,
}

impl Tool for ToolSchema {
    fn invoke_with_context(
        &self,
        arguments: serde_json::Value,
        context: &agent360_core::Invocation,
    ) -> Result<serde_json::Value> {
        self.tool.invoke_with_context(arguments, context)
    }
    fn validate_input(&self, arguments: &serde_json::Value) -> Result<()> {
        self.tool.validate_input(arguments)
    }
    fn definition(&self) -> ToolDefinition {
        self.tool.definition()
    }

    fn output_schema(&self) -> Option<serde_json::Value> {
        Some(self.output.clone())
    }

    fn invoke(&self, arguments: serde_json::Value) -> Result<serde_json::Value> {
        self.tool.invoke(arguments)
    }
}
