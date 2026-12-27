//! Request-owned integrations. Bind a fresh instance after verifying the caller.
use crate::{
    BuiltAgent, Error, Result, VerifiedCaller,
    evaluation::{Case, Fact, Score, Scorer},
};
use std::{collections::BTreeMap, sync::Arc};

pub trait Voice: Send + Sync {
    fn transcribe(&self, caller: &VerifiedCaller, bytes: &[u8]) -> Result<String>;
    fn speak(&self, caller: &VerifiedCaller, text: &str) -> Result<Vec<u8>>;
}
type SharedScorer = Arc<dyn Scorer + Send + Sync>;
pub struct AgentServices<'a> {
    agent: &'a BuiltAgent,
    caller: &'a VerifiedCaller,
    voice: Option<Arc<dyn Voice>>,
    scorers: BTreeMap<String, SharedScorer>,
}
impl BuiltAgent {
    pub fn services<'a>(&'a self, caller: &'a VerifiedCaller) -> AgentServices<'a> {
        AgentServices {
            agent: self,
            caller,
            voice: None,
            scorers: BTreeMap::new(),
        }
    }
}
impl AgentServices<'_> {
    pub fn voice(mut self, voice: impl Voice + 'static) -> Self {
        self.voice = Some(Arc::new(voice));
        self
    }
    pub fn get_voice(&self) -> Result<&dyn Voice> {
        self.voice
            .as_deref()
            .ok_or_else(|| Error("voice unavailable".into()))
    }
    /// Only an accepted, processed response reaches the speech provider.
    pub async fn converse(&self, input: &[u8]) -> Result<Vec<u8>> {
        if input.is_empty() || input.len() > 8 * 1024 * 1024 {
            return Err(Error("invalid audio size".into()));
        }
        let voice = self.get_voice()?;
        let text = voice.transcribe(self.caller, input)?;
        let result = self.agent.generate(text).await?;
        voice.speak(self.caller, &result.object)
    }
    pub fn scorer(mut self, id: &str, scorer: impl Scorer + Send + Sync + 'static) -> Result<Self> {
        if id.trim().is_empty() || self.scorers.insert(id.into(), Arc::new(scorer)).is_some() {
            return Err(Error("invalid scorer selection".into()));
        }
        Ok(self)
    }
    pub fn list_scorers(&self) -> BTreeMap<&str, &str> {
        self.scorers
            .iter()
            .map(|(id, s)| (id.as_str(), s.revision()))
            .collect()
    }
    pub fn score(&self, case: &Case, fact: &Fact) -> BTreeMap<String, Score> {
        self.scorers
            .iter()
            .map(|(id, s)| (id.clone(), s.score(case, fact)))
            .collect()
    }
}
