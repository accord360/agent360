//! A small, bounded JavaScript subset. No eval, imports, ambient globals or loops.
//! The persisted model plan and each checked call receipt form the continuation.
use crate::{Error, ProjectSource, Result, Tool, ToolDefinition, authoring::AgentTool};
use agent360_core::ToolProgram;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

pub struct CodeMode {
    name: String,
    tools: Vec<String>,
    limit: usize,
}
fn invalid() -> Error {
    Error("invalid or disallowed tool program".into())
}
fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
impl CodeMode {
    pub fn new(
        name: &str,
        tools: impl IntoIterator<Item = impl Into<String>>,
        limit: usize,
    ) -> Result<Self> {
        let tools: Vec<_> = tools.into_iter().map(Into::into).collect();
        if !identifier(name)
            || tools.is_empty()
            || tools.len() > 32
            || !(1..=16).contains(&limit)
            || tools.iter().any(|t| !identifier(t) || t == name)
        {
            return Err(invalid());
        }
        Ok(Self {
            name: name.into(),
            tools,
            limit,
        })
    }
    /// Prepare a typed program through the agent's authorized sandbox.
    pub fn typescript(
        &self,
        sandbox: &crate::AgentSandbox<'_>,
        operation: &str,
        source: &str,
    ) -> Result<Value> {
        let mut call = crate::mounted::Call::new(operation, "typescript-v1");
        call.stdin = source.as_bytes().to_vec();
        let output = sandbox.execute_command(call)?;
        if output.exit != 0 {
            return Err(invalid());
        }
        let input = json!({"code":String::from_utf8(output.stdout).map_err(|_|invalid())?});
        self.parse(&input)?;
        Ok(input)
    }
    pub fn registration(self) -> (String, Arc<dyn Tool>) {
        (self.name.clone(), Arc::new(self))
    }
    pub fn attachment(self, source: ProjectSource) -> AgentTool {
        AgentTool::new("agent360_sdk::CodeMode", source, self.registration())
    }
    fn parse(&self, input: &Value) -> Result<ToolProgram> {
        let mut src = input
            .get("code")
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 16384)
            .ok_or_else(invalid)?
            .trim();
        let mut locals = BTreeMap::new();
        let mut calls = Vec::new();
        let mut conditions = Vec::new();
        while let Some(statement) = src.strip_prefix("const ") {
            let (var, expr) = statement.split_once('=').ok_or_else(invalid)?;
            let var = var.trim();
            if calls.len() >= self.limit
                || !identifier(var)
                || locals.insert(var, calls.len()).is_some()
            {
                return Err(invalid());
            }
            let expr = expr.trim_start();
            let (condition, expr) = if expr.starts_with("await tools.") {
                (None, expr)
            } else {
                let (check, call) = expr.split_once('?').ok_or_else(invalid)?;
                let mut parts = check.trim().split('.');
                let source = *locals
                    .get(parts.next().ok_or_else(invalid)?)
                    .ok_or_else(invalid)?;
                let field = parts.next();
                if source >= calls.len()
                    || field.is_some_and(|key| !identifier(key))
                    || parts.next().is_some()
                {
                    return Err(invalid());
                }
                (Some((source, field.map(str::to_owned))), call.trim_start())
            };
            let (name, args) = expr
                .trim_start()
                .strip_prefix("await tools.")
                .and_then(|s| s.split_once('('))
                .ok_or_else(invalid)?;
            if !self.tools.iter().any(|s| s == name) {
                return Err(invalid());
            }
            let mut values = serde_json::Deserializer::from_str(args).into_iter::<Value>();
            let value = values
                .next()
                .and_then(|v| v.ok())
                .filter(Value::is_object)
                .ok_or_else(invalid)?;
            src = args[values.byte_offset()..]
                .trim_start()
                .strip_prefix(')')
                .and_then(|s| {
                    if condition.is_some() {
                        s.trim_start()
                            .strip_prefix(':')?
                            .trim_start()
                            .strip_prefix("null")
                    } else {
                        Some(s)
                    }
                })
                .and_then(|s| s.trim_start().strip_prefix(';'))
                .ok_or_else(invalid)?
                .trim_start();
            conditions.push(condition);
            calls.push((name.into(), value));
        }
        let result = src
            .strip_prefix("return ")
            .ok_or_else(invalid)?
            .trim_end_matches(';')
            .trim();
        let names = result
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .ok_or_else(invalid)?;
        let returns = names
            .split(',')
            .map(|s| locals.get(s.trim()).copied().ok_or_else(invalid))
            .collect::<Result<Vec<_>>>()?;
        if returns.len() > 16 {
            return Err(invalid());
        }
        Ok(ToolProgram {
            version: "agent360-js/2".into(),
            conditions,
            calls,
            returns,
        })
    }
}
impl Tool for CodeMode {
    fn program_tools(&self) -> Option<&[String]> {
        Some(&self.tools)
    }
    fn program(&self, input: &Value) -> Result<Option<ToolProgram>> {
        self.parse(input).map(Some)
    }
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: self.name.clone(),
            description: format!(
                "Use up to {} calls to {}. Only const a = await tools.NAME(JSON_OBJECT); followed by return [a]; is supported. Return variables in an array.",
                self.limit,
                self.tools.join(", ")
            ),
            input_schema: json!({"type":"object","properties":{"code":{"type":"string","maxLength":16384}},"required":["code"],"additionalProperties":false}),
        }
    }
    fn output_schema(&self) -> Option<Value> {
        Some(json!({"type":"array","maxItems":16}))
    }
    fn validate_input(&self, input: &Value) -> Result<()> {
        self.parse(input).map(|_| ())
    }
    fn invoke(&self, _: Value) -> Result<Value> {
        Err(Error("code mode requires an agent registry".into()))
    }
}
