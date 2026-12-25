//! Portable routing, classification and bounded delegation.
use agent360_core::{
    Error, EvidenceEnvironment, ExecutionControl, Result,
    evidence::{Binding, Discovery, Role},
};
use serde_json::Value;
use std::collections::BTreeSet;
#[derive(PartialEq, Eq, Debug)]
pub enum RouteError {
    Ineligible,
    NotSubmitted,
    Uncertain,
    Rejected,
}
pub struct Route {
    pub alias: String,
    pub binding: Binding,
    pub cost: u64,
}
/// Only a proven non-submission may fall through to another eligible transport.
pub fn route<T>(
    alias: &str,
    required: Role,
    budget: u64,
    discovery: &Discovery<'_>,
    environment: EvidenceEnvironment,
    routes: &[Route],
    mut send: impl FnMut(&Binding) -> std::result::Result<T, RouteError>,
) -> std::result::Result<T, RouteError> {
    for r in routes {
        if r.alias == alias
            && r.binding.role == required
            && r.cost <= budget
            && discovery.require(&r.binding, environment, 1).is_ok()
        {
            match send(&r.binding) {
                Err(RouteError::NotSubmitted) => continue,
                result => return result,
            }
        }
    }
    Err(RouteError::Ineligible)
}
#[derive(PartialEq, Eq, Debug)]
pub enum Classification {
    Invalid,
    Abstain,
    Selected(String),
}
pub fn classify(
    labels: &BTreeSet<String>,
    label: &str,
    confidence: f64,
    threshold: f64,
) -> Classification {
    if !labels.contains(label)
        || ![confidence, threshold]
            .into_iter()
            .all(|v| (0.0..=1.0).contains(&v))
    {
        Classification::Invalid
    } else if confidence < threshold {
        Classification::Abstain
    } else {
        Classification::Selected(label.into())
    }
}
fn denied() -> Error {
    Error("delegation unavailable".into())
}
pub struct Supervisor {
    path: Vec<String>,
    grants: BTreeSet<String>,
    remaining: u32,
    control: ExecutionControl,
}
impl Supervisor {
    pub fn root(
        agent: String,
        grants: BTreeSet<String>,
        remaining: u32,
        control: ExecutionControl,
    ) -> Self {
        Self {
            path: vec![agent],
            grants,
            remaining,
            control,
        }
    }
    pub fn check(&self, grant: &str) -> Result<()> {
        self.control.check()?;
        if !self.grants.contains(grant) {
            return Err(denied());
        }
        Ok(())
    }
    pub fn delegate(&mut self, agent: &str, grants: BTreeSet<String>, budget: u32) -> Result<Self> {
        self.check(&format!("delegate/{agent}"))?;
        if self.path.len() >= 16
            || self.path.iter().any(|s| s == agent)
            || agent.is_empty()
            || budget == 0
            || budget > self.remaining
            || !grants.is_subset(&self.grants)
        {
            return Err(denied());
        }
        self.remaining -= budget;
        let mut path = self.path.clone();
        path.push(agent.into());
        Ok(Self {
            path,
            grants,
            remaining: budget,
            control: self.control.clone(),
        })
    }
    pub fn execute<T>(
        &mut self,
        grant: &str,
        task: impl FnOnce(&ExecutionControl) -> Result<T>,
    ) -> Result<T> {
        self.check(grant)?;
        self.remaining = self.remaining.checked_sub(1).ok_or_else(denied)?;
        let result = task(&self.control)?;
        self.control.check()?;
        Ok(result)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Protocol {
    McpTool,
    AcpSession,
    A2aTask,
}
pub struct Offer {
    pub operation: String,
    pub protocol: Protocol,
    pub version: String,
    pub input: Value,
}
pub struct Peer {
    pub id: String,
    pub protocol: Protocol,
    pub version: String,
}
impl Peer {
    pub fn discover<'a>(
        &self,
        offers: &'a [Offer],
        authorize: impl Fn(&str, Protocol, &str, &str) -> bool,
    ) -> Vec<&'a Offer> {
        if self.id.is_empty() || self.version.is_empty() || offers.len() > 128 {
            return vec![];
        }
        offers
            .iter()
            .filter(|o| {
                self.protocol == o.protocol
                    && o.version == self.version
                    && !o.operation.is_empty()
                    && authorize(&self.id, o.protocol, &o.version, &o.operation)
                    && o.input["type"] == "object"
                    && o.input.to_string().len() <= 16384
                    && jsonschema::validator_for(&o.input).is_ok()
            })
            .collect()
    }
}
