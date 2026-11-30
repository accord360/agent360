//! Conservative, explicitly tested model profiles; not a live model catalog.
use crate::common::error;
use agent360_core::*;
use serde_json::{Value, json};

pub(crate) fn capabilities(provider: &str, model: &str) -> ReasoningCapabilities {
    use ReasoningEffort as E;
    use ThinkingLevel as L;
    let mut c = ReasoningCapabilities::default();
    match provider {
        "openai" => {
            c.efforts = match model {
                "o3" | "o3-mini" | "o4-mini" => vec![E::Low, E::Medium, E::High],
                "gpt-5" | "gpt-5-mini" | "gpt-5-nano" => {
                    vec![E::Minimal, E::Low, E::Medium, E::High]
                }
                "gpt-5.1" => vec![E::None, E::Low, E::Medium, E::High],
                "gpt-5.2" | "gpt-5.4" | "gpt-5.5" => {
                    vec![E::None, E::Low, E::Medium, E::High, E::Xhigh]
                }
                _ => vec![],
            };
        }
        "anthropic" => match model {
            "claude-opus-4-5" | "claude-opus-4-5-20251101" => {
                c.efforts = vec![E::Low, E::Medium, E::High];
                c.disabled = true;
                c.budget_range = Some((1024, 128000));
            }
            "claude-sonnet-4-5"
            | "claude-sonnet-4-5-20250929"
            | "claude-haiku-4-5"
            | "claude-haiku-4-5-20251001" => {
                c.disabled = true;
                c.budget_range = Some((1024, 64000));
            }
            "claude-opus-4-6" => {
                c.efforts = vec![E::Low, E::Medium, E::High, E::Max];
                c.adaptive = true;
                c.disabled = true;
                c.budget_range = Some((1024, 128000));
            }
            "claude-sonnet-4-6" => {
                c.efforts = vec![E::Low, E::Medium, E::High];
                c.adaptive = true;
                c.disabled = true;
                c.budget_range = Some((1024, 64000));
            }
            "claude-opus-5-5" | "claude-sonnet-5-5" => {
                c.efforts = vec![E::Low, E::Medium, E::High, E::Xhigh, E::Max];
                c.adaptive = true;
            }
            "claude-haiku-5-5" => {
                c.efforts = vec![E::Low, E::Medium, E::High, E::Xhigh, E::Max];
                c.adaptive = true;
                c.disabled = true;
            }
            _ => (),
        },
        "gemini" => match model {
            "gemini-3-pro-preview" => c.levels = vec![L::Low, L::High],
            "gemini-3.1-pro-preview"
            | "gemini-3.8-flash"
            | "gemini-4-carbon"
            | "gemini-4-argon" => c.levels = vec![L::Low, L::Medium, L::High],
            "gemini-3-flash-preview"
            | "gemini-3.1-flash-lite"
            | "gemini-3.5-flash-lite"
            | "gemini-3.6-flash" => c.levels = vec![L::Minimal, L::Low, L::Medium, L::High],
            "gemini-4-neon" | "gemini-4-hydrogen" => {
                c.levels = vec![L::Low, L::Medium, L::High, L::Xhigh]
            }
            "gemini-2.5-pro" => {
                c.adaptive = true;
                c.budget_range = Some((128, 32768));
            }
            "gemini-2.5-flash" => {
                c.adaptive = true;
                c.disabled = true;
                c.budget_range = Some((1, 24576));
            }
            "gemini-2.5-flash-lite" => {
                c.adaptive = true;
                c.disabled = true;
                c.budget_range = Some((512, 24576));
            }
            _ => (),
        },
        _ => (),
    }
    c
}

