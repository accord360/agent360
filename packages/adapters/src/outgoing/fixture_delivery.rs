//! Offline durable delivery capture. Never contacts an external service.
use agent360_core::{
    DeliveryOutcome, DeliveryReceipt, DeliveryRequest, DeliverySink, Error, Invocation, Result,
    StateStore,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capture {
    pub request: DeliveryRequest,
    pub attempts: usize,
    pub receipt: Option<DeliveryReceipt>,
}
pub struct FixtureDelivery {
    store: Arc<dyn StateStore>,
    scope: String,
    scripts: BTreeMap<String, Vec<DeliveryOutcome>>,
    gate: Mutex<()>,
}
impl FixtureDelivery {
    pub fn new(store: Arc<dyn StateStore>, namespace: &str) -> Self {
        Self {
            store,
            scope: format!("fixture_delivery:{namespace}"),
            scripts: BTreeMap::new(),
            gate: Mutex::new(()),
        }
    }
    /// Outcomes are indexed by the durably recorded attempt count; success follows the script.
    pub fn script(mut self, recipient: impl Into<String>, outcomes: Vec<DeliveryOutcome>) -> Self {
        self.scripts.insert(recipient.into(), outcomes);
        self
    }
    pub fn captures(&self) -> Result<Vec<Capture>> {
        self.store
            .list(&self.scope)?
            .into_iter()
            .map(|(_, v)| serde_json::from_value(v.value).map_err(|e| Error(e.to_string())))
            .collect()
    }
}
impl DeliverySink for FixtureDelivery {
    fn send(&self, request: &DeliveryRequest, context: &Invocation) -> Result<DeliveryOutcome> {
        let _gate = self
            .gate
            .lock()
            .map_err(|_| Error("fixture delivery lock poisoned".into()))?;
        context.check_control()?;
        if request.idempotency_key.is_empty() || request.recipient.trim().is_empty() {
            return Err(Error("fixture delivery identity/recipient required".into()));
        }
        let saved = self.store.load(&self.scope, &request.idempotency_key)?;
        let mut capture: Capture = saved
            .as_ref()
            .map(|v| serde_json::from_value(v.value.clone()).map_err(|e| Error(e.to_string())))
            .transpose()?
            .unwrap_or(Capture {
                request: request.clone(),
                attempts: 0,
                receipt: None,
            });
        if capture.request != *request {
            return Err(Error("fixture delivery identity conflict".into()));
        }
        if let Some(receipt) = capture.receipt {
            return Ok(DeliveryOutcome::Delivered { receipt });
        }
        let outcome = self
            .scripts
            .get(&request.recipient)
            .and_then(|s| s.get(capture.attempts))
            .cloned()
            .unwrap_or_else(|| DeliveryOutcome::Delivered {
                receipt: DeliveryReceipt {
                    id: request.idempotency_key.clone(),
                    metadata: serde_json::json!({"fixture":true}),
                },
            });
        capture.attempts += 1;
        if let DeliveryOutcome::Delivered { receipt } = &outcome {
            capture.receipt = Some(receipt.clone());
        }
        self.store.compare_exchange(
            &self.scope,
            &request.idempotency_key,
            saved.map(|v| v.revision),
            serde_json::to_value(capture).map_err(|e| Error(e.to_string()))?,
        )?;
        Ok(outcome)
    }
}
