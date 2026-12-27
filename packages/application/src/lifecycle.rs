//! Agent-local callbacks receive only processed data. Mutable state belongs to a turn.
use agent360_core::{AgentPhase, Result, ToolExchange, TurnFinishReason};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug)]
pub enum TurnEvent<'a> {
    Phase(AgentPhase, Option<&'a str>),
    /// Authorized presentation data, published after the turn passes its guards.
    ToolView {
        caller: &'a str,
        run: &'a str,
        tool: &'a str,
        call_id: &'a str,
        value: &'a Value,
    },
    Step {
        model_calls: usize,
        tool_calls: usize,
    },
    Finish {
        reason: TurnFinishReason,
        model_calls: usize,
        tool_calls: usize,
    },
}
type Listener = Arc<dyn Fn(TurnEvent<'_>) + Send + Sync>;
type Stop = Arc<dyn Fn(usize, &[ToolExchange]) -> Result<Option<String>> + Send + Sync>;
type Projection = Arc<dyn Fn(&Value) -> Result<Value> + Send + Sync>;
type PromptHook = Arc<dyn Fn(usize, &str, &mut Value) -> Result<String> + Send + Sync>;
#[derive(Clone, Default)]
pub struct TurnHooks {
    pub(crate) cache: Option<Arc<ResponseCache>>,
    listeners: Vec<Listener>,
    pub(crate) stop: Option<Stop>,
    pub(crate) views: BTreeMap<String, Projection>,
    pub(crate) projections: BTreeMap<String, Projection>,
    pub(crate) prompts: Vec<PromptHook>,
}
impl std::fmt::Debug for TurnHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnHooks")
            .field("listeners", &self.listeners.len())
            .field("prompts", &self.prompts.len())
            .finish_non_exhaustive()
    }
}
impl TurnHooks {
    /// Cache approved tool-free text by caller and exact outbound request.
    pub fn response_cache(mut self, ttl: std::time::Duration, capacity: usize) -> Result<Self> {
        if ttl.is_zero() || ttl.as_secs() > 86400 || !(1..=256).contains(&capacity) {
            return Err(agent360_core::Error("invalid response cache bounds".into()));
        }
        self.cache = Some(Arc::new(ResponseCache {
            ttl,
            capacity,
            values: Default::default(),
        }));
        Ok(self)
    }
    pub fn observe(mut self, f: impl Fn(TurnEvent<'_>) + Send + Sync + 'static) -> Self {
        self.listeners.push(Arc::new(f));
        self
    }
    pub fn stop_when(
        mut self,
        f: impl Fn(usize, &[ToolExchange]) -> Result<Option<String>> + Send + Sync + 'static,
    ) -> Self {
        self.stop = Some(Arc::new(f));
        self
    }
    /// Project a processed tool result independently of the model's view.
    pub fn ui_output(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&Value) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.views.insert(name.into(), Arc::new(f));
        self
    }
    pub fn model_output(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&Value) -> Result<Value> + Send + Sync + 'static,
    ) -> Self {
        self.projections.insert(name.into(), Arc::new(f));
        self
    }
    /// Transform only the outgoing user message. State is private to this hook and turn.
    pub fn prompt(
        mut self,
        f: impl Fn(usize, &str, &mut Value) -> Result<String> + Send + Sync + 'static,
    ) -> Self {
        self.prompts.push(Arc::new(f));
        self
    }
    pub(crate) fn emit(&self, event: TurnEvent<'_>) {
        for listener in &self.listeners {
            listener(event.clone());
        }
    }
}

pub(crate) struct ResponseCache {
    ttl: std::time::Duration,
    capacity: usize,
    values: std::sync::Mutex<BTreeMap<String, (std::time::Instant, String)>>,
}
impl ResponseCache {
    pub(crate) fn get(&self, key: &str) -> Option<String> {
        let mut values = self.values.lock().ok()?;
        values.retain(|_, (start, _)| start.elapsed() < self.ttl);
        values.get(key).map(|(_, text)| text.clone())
    }
    pub(crate) fn put(&self, key: String, text: &str) {
        if text.len() > 65536 {
            return;
        }
        let Ok(mut values) = self.values.lock() else {
            return;
        };
        if values.len() >= self.capacity
            && let Some(oldest) = values
                .iter()
                .min_by_key(|(_, v)| v.0)
                .map(|(k, _)| k.clone())
        {
            values.remove(&oldest);
        }
        values.insert(key, (std::time::Instant::now(), text.to_owned()));
    }
}