pub(crate) fn apply(provider: &str, request: &ModelRequest, body: &mut Value) -> ModelResult<()> {
    let o = &request.options;
    let c = capabilities(provider, &request.model);
    let unsupported = || error(provider, ProviderErrorKind::UnsupportedFeature);
    let invalid = || error(provider, ProviderErrorKind::InvalidRequest);
    if let Some(e) = o.reasoning_effort {
        if !c.efforts.contains(&e) {
            return Err(unsupported()
                .with_parameter("reasoning_effort")
                .with_detail("Effort is unsupported for this model profile"));
        }
        match provider {
            "openai" => body["reasoning_effort"] = json!(e),
            "anthropic" => body["output_config"] = json!({"effort":e}),
            _ => {
                return Err(unsupported()
                    .with_parameter("thinking")
                    .with_detail("Thinking mode or level is unsupported for this model profile"));
            }
        }
    }
    if let Some(thinking) = o.thinking {
        let mapped = match thinking {
            Thinking::Disabled if c.disabled => {
                if provider == "gemini" {
                    json!({"thinkingBudget":0})
                } else {
                    json!({"type":"disabled"})
                }
            }
            Thinking::Adaptive if c.adaptive => {
                if provider == "gemini" {
                    json!({"thinkingBudget":-1})
                } else {
                    json!({"type":"adaptive","display":"omitted"})
                }
            }
            Thinking::Level(l) if c.levels.contains(&l) => {
                json!({"thinkingLevel":match l { ThinkingLevel::Minimal=>"MINIMAL", ThinkingLevel::Low=>"LOW", ThinkingLevel::Medium=>"MEDIUM", ThinkingLevel::High=>"HIGH", ThinkingLevel::Xhigh=>"XHIGH" }})
            }
            Thinking::Budget(n) => {
                let (min, max) = c.budget_range.ok_or_else(|| {
                    unsupported()
                        .with_parameter("thinking")
                        .with_detail("Thinking mode or level is unsupported for this model profile")
                })?;
                if n < min || n > max {
                    return Err(invalid().with_parameter("thinking.budget").with_detail("Budget must fit the model range and remain below the Anthropic output limit"));
                }
                if provider == "anthropic" {
                    if n >= o.max_output_tokens.unwrap_or(4096) {
                        return Err(invalid().with_parameter("thinking.budget").with_detail("Budget must fit the model range and remain below the Anthropic output limit"));
                    }
                    json!({"type":"enabled","budget_tokens":n,"display":"omitted"})
                } else {
                    json!({"thinkingBudget":n})
                }
            }
            _ => {
                return Err(unsupported()
                    .with_parameter("thinking")
                    .with_detail("Thinking mode or level is unsupported for this model profile"));
            }
        };
        if provider == "gemini" {
            body["generationConfig"]["thinkingConfig"] = mapped;
        } else {
            body["thinking"] = mapped;
        }
    }
    // Never silently remove sampling controls incompatible with reasoning.
    let openai_reasoning = provider == "openai"
        && (!c.efforts.is_empty())
        && o.reasoning_effort != Some(ReasoningEffort::None);
    if openai_reasoning
        && (o.temperature.is_some() || o.top_p.is_some() || !o.stop_sequences.is_empty())
    {
        return Err(unsupported().with_parameter("inference_options").with_detail("Sampling, tool choice or thinking settings are incompatible with this model and API"));
    }
    if provider == "anthropic" {
        let thinking_on = matches!(o.thinking, Some(Thinking::Adaptive | Thinking::Budget(_)))
            || (request.model.ends_with("5-5") && o.thinking != Some(Thinking::Disabled));
        if thinking_on
            && (o.temperature.is_some()
                || o.top_p.is_some()
                || matches!(o.tool_choice, ToolChoice::Required | ToolChoice::Named(_)))
        {
            return Err(unsupported().with_parameter("inference_options").with_detail("Sampling, tool choice or thinking settings are incompatible with this model and API"));
        }
        if o.thinking == Some(Thinking::Disabled)
            && matches!(
                o.reasoning_effort,
                Some(ReasoningEffort::Xhigh | ReasoningEffort::Max)
            )
        {
            return Err(unsupported().with_parameter("inference_options").with_detail("Sampling, tool choice or thinking settings are incompatible with this model and API"));
        }
        if o.temperature.is_some() && o.top_p.is_some() {
            return Err(unsupported().with_parameter("inference_options").with_detail("Sampling, tool choice or thinking settings are incompatible with this model and API"));
        }
    }
    if provider == "openai"
        && !request.tools.is_empty()
        && (request.model.starts_with("gpt-6") || request.model.starts_with("gpt-5.6"))
    {
        return Err(unsupported().with_parameter("inference_options").with_detail("Sampling, tool choice or thinking settings are incompatible with this model and API"));
    }
    Ok(())
}
