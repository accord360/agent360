use super::*;
use agent360_core::{Message, ModelRequest, Role};
use std::time::Instant;

impl Branch {
    fn stage(&mut self, start: Instant, stage: &str) {
        self.events
            .push(json!({"stage":stage,"ms":start.elapsed().as_millis()}))
    }
}
impl<S: RunStore> Application<'_, S> {
    /// One bounded request. The model gets no invokable tools, callbacks or live history.
    pub fn test_branch(
        &self,
        plan: &Plan,
        turn: &Turn,
        mut branch: Branch,
        mut emit: impl FnMut(&Branch, Option<&str>) -> Result<()>,
    ) -> Result<Branch> {
        let start = Instant::now();
        let mut messages = vec![Message::text(Role::System, &branch.settings.instructions)];
        for (user, reply) in &turn.prefix {
            messages.push(Message::text(Role::User, user));
            messages.push(Message::text(Role::Assistant, reply));
        }
        messages.push(Message::text(Role::User, &turn.request.text));
        let key = plan.identity["agent"].as_str().ok_or_else(invalid)?;
        self.validate_test(key, plan, &turn.request)?;
        let expected = match branch.side.as_str() {
            "Published" if turn.request.mode != Mode::Draft => &plan.settings,
            "Draft" if turn.request.mode != Mode::Published => {
                turn.request.draft.as_ref().ok_or_else(invalid)?
            }
            _ => return Err(invalid()),
        };
        if expected != &branch.settings {
            return Err(invalid());
        }
        let choice = self.resolve_profile(key, &branch.settings.model)?;
        let mut request = ModelRequest::new(
            choice
                .as_ref()
                .map_or(branch.settings.model.as_str(), |c| c.model.as_str()),
            messages,
        );
        if let Some(c) = choice {
            request.options = c.options;
        }
        request.options.max_output_tokens.get_or_insert(1024);
        request.control = Some(agent360_core::ExecutionControl::new(Some(
            (turn.started + DEADLINE) * 1000,
        )));
        branch.spans.push(
            json!({"name":"Assemble context","start":0,"duration":start.elapsed().as_micros()}),
        );
        let model_at = start.elapsed().as_micros();
        let answer = if turn.request.external {
            let provider = self
                .providers
                .get(plan.provider.as_deref().ok_or_else(invalid)?)
                .ok_or_else(invalid)?;
            let streaming = plan.output.is_null()
                && provider.streaming().is_some()
                && provider
                    .capabilities(&request.model)
                    .require(&[agent360_core::ModelOperation::Streaming])
                    .is_ok();
            branch.stage(
                start,
                if streaming {
                    "External model · streaming"
                } else {
                    "External model · buffered"
                },
            );
            emit(&branch, None)?;
            let response = if streaming {
                let mut bytes = 0;
                let mut interrupted = false;
                let mut buffer = String::new();
                let mut flushed = Instant::now();
                let response =
                    agent360_core::stream_checked(provider.as_ref(), &request, |delta| {
                        if let agent360_core::ModelDelta::Text(text) = delta {
                            bytes += text.len();
                            buffer.push_str(text);
                            if bytes > 16384
                                || (flushed.elapsed().as_millis() >= 75
                                    && emit(&branch, Some(&buffer)).is_err())
                            {
                                interrupted = true;
                                if let Some(control) = &request.control {
                                    control.cancel()
                                }
                            }
                            if flushed.elapsed().as_millis() >= 75 {
                                flushed = Instant::now();
                                buffer.clear()
                            }
                        }
                    });
                if interrupted {
                    return Err(invalid());
                }
                response
            } else {
                provider.complete_checked(&request)
            }
            .map_err(|_| Error("Model request failed".into()))?;
            branch.usage = response.usage.as_ref().map(|u| json!(u));
            if response
                .content
                .iter()
                .any(|b| matches!(b, agent360_core::ContentBlock::ToolCall { .. }))
            {
                return Err(Error("Unapproved tool request blocked".into()));
            }
            response.final_text().map_err(|_| invalid())?
        } else {
            branch.stage(start, "Offline fixture");
            emit(&branch, None)?;
            let fixture_at = start.elapsed().as_micros();
            let parts = fixture(&request, plan, &mut branch)?;
            if !branch.tools.is_empty() {
                branch.spans.push(json!({"name":"Validate mock tool","start":fixture_at,"duration":start.elapsed().as_micros()-fixture_at}));
                branch.stage(start, "Mock result");
            }
            let mut text = String::new();
            for part in parts {
                if plan.output.is_null() {
                    emit(&branch, Some(&part))?;
                }
                text.push_str(&part)
            }
            text
        };
        let validation_at = start.elapsed().as_micros();
        branch.spans.push(json!({"name":if turn.request.external{"Provider request"}else{"Offline fixture"},"start":model_at,"duration":validation_at-model_at}));
        if answer.len() > 16384 {
            return Err(invalid());
        }
        crate::agent_schema::validate("output", &plan.output, &answer)?;
        branch.spans.push(json!({"name":"Validate response","start":validation_at,"duration":start.elapsed().as_micros()-validation_at}));
        branch.answer = Some(answer);
        branch.status = "completed".into();
        branch.stage(start, "Completed");
        branch.ms = Some(start.elapsed().as_millis() as u64);
        Ok(branch)
    }
}

// An explicitly scripted diagnostic, independent of production pricing and handlers.
fn fixture(request: &ModelRequest, plan: &Plan, b: &mut Branch) -> Result<Vec<String>> {
    let input = request.messages.last().ok_or_else(invalid)?.text_content();
    let prompt = request.messages[0].text_content();
    if let Some(script) = &plan.scenario {
        if input.trim() == script.first {
            if !plan.tools.contains(&script.tool) {
                return Err(Error("No approved tool fixture".into()));
            }
            let schema = plan.tool_input.as_ref().ok_or_else(invalid)?;
            if !jsonschema::validator_for(schema)
                .map_err(|_| invalid())?
                .is_valid(&script.arguments)
            {
                return Err(invalid());
            }
            b.tools.push(format!("{} · mocked", script.tool));
            b.after = script.result.clone();
            return Ok(vec![script.initial.clone()]);
        }
        if input.trim() == script.follow_up && b.before == script.result {
            if prompt
                .to_lowercase()
                .contains(&script.instruction.to_lowercase())
            {
                return Ok(vec![script.correction.clone()]);
            }
            b.reason = Some("Scripted regression · previous result available but ignored".into());
            return Ok(vec![script.regression.clone()]);
        }
    }
    Ok(vec![
        "Offline instruction probe · ".into(),
        prompt.chars().take(360).collect(),
        "\n\nReceived · ".into(),
        input,
    ])
}
