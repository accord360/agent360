//! One local, side-effect-free resolution for selection, inspection and dispatch.
use crate::Application;
use agent360_core::{
    Error, EvidenceScope, GenerationOptions, ModelNeeds, ModelOperation, ModelProvider,
    ModelSupport, Result, RunStore, Thinking, ToolChoice, catalog::git::digest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone)]
pub struct ProfileBinding {
    pub binding: String,
    pub model: String,
    pub options: GenerationOptions,
    pub needs: ModelNeeds,
    pub calls: usize,
    pub tokens: Option<u32>,
    pub client: Arc<dyn ModelProvider>,
}
impl std::fmt::Debug for ProfileBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProfileBinding(<private>)")
    }
}
#[derive(Default, Clone, Debug)]
pub struct ApprovedProfiles {
    pub default: String,
    pub initial: String,
    pub entries: BTreeMap<String, ProfileBinding>,
    pub needs: ModelNeeds,
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProfileChoice {
    pub key: String,
    pub model: String,
    pub binding: String,
    pub adapter: String,
    pub version: String,
    pub options: GenerationOptions,
    pub requirements: ModelNeeds,
    pub evidence: EvidenceScope,
    pub calls: usize,
    pub token_limit: Option<u32>,
    pub revision: String,
}
impl ProfileChoice {
    pub fn selection(&self) -> String {
        format!("{}@{}", self.key, self.revision)
    }
    fn public(&self) -> Value {
        json!({"key":self.key,"label":self.key.replace(['-','_']," "),"value":self.selection(),"model":self.model,"revision":self.revision,
        "binding":self.binding,"adapter":self.adapter,"adapter_version":self.version,"requirements":self.requirements,"token_limit":self.token_limit,"tool_choice":self.options.tool_choice,"calls":self.calls,"max_output_tokens":self.options.max_output_tokens,"thinking":self.options.thinking,"temperature":self.options.temperature,"top_p":self.options.top_p,"reasoning_effort":self.options.reasoning_effort,"evidence":self.evidence,"cost":self.requirements.cost,"latency":self.requirements.latency})
    }
}
impl ApprovedProfiles {
    pub fn candidate(
        &self,
        key: &str,
        limit: usize,
        structured: bool,
    ) -> std::result::Result<ProfileChoice, &'static str> {
        let b = self.entries.get(key).ok_or("binding_unavailable")?;
        let descriptor = b.client.descriptor();
        let caps = b.client.capabilities(&b.model);
        if caps.adapter != descriptor.id || caps.model != b.model {
            return Err("binding_unavailable");
        }
        let mut options = b.options.clone();
        let mut needs = b.needs.clone();
        needs.include(&self.needs);
        let forced_tool = matches!(
            options.tool_choice,
            ToolChoice::Required | ToolChoice::Named(_)
        );
        if forced_tool {
            if self.tools.is_empty()
                || matches!(&options.tool_choice,ToolChoice::Named(n) if !self.tools.contains(n))
            {
                return Err("missing_tool");
            }
            needs.operations.push(ModelOperation::ToolCalls)
        }
        if structured {
            needs.operations.push(ModelOperation::StructuredOutput)
        }
        for op in &options.required_operations {
            if !needs.operations.contains(op) {
                needs.operations.push(*op)
            }
        }
        let evidence = needs.validate(&caps, b.client.streaming().is_some())?;
        for op in &needs.operations {
            if !options.required_operations.contains(op) {
                options.required_operations.push(*op)
            }
        }
        if caps.text == ModelSupport::Unsupported || !descriptor.text {
            return Err("text");
        }
        if !self.tools.is_empty()
            && options.tool_choice != ToolChoice::None
            && caps.tool_calls == ModelSupport::Unsupported
        {
            return Err("tool_calls");
        }
        if let Some(limit) = b.tokens {
            if options.max_output_tokens.is_some_and(|v| v > limit) {
                return Err("output_limit");
            }
            options.max_output_tokens.get_or_insert(limit);
        }
        let r = &caps.reasoning;
        if let Some(thinking) = options.thinking
            && !match thinking {
                Thinking::Disabled => r.disabled,
                Thinking::Adaptive => r.adaptive,
                Thinking::Level(l) => r.levels.contains(&l),
                Thinking::Budget(n) => r.budget_range.is_some_and(|(a, z)| (a..=z).contains(&n)),
            }
        {
            return Err("thinking");
        }
        if options
            .reasoning_effort
            .is_some_and(|e| !r.efforts.contains(&e))
        {
            return Err("reasoning_effort");
        }
        b.client
            .validate_options(&b.model, &options, !self.tools.is_empty())
            .map_err(|_| "inference_options")?;
        let calls = b.calls.min(limit);
        if calls == 0 {
            return Err("call_limit");
        }
        let mut choice = ProfileChoice {
            key: key.into(),
            model: b.model.clone(),
            binding: b.binding.clone(),
            adapter: caps.adapter.into(),
            version: caps.version.into(),
            options,
            requirements: needs,
            evidence,
            calls,
            token_limit: b.tokens,
            revision: String::new(),
        };
        choice.revision = digest(&choice).map_err(|_| "invalid_profile")?;
        Ok(choice)
    }
    pub fn resolve(
        &self,
        value: &str,
        calls: usize,
        structured: bool,
        legacy: bool,
    ) -> Result<ProfileChoice> {
        let fail = || Error("model profile unavailable or stale".into());
        if let Some((key, _)) = value.split_once('@') {
            let c = self.candidate(key, calls, structured).map_err(|_| fail())?;
            if c.selection() == value {
                return Ok(c);
            }
        } else if legacy {
            let mut matching = self.entries.iter().filter(|(_, b)| b.model == value);
            let (key, _) = matching.next().ok_or_else(fail)?;
            if matching.next().is_none() {
                return self.candidate(key, calls, structured).map_err(|_| fail());
            }
        }
        Err(fail())
    }
}

