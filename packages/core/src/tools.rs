//! Typed tool adapter shared by all executors.
use crate::{Error, Result, Tool, ToolDefinition};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::marker::PhantomData;

/// Converts model JSON to a typed input before calling application code.
/// The supplied schema describes the input; it is not a JSON Schema validator.
/// Use serde restrictions (e.g. deny_unknown_fields) for strict typed input.
pub struct TypedTool<I, O, F> {
    definition: ToolDefinition,
    execute: F,
    marker: PhantomData<fn(I) -> O>,
}
impl<I, O, F> TypedTool<I, O, F>
where
    I: DeserializeOwned,
    O: Serialize,
    F: Fn(I) -> Result<O> + Send + Sync,
{
    pub fn new(definition: ToolDefinition, execute: F) -> Self {
        Self {
            definition,
            execute,
            marker: PhantomData,
        }
    }
}
impl<I, O, F> Tool for TypedTool<I, O, F>
where
    I: DeserializeOwned,
    O: Serialize,
    F: Fn(I) -> Result<O> + Send + Sync,
{
    fn definition(&self) -> ToolDefinition {
        self.definition.clone()
    }
    fn validate_input(&self, arguments: &Value) -> Result<()> {
        serde_json::from_value::<I>(arguments.clone())
            .map(|_| ())
            .map_err(|e| Error(format!("invalid tool input: {e}")))
    }
    fn invoke(&self, arguments: Value) -> Result<Value> {
        let input = serde_json::from_value(arguments)
            .map_err(|e| Error(format!("invalid tool input: {e}")))?;
        serde_json::to_value((self.execute)(input)?)
            .map_err(|e| Error(format!("invalid tool output: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
    }
    #[test]
    fn malformed_input_is_rejected_before_execution() {
        let tool = TypedTool::new(
            ToolDefinition {
                name: "echo".into(),
                description: "Echo".into(),
                input_schema: serde_json::json!({}),
            },
            |input: Input| Ok(input.text),
        );
        assert!(tool.invoke(serde_json::json!({"text": 42})).is_err());
        assert!(
            tool.invoke(serde_json::json!({"text": "ok", "extra": true}))
                .is_err()
        );
        assert_eq!(
            tool.invoke(serde_json::json!({"text": "ok"})).unwrap(),
            "ok"
        );
    }
}
