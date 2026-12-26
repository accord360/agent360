//! Canonical notification routing and replyable history; no transport protocol.
use crate::{
    Application, Conversation, ConversationMessage, RuntimeUser, SurfaceUser, VerifiedCaller,
    constants,
};
use agent360_core::{
    DeliveryInput, DeliveryOutcome, DeliveryRequest, DeliverySink, Error, FanOutInput, Invocation,
    Notification, NotificationConversation, ResolvedNotification, Result, RunStore, TaskOutcome,
    telemetry::TraceContext,
};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone)]
pub struct NotificationRoute {
    pub agent: String,
    pub surface: String,
    pub(crate) senders: std::collections::BTreeSet<String>,
    pub(crate) installation: Option<String>,
}
impl NotificationRoute {
    pub fn new(agent: impl Into<String>, surface: impl Into<String>) -> Self {
        Self {
            agent: agent.into(),
            surface: surface.into(),
            installation: None,
            senders: Default::default(),
        }
    }
    pub fn allow_sender(mut self, principal: impl Into<String>) -> Self {
        self.senders.insert(principal.into());
        self
    }
}
struct Unbound;
impl DeliverySink for Unbound {
    fn send(&self, _: &DeliveryRequest, _: &Invocation) -> Result<DeliveryOutcome> {
        Ok(DeliveryOutcome::Rejected {
            message: "notification transport is not bound".into(),
        })
    }
}
fn encode<T: serde::Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value).map_err(|e| Error(e.to_string()))
}
fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|e| Error(e.to_string()))
}
fn key(parts: &[&str]) -> String {
    json!(parts).to_string()
}
impl<S: RunStore> Application<'_, S> {
    pub fn register_notification_sink(
        &mut self,
        key: impl Into<String>,
        route: NotificationRoute,
    ) -> Result<()> {
        self.surface(&route.surface)?;
        if !self
            .agent_definition(&route.agent)?
            .policy
            .surfaces
            .contains(&route.surface)
        {
            return Err(Error("notification agent is not enabled on surface".into()));
        }
        let key = key.into();
        self.register_delivery_sink(key.clone(), Arc::new(Unbound))?;
        self.notification_routes.insert(key, route);
        Ok(())
    }
    /// Bind only explicitly registered routes to a verified installation at transport startup.
    pub fn bind_notification_transport(
        &mut self,
        agent: &str,
        surface: &str,
        installation: &str,
        sink: Arc<dyn DeliverySink>,
    ) -> Result<()> {
        if installation.trim().is_empty() {
            return Err(Error("notification installation required".into()));
        }
        for (key, route) in &mut self.notification_routes {
            if route.agent == agent && route.surface == surface {
                route.installation = Some(installation.into());
                self.delivery_sinks.insert(key.clone(), sink.clone());
            }
        }
        Ok(())
    }
    fn authorize_notification(&self, sink: &str, context: &Invocation) -> Result<()> {
        if self.settings.operators.contains(&context.caller)
            || self
                .notification_routes
                .get(sink)
                .is_some_and(|r| r.senders.contains(&context.caller))
        {
            return Ok(());
        }
        if context.caller == "scheduler"
            && let Some(id) = &context.triggered_workflow_id
        {
            let store = self
                .runtime
                .store()
                .state_store()
                .ok_or_else(|| Error("notification identity storage unavailable".into()))?;
            let allowed = store
                .list("triggered_workflows")?
                .into_iter()
                .any(|(_, v)| {
                    v.value["triggered_workflow_id"] == *id
                        && v.value["definition"]["application"] == self.settings.application
                        && v.value["definition"]["trigger_config"]
                            .get("Cron")
                            .is_some()
                });
            if allowed {
                return Ok(());
            }
        }
        Err(Error(
            "notification sender requires operator or registered cron authorization".into(),
        ))
    }
    pub(crate) fn prepare_notifications(
        &self,
        sink: &str,
        input: Value,
        context: &Invocation,
    ) -> Result<TaskOutcome> {
        self.authorize_notification(sink, context)?;
        let batch: FanOutInput = decode(input.clone())?;
        if batch.items.len() > 16 {
            return Err(Error("notification test batch limit is 16".into()));
        }
        let mut keys = std::collections::BTreeSet::new();
        for item in &batch.items {
            if item.key.trim().is_empty() || !keys.insert(&item.key) {
                return Err(Error(
                    "notification batch keys must be unique and nonempty".into(),
                ));
            }
            let delivery: DeliveryInput = decode(item.input.clone())?;
            let target = self.resolve_notification(sink, &delivery)?;
            self.delivery_sinks
                .get(sink)
                .ok_or_else(|| Error("notification sink missing".into()))?
                .validate(
                    &DeliveryRequest {
                        idempotency_key: format!("preflight:{}", item.key),
                        recipient: delivery.recipient,
                        content: self.notification_view(&delivery.content, &target, false)?,
                    },
                    context,
                )?;
        }
        Ok(TaskOutcome::Completed(input))
    }
    fn resolve_notification(
        &self,
        sink: &str,
        input: &DeliveryInput,
    ) -> Result<ResolvedNotification> {
        let route = self
            .notification_routes
            .get(sink)
            .ok_or_else(|| Error("notification route unavailable".into()))?;
        let installation = route
            .installation
            .as_ref()
            .ok_or_else(|| Error("notification transport is not bound".into()))?;
        self.check_binding(&route.agent, &route.surface)?;
        let mut body = input.content.clone();
        if let Some(map) = body.as_object_mut()
            && let Some(ui) = map.remove("ui")
            && map.insert("text".into(), ui["fallback"].clone()).is_some()
        {
            return Err(Error("conflicting message formats".into()));
        }
        let content: Notification = decode(body)?;
        if content.text.trim().is_empty() || content.text.chars().count() > 12000 {
            return Err(Error(
                "notification text must be 1..=12000 characters".into(),
            ));
        }
        let state = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("identity storage unavailable".into()))?;
        let user = state
            .list(constants::USERS_SCOPE)?
            .into_iter()
            .map(|(_, v)| decode::<RuntimeUser>(v.value))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .find(|u| u.application == self.settings.application && u.user_id == input.recipient)
            .ok_or_else(|| Error("notification recipient not found in application".into()))?;
        let bindings = state
            .list(constants::SURFACE_USERS_SCOPE)?
            .into_iter()
            .map(|(_, v)| decode::<SurfaceUser>(v.value))
            .collect::<Result<Vec<_>>>()?;
        let matching: Vec<_> = bindings
            .into_iter()
            .filter(|b| {
                b.application == self.settings.application
                    && b.user_id == user.user_id
                    && b.principal == user.principal
                    && b.surface == route.surface
                    && &b.installation == installation
            })
            .collect();
        if matching.len() != 1 {
            return Err(Error(
                "notification recipient requires one verified installation link".into(),
            ));
        }
        let binding = &matching[0];
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("notification conversation storage unavailable".into()))?;
        let (conversation_id, thread_ref) = match content.conversation {
            NotificationConversation::New => (TraceContext::fresh().trace_id, None),
            NotificationConversation::Existing { conversation_id } => {
                let existing =
                    self.conversation(&VerifiedCaller::new(&user.principal)?, &conversation_id)?;
                if existing.user_id.as_deref() != Some(&user.user_id)
                    || existing.default_target != route.agent
                {
                    return Err(Error(
                        "notification conversation owner/agent mismatch".into(),
                    ));
                }
                let mut threads = vec![];
                for (k, v) in store.list(constants::SURFACE_MAPPING_SCOPE)? {
                    let parts: Vec<String> =
                        serde_json::from_str(&k).map_err(|e| Error(e.to_string()))?;
                    if parts.len() == 4
                        && parts[0] == self.settings.application
                        && parts[1] == user.principal
                        && parts[2] == route.surface
                        && v.value == conversation_id
                    {
                        threads.push(parts[3].clone());
                    }
                }
                if threads.len() != 1 {
                    return Err(Error(
                        "notification conversation needs one unambiguous surface thread".into(),
                    ));
                }
                (conversation_id, threads.pop())
            }
        };
        Ok(ResolvedNotification {
            conversation_id,
            user_id: user.user_id,
            principal: user.principal,
            surface: route.surface.clone(),
            agent: route.agent.clone(),
            installation: installation.clone(),
            external_user: binding.external_user.clone(),
            thread_ref,
            text: content.text,
        })
    }
    pub(crate) fn notification_request(
        &self,
        sink: &str,
        request: &DeliveryRequest,
        context: &Invocation,
    ) -> Result<DeliveryRequest> {
        if !self.notification_routes.contains_key(sink) {
            return Ok(request.clone());
        }
        self.authorize_notification(sink, context)?;
        let candidate = self.resolve_notification(
            sink,
            &DeliveryInput {
                recipient: request.recipient.clone(),
                content: request.content.clone(),
            },
        )?;
        let store = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("notification state unavailable".into()))?;
        let scope = format!("notification_targets:{}", self.settings.application);
        if store.load(&scope, &request.idempotency_key)?.is_none() {
            store.compare_exchange(
                &scope,
                &request.idempotency_key,
                None,
                json!({"request":request,"target":self.notification_view(&request.content,&candidate,true)?}),
            )?;
        }
        let saved = store
            .load(&scope, &request.idempotency_key)?
            .ok_or_else(|| Error("notification target missing".into()))?;
        if saved.value["request"] != encode(request)? {
            return Err(Error("notification target identity conflict".into()));
        }
        let target: ResolvedNotification = decode(saved.value["target"].clone())?;
        if target.user_id != candidate.user_id
            || target.installation != candidate.installation
            || target.external_user != candidate.external_user
            || target.agent != candidate.agent
            || target.principal != candidate.principal
            || target.surface != candidate.surface
            || target.thread_ref != candidate.thread_ref
        {
            return Err(Error("notification recipient binding changed".into()));
        }
        Ok(DeliveryRequest {
            content: saved.value["target"].clone(),
            ..request.clone()
        })
    }
    /// Finish local history/link commits from confirmed receipts, even after root cancellation.
    pub(crate) fn recover_notification_history(&self) -> Result<()> {
        if self.notification_routes.is_empty() {
            return Ok(());
        }
        let _guard = self
            .fanout_lock
            .lock()
            .map_err(|_| Error("notification recovery lock poisoned".into()))?;
        let state = self
            .runtime
            .store()
            .state_store()
            .ok_or_else(|| Error("notification state unavailable".into()))?;
        let scope = format!("delivery:{}", self.settings.application);
        for (key, saved) in state.list(&scope)? {
            let parts: (String, String, String) =
                serde_json::from_str(&key).map_err(|e| Error(e.to_string()))?;
            if !self.notification_routes.contains_key(&parts.2) {
                continue;
            }
            let run = self.graph_run(&parts.0)?;
            if run.context.release_pin.as_ref() != self.serving_release()
                || self.root_active(&run)?
            {
                continue;
            }
            let Some(plan) = state.load(
                &format!("notification_targets:{}", self.settings.application),
                &key,
            )?
            else {
                continue;
            };
            self.check_saved_release(&run)?;
            let mut record: crate::DeliveryRecord = decode(saved.value)?;
            let request = DeliveryRequest {
                content: plan.value["target"].clone(),
                ..record.request.clone()
            };
            let confirmed = match &record.outcome {
                Some(DeliveryOutcome::Delivered { .. }) => record.outcome.clone(),
                _ => self
                    .delivery_sinks
                    .get(&parts.2)
                    .ok_or_else(|| Error("notification sink missing".into()))?
                    .recorded(&request)?,
            };
            if let Some(outcome @ DeliveryOutcome::Delivered { .. }) = confirmed {
                if record.outcome.as_ref() != Some(&outcome) {
                    record.outcome = Some(outcome.clone());
                    state.compare_exchange(&scope, &key, Some(saved.revision), encode(&record)?)?;
                }
                let mut context = run.context;
                context.run_id = parts.0;
                context.step_id = parts.1;
                self.record_notification(&parts.2, &request, &outcome, &context)?;
            }
        }
        Ok(())
    }
    pub(crate) fn record_notification(
        &self,
        sink: &str,
        request: &DeliveryRequest,
        outcome: &DeliveryOutcome,
        context: &Invocation,
    ) -> Result<()> {
        if !self.notification_routes.contains_key(sink) {
            return Ok(());
        }
        let DeliveryOutcome::Delivered { receipt } = outcome else {
            return Ok(());
        };
        let target: ResolvedNotification = decode(request.content.clone())?;
        let thread = receipt.metadata["thread_ref"]
            .as_str()
            .ok_or_else(|| Error("notification receipt missing thread reference".into()))?;
        if target.thread_ref.as_ref().is_some_and(|old| old != thread) {
            return Err(Error("notification receipt changed existing thread".into()));
        }
        let store = self
            .conversations
            .as_deref()
            .ok_or_else(|| Error("conversation storage unavailable".into()))?;
        let k = key(&[
            &self.settings.application,
            &target.principal,
            &target.conversation_id,
        ]);
        if store.load(constants::CONVERSATION_SCOPE, &k)?.is_none() {
            let c = Conversation {
                id: target.conversation_id.clone(),
                application: self.settings.application.clone(),
                caller: target.principal.clone(),
                default_target: target.agent.clone(),
                user_id: Some(target.user_id.clone()),
                messages: vec![],
                history: vec![],
            };
            store.compare_exchange(constants::CONVERSATION_SCOPE, &k, None, encode(c)?)?;
        }
        let caller = VerifiedCaller::new(&target.principal)?;
        self.link_surface(&caller, &target.conversation_id, &target.surface, thread)?;
        self.append_message(
            &caller,
            &target.conversation_id,
            ConversationMessage {
                id: request.idempotency_key.clone(),
                target: target.agent.clone(),
                author: target.agent,
                content: if let Some(frames) = request.content.get("a2ui") {
                    json!({"a2ui":frames,"text":target.text,"ui":request.content["ui"]})
                } else {
                    request
                        .content
                        .get("ui")
                        .cloned()
                        .unwrap_or_else(|| json!(target.text))
                },
                run_id: context.run_id.clone(),
                parent_step: Some(context.step_id.clone()),
                author_user: None,
            },
        )
    }
}