impl<S: RunStore> Application<'_, S> {
    pub(crate) fn profile_set(&self, key: &str) -> Option<(&ApprovedProfiles, usize)> {
        let a = self.components.get(key)?.agent.as_ref()?;
        let set = &a.policy.execution.profiles;
        (!set.entries.is_empty()).then_some((
            set,
            a.max_model_calls
                .min(*self.settings.call_ceilings.get(key).unwrap_or(&usize::MAX)),
        ))
    }
    pub fn model_profiles(&self, key: &str) -> Value {
        let Some((set, limit)) = self.profile_set(key) else {
            return Value::Null;
        };
        let mut eligible = vec![];
        let mut excluded = vec![];
        for name in set.entries.keys() {
            match set.candidate(name, limit, false) {
                Ok(c) => eligible.push(c.public()),
                Err(reason) => excluded.push(json!({"key":name,"reason":reason})),
            }
        }
        json!({"eligible":eligible,"excluded":excluded})
    }
    pub(crate) fn model_schema(&self, key: &str) -> Value {
        let mut schema = json!({"type":"object","additionalProperties":false,"properties":{"model":{"type":"string","enum":self.studio_models(key)}}});
        let choices = self.model_profiles(key);
        if !choices.is_null() {
            schema["profiles"] = choices;
        }
        schema
    }
}

impl<S: RunStore> Application<'_, S> {
    pub(crate) fn resolve_profile(&self, key: &str, value: &str) -> Result<Option<ProfileChoice>> {
        if let Some((set, limit)) = self.profile_set(key) {
            let c = set.resolve(value, limit, false, true)?;
            // A historical raw ID has no option identity. Only a unique legacy
            // equivalent of the original binding is safe without a new review.
            if !value.contains('@')
                && (c.key != set.default || c.options != *self.agent_definition(key)?.model_options)
            {
                return Err(Error("explicit profile review required".into()));
            }
            Ok(Some(c))
        } else if !self.studio_models(key).iter().any(|id| id == value) {
            Err(Error("model unavailable".into()))
        } else {
            Ok(None)
        }
    }
    /// Studio's external test transport sends no tools and has its own hard cap.
    pub(crate) fn validate_test_model(&self, key: &str, selection: &str) -> Result<()> {
        if let Some(choice) = self.resolve_profile(key, selection)?
            && (choice.options.max_output_tokens.is_some_and(|n| n > 1024)
                || matches!(
                    choice.options.tool_choice,
                    ToolChoice::Named(_) | ToolChoice::Required
                )
                || choice
                    .requirements
                    .operations
                    .contains(&ModelOperation::ToolCalls))
        {
            return Err(Error("Choose a profile with at most 1024 output tokens and no required tool calls for external testing".into()));
        }
        Ok(())
    }
    pub(crate) fn validate_profiles(&self, defs: &agent360_core::catalog::Manifest) -> Result<()> {
        for model in defs.values().filter(|d| d.kind == "model") {
            self.validate_agent_profile(defs, &model.id)?;
        }
        Ok(())
    }
    pub(crate) fn validate_agent_profile(
        &self,
        defs: &agent360_core::catalog::Manifest,
        key: &str,
    ) -> Result<()> {
        let model = defs
            .get(&format!("model/{key}"))
            .ok_or_else(|| Error("missing model".into()))?;
        if let Some((set, _)) = self.profile_set(key) {
            let selected = model.config["model"]
                .as_str()
                .ok_or_else(|| Error("invalid model profile".into()))?;
            let Some(c) = self.resolve_profile(key, selected)? else {
                return Err(Error("missing profile".into()));
            };
            let a = defs
                .get(&format!("agent/{key}"))
                .ok_or_else(|| Error("missing agent".into()))?;
            if !a.config["output_schema"].is_null() {
                set.candidate(&c.key, c.calls, true)
                    .map_err(|_| Error("structured_output unavailable".into()))?;
            }
            let enabled = |name: &str| {
                defs.get(&format!("agent-tool/{}", json!([key, name])))
                    .is_some_and(|d| d.config["enabled"] == true)
            };
            match c.options.tool_choice {
                ToolChoice::Named(n) if !enabled(&n) => {
                    return Err(Error("missing required tool".into()));
                }
                ToolChoice::Required if !set.tools.iter().any(|t| enabled(t)) => {
                    return Err(Error("missing required tool".into()));
                }
                _ => {}
            }
        }
        Ok(())
    }
}
