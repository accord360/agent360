//! Normalize only the selected types and configured uses. No endpoint starts here.
use super::*;
use crate::authoring::Named;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerKind {
    Cron,
    Webhook,
    UserMessage,
    UserAction,
}
/// This contract requires a verified actor from the host. No anonymous mode.
pub enum WebhookAccess {
    VerifiedCaller,
}
pub struct WorkflowTrigger {
    kind: TriggerKind,
    trigger: Trigger,
}
impl WorkflowTrigger {
    pub fn kind(&self) -> TriggerKind {
        self.kind
    }
    pub fn schedule_expression(&self) -> Option<&str> {
        if let Trigger::Cron { expression } = &self.trigger {
            Some(expression)
        } else {
            None
        }
    }
}
impl TriggerKind {
    pub fn schedule(self, expression: &str) -> WorkflowTrigger {
        WorkflowTrigger {
            kind: self,
            trigger: Trigger::Cron {
                expression: expression.into(),
            },
        }
    }
    pub fn verify(self, _: WebhookAccess) -> WorkflowTrigger {
        WorkflowTrigger {
            kind: self,
            trigger: Trigger::Webhook,
        }
    }
}
#[derive(Default)]
pub(super) struct Routing {
    types: BTreeSet<TriggerKind>,
    triggers: BTreeMap<&'static str, Named<WorkflowTrigger>>,
    pairs: Vec<(&'static str, &'static str)>,
    channels: BTreeMap<&'static str, (Option<TriggerPreset>, ProjectSource)>,
    notifications: Vec<Named<Notification>>,
}
impl Routing {
    pub(super) fn channel(
        &mut self,
        id: &'static str,
        event: Option<TriggerPreset>,
        source: ProjectSource,
    ) -> Result<()> {
        if self.channels.insert(id, (event, source)).is_some() {
            return Err(Error(format!("duplicate channel: {id}")));
        }
        Ok(())
    }
}
impl Named<WorkflowTrigger> {
    pub fn select_trigger(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        let id = self.name;
        if !matches!(
            (&self.value.kind, &self.value.trigger),
            (TriggerKind::Cron, Trigger::Cron { .. }) | (TriggerKind::Webhook, Trigger::Webhook)
        ) {
            return Err(Error(format!("wrong trigger configuration for {id}")));
        }
        self.value.trigger.validate()?;
        if builder.routing.triggers.insert(id, self).is_some() {
            return Err(Error(format!("duplicate configured trigger: {id}")));
        }
        Ok(builder)
    }
}
/// A notification consumes a selected webhook independently of workflow pairs.
pub struct Notification {
    route: crate::NotificationRoute,
    trigger: &'static str,
    limit: usize,
}
impl Notification {
    pub fn target(&self) -> (&str, &str) {
        (&self.route.agent, &self.route.surface)
    }
    pub fn trigger_name(&self) -> &str {
        self.trigger
    }
    pub fn recipient_limit(&self) -> usize {
        self.limit
    }
    pub fn new(agent: &str, channel: &str) -> Self {
        Self {
            route: crate::NotificationRoute::new(agent, channel),
            trigger: "",
            limit: 0,
        }
    }
    pub fn trigger(mut self, name: &'static str) -> Self {
        self.trigger = name;
        self
    }
    pub fn allow_sender(mut self, owner: &str) -> Self {
        self.route = self.route.allow_sender(owner);
        self
    }
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = n;
        self
    }
}
impl Named<Notification> {
    pub fn select_notification(self, mut builder: ProjectBuilder) -> Result<ProjectBuilder> {
        builder.routing.notifications.push(self);
        Ok(builder)
    }
}
impl ProjectBuilder {
    pub fn trigger_type(mut self, kind: TriggerKind) -> Result<Self> {
        if !self.routing.types.insert(kind) {
            return Err(Error(format!("duplicate SDK trigger type: {kind:?}")));
        }
        Ok(self)
    }
    pub fn triggered_workflow(mut self, trigger: &'static str, workflow: &'static str) -> Self {
        self.routing.pairs.push((trigger, workflow));
        self
    }
    pub(super) fn resolve_routes(mut self) -> Result<Self> {
        let Routing {
            types,
            mut triggers,
            pairs,
            channels,
            notifications,
        } = std::mem::take(&mut self.routing);
        for (id, t) in &triggers {
            if !types.contains(&t.value.kind) {
                return Err(Error(format!(
                    "trigger/{id}: missing selected SDK type {:?}",
                    t.value.kind
                )));
            }
        }
        for (id, (event, source)) in channels {
            if !types.contains(&TriggerKind::UserMessage) {
                return Err(Error(format!(
                    "channel/{id}: missing selected USER_MESSAGE"
                )));
            }
            let Some(event) = event else { continue };
            if self.extensions.presets.contains_key(event.id)
                || !self.declarations.iter().any(|(key, d)| {
                    key == &format!("surface/{id}")
                        && matches!(
                            (&d.value, event.surface),
                            (Definition::Surface(ChatSurface::Web), ChatSurfaceKind::Web)
                                | (
                                    Definition::Surface(ChatSurface::Slack),
                                    ChatSurfaceKind::Slack
                                )
                        )
                })
            {
                return Err(Error(format!(
                    "duplicate or incompatible channel event: {}",
                    event.id
                )));
            }
            self = self.channel_event(event, source);
            for (_, d) in &self.declarations {
                if let Definition::Agent(a) = &d.value
                    && a.policy.surfaces.contains(id)
                    && a.route.is_some()
                {
                    self.extensions
                        .routes
                        .push((event, a.id.clone(), id.into()));
                }
            }
        }
        for (id, workflow) in pairs {
            let named = triggers.remove(id).ok_or_else(|| {
                Error(format!(
                    "unselected or duplicate trigger/{id} for workflow/{workflow}"
                ))
            })?;
            let source = named.source;
            let routes = self.source;
            self = self.add(
                "trigger",
                id,
                source,
                Definition::Trigger(
                    ProjectTrigger {
                        id: id.into(),
                        trigger: named.value.trigger,
                        workflow: workflow.into(),
                        source,
                        routes,
                    },
                    true,
                ),
            );
        }
        for notification in notifications {
            let Notification {
                route,
                trigger,
                limit,
            } = notification.value;
            let Some(endpoint) = triggers.remove(trigger) else {
                return Err(Error(format!(
                    "unselected or ambiguous notification trigger/{trigger}"
                )));
            };
            if endpoint.value.kind != TriggerKind::Webhook || !(2..=16).contains(&limit) {
                return Err(Error(format!(
                    "invalid notification route: {}",
                    notification.name
                )));
            }
            self = self.resource(
                ProjectResource::new(
                    "trigger-definition",
                    trigger,
                    endpoint.source,
                    serde_json::json!({"type":"object"}),
                )
                .writer(SourceWriter::Rust),
            );
            self = self.notification(
                route,
                messaging::NotificationWebhook {
                    trigger: trigger.into(),
                    sink: notification.name.into(),
                    limit,
                    previous: vec![],
                },
                notification.source,
            );
        }
        // Unbound definitions stay inspectable, with no entry in the runtime dispatch table.
        for (id, trigger) in triggers {
            self = self.resource(
                ProjectResource::new(
                    "trigger-definition",
                    id,
                    trigger.source,
                    serde_json::json!({"type":"object"}),
                )
                .writer(SourceWriter::Rust),
            );
        }
        Ok(self)
    }
}

impl Project {
    /// Reverse lookup over the same validated associations used at dispatch.
    pub fn triggered_workflows(&self) -> impl Iterator<Item = (&str, &str)> {
        self.declarations.values().filter_map(|d| match &d.value {
            Definition::Trigger(t, _) => Some((t.id.as_str(), t.workflow.as_str())),
            _ => None,
        })
    }
}
