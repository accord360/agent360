use crate::{AgentRegistration, ApplicationConfig, ChatSurface, Error, Graph, Result, Trigger};

/// An inbound agent definition. Bindings grant access to an installed surface,
/// while the host continues to own transport configuration and credentials.
pub struct MessageAgent<'a> {
    registration: AgentRegistration<'a>,
    bindings: Vec<(String, ChatSurface)>,
    available: Vec<(String, ChatSurface)>,
}

impl<'a> MessageAgent<'a> {
    pub fn new(registration: AgentRegistration<'a>) -> Self {
        Self {
            registration,
            bindings: Vec::new(),
            available: Vec::new(),
        }
    }

    pub fn surface(mut self, binding: (String, ChatSurface)) -> Self {
        self.bindings.push(binding);
        self
    }

    /// Install an eligible destination without attaching this agent to it.
    /// Ingress requires an authorized Studio publication on a durable catalog.
    pub fn allow_surface(mut self, destination: (String, ChatSurface)) -> Self {
        self.available.push(destination);
        self
    }

    pub fn registration(&self) -> &AgentRegistration<'a> {
        &self.registration
    }

    /// Validate the complete binding before mutating the application.
    pub fn on_message<S>(
        mut self,
        config: &mut ApplicationConfig<'a, S>,
        graph: Graph,
    ) -> Result<()> {
        graph.validate()?;
        let key = self.registration.key().to_owned();
        if (self.bindings.is_empty() && self.available.is_empty())
            || config.agents.iter().any(|a| a.key() == key)
            || config.workflows.iter().any(|(id, _)| id == &graph.id)
        {
            return Err(Error(
                "missing surfaces or duplicate message agent/workflow".into(),
            ));
        }
        if config.triggers.iter().any(|(id, t)| {
            id == crate::constants::DEFAULT_USER_MESSAGE_TRIGGER
                && !matches!(t, Trigger::UserMessage)
        }) || config.triggered_workflows.iter().any(|r| {
            r.trigger == crate::constants::DEFAULT_USER_MESSAGE_TRIGGER
                && r.target.as_deref() == Some(&key)
        }) {
            return Err(Error("conflicting user-message route".into()));
        }
        let mut names = std::collections::BTreeSet::new();
        for (name, kind) in self.bindings.iter().chain(&self.available) {
            if name.trim().is_empty()
                || !names.insert(name.clone())
                || config
                    .surfaces
                    .iter()
                    .any(|(id, existing)| id == name && existing != kind)
            {
                return Err(Error(
                    "invalid, duplicate or conflicting surface binding".into(),
                ));
            }
        }
        let optional = self
            .available
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        names.retain(|name| !optional.contains(name));
        let policy = &mut self.registration.agent_mut().policy;
        if !policy.surfaces.is_empty() && policy.surfaces != names {
            return Err(Error("surface bindings conflict with agent policy".into()));
        }
        policy.surfaces = names;
        policy.optional_surfaces = optional;
        for binding in self.bindings.into_iter().chain(self.available) {
            if !config.surfaces.iter().any(|(id, _)| id == &binding.0) {
                config.surfaces.push(binding);
            }
        }
        config.register_agent_message_workflow(key, graph.id.clone());
        config.workflows.push((graph.id.clone(), graph));
        config.agents.push(self.registration);
        Ok(())
    }
}
