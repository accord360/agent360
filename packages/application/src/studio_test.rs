//! Explicit development test targets. No chat transport, scheduling or delivery.
use crate::{Application, Effect};
use agent360_core::{
    ContentBlock, Error, Invocation, Message, ModelRequest, Result, Role, RunStore,
};
use serde_json::{Value, json};

fn denied() -> Error {
    Error("component test failed".into())
}
impl<S: RunStore> Application<'_, S> {
    pub fn studio_test_input(&self, key: &str) -> Option<&Value> {
        let sample = self.settings.studio_tests.get(key)?;
        let (kind, id) = key.split_once('/')?;
        let supported = match kind {
            "workflow" => self.workflow(id).ok()?.nodes.values().all(|n| {
                n.effect == Effect::Pure && n.reviewer.is_none() && n.task.references().is_empty()
            }),
            "tool" => self.tools.get(id).is_some_and(|t| {
                !t.requires_approval() && t.minimum_effect().is_none_or(|e| e == Effect::Pure)
            }),
            "agent" => matches!(self.policy(id)?.strategy, crate::AgentStrategy::DefaultLoop),
            "model" => self
                .providers
                .contains_key(self.settings.studio_model_providers.get(id)?),
            _ => false,
        };
        supported.then_some(sample)
    }
    pub fn studio_test(&self, key: &str, input: Value, base: i64) -> Result<Value> {
        self.run_studio_test(key, input, base, &mut None)
    }

    /// Keep failures inspectable without returning raw execution errors.
    pub fn studio_test_report(&self, key: &str, input: Value, base: i64) -> Result<Value> {
        let mut flow = None;
        let mut report = match self.run_studio_test(key, input, base, &mut flow) {
            Ok(output) => json!({"output":output,"flow":flow}),
            Err(_) if flow.is_some() => json!({"failed":true,"flow":flow}),
            Err(error) => return Err(error),
        };
        // Agent invocation passed the generation check and used the pinned context.
        if key.starts_with("agent/") {
            report["tested_generation"] = json!(base);
        }
        Ok(report)
    }

    fn run_studio_test(
        &self,
        key: &str,
        input: Value,
        base: i64,
        flow: &mut Option<Value>,
    ) -> Result<Value> {
        self.studio_test_input(key).ok_or_else(denied)?;
        let snapshot = self.snapshot(None)?;
        if snapshot.generation != base || snapshot.release != self.settings.release {
            return Err(Error("catalog generation conflict".into()));
        }
        let (kind, id) = key.split_once('/').ok_or_else(denied)?;
        let context = Invocation {
            config_generation: Some(base),
            agent_loops: (kind == "agent").then(Default::default),
            ..Invocation::default()
        };
        match kind {
            "workflow" => {
                let run = self.execute_workflow(id, input, context)?;
                *flow = Some(run.execution_flow());
                run.output.ok_or_else(denied)
            }
            "tool" => {
                let tool = &self.tools[id];
                tool.validate_input(&input)?;
                let mut context = context;
                self.prepare_control("", &mut context)?;
                let calls = tool.references();
                tool.invoke_scoped(
                    input,
                    &context,
                    agent360_core::composition::RunProject::new(self, &context, &calls),
                )
            }
            "agent" => {
                let config = &snapshot.components[key].config;
                let text = if config["input_schema"].is_null() {
                    input
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(denied)?
                        .to_owned()
                } else {
                    input.to_string()
                };
                let answer = self.invoke_with_context(id, &text, &context);
                let loops = context.take_agent_loops();
                if !loops.is_empty() {
                    *flow = Some(json!({"loops":loops,"visits":[]}));
                }
                let answer = answer?;
                if config["output_schema"].is_null() {
                    Ok(Value::String(answer))
                } else {
                    serde_json::from_str(&answer).map_err(|_| denied())
                }
            }
            "model" => {
                let model = snapshot.components[key].config["model"]
                    .as_str()
                    .ok_or_else(denied)?;
                let provider = &self.providers[&self.settings.studio_model_providers[id]];
                let text = input
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(denied)?;
                self.validate_test_model(id, model)?;
                let choice = self.resolve_profile(id, model)?;
                self.validate_agent_profile(&snapshot.components, id)?;
                let mut request = ModelRequest::new(
                    choice.as_ref().map_or(model, |c| c.model.as_str()),
                    vec![Message::text(Role::User, text)],
                );
                if let Some(c) = choice {
                    request.options = c.options;
                }
                request.options.max_output_tokens.get_or_insert(1024);
                let response = provider.complete_checked(&request).map_err(|_| denied())?;
                let text = response
                    .content
                    .into_iter()
                    .filter_map(|block| {
                        if let ContentBlock::Text { text } = block {
                            Some(text)
                        } else {
                            None
                        }
                    })
                    .collect::<String>();
                if text.is_empty() {
                    return Err(denied());
                }
                Ok(Value::String(text))
            }
            _ => Err(denied()),
        }
    }
}
