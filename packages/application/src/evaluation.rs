//! Content-free evaluation and accounting. Each host supplies a verified project scope.
use crate::{Error, Result};
use agent360_core::{RunStatus, StateStore, telemetry::Reason};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
fn invalid() -> Error {
    Error("evaluation record unavailable or inconsistent".into())
}
fn identifier(id: &str) -> bool {
    (1..=96).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
}
fn encode(value: impl Serialize) -> Result<String> {
    serde_json::to_string(&value).map_err(|_| invalid())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Model,
    Tool,
    Dispatch,
    Workflow,
    Policy,
    Delivery,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Diagnostics {
    pub run: String,
    pub stage: Stage,
    pub duration_ms: u64,
    pub reason: Option<Reason>,
    pub fallback: bool,
    pub trace_available: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fact {
    pub run: String,
    pub status: RunStatus,
    pub receipts: u32,
    pub diagnostics: Option<Diagnostics>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Case {
    pub fixture: String,
    pub expected_status: RunStatus,
    pub expected_receipts: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Dataset {
    pub revision: String,
    pub cases: BTreeMap<String, Case>,
    pub scorer: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Experiment {
    pub release: String,
    pub dataset: Dataset,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Score {
    BasisPoints(u16),
    Skipped,
    Timeout,
    Error,
    Unscorable,
}
pub trait Scorer {
    fn revision(&self) -> &str;
    fn score(&self, case: &Case, observed: &Fact) -> Score;
}
pub struct Exact;
impl Scorer for Exact {
    fn revision(&self) -> &str {
        "exact-v1"
    }
    fn score(&self, c: &Case, f: &Fact) -> Score {
        Score::BasisPoints(
            if f.status == c.expected_status && f.receipts == c.expected_receipts {
                10000
            } else {
                0
            },
        )
    }
}
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Report {
    pub scored: u32,
    pub skipped: u32,
    pub errors: u32,
    pub unscorable: u32,
    pub pending: u32,
    pub total_basis_points: u64,
    pub fallback: u32,
    pub unavailable: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Price {
    pub revision: String,
    pub currency: String,
    pub micros_per_unit: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Usage {
    pub model: String,
    pub units: u64,
    pub price: Option<Price>,
}
#[derive(Default, Debug)]
pub struct Totals {
    pub micros: BTreeMap<String, u64>,
    pub unknown: u64,
}
pub struct Experiments<'a> {
    db: &'a dyn StateStore,
    scope: String,
    can_view: &'a dyn Fn(&str) -> bool,
}
impl<'a> Experiments<'a> {
    /// Only provision this service for an authorized project operator.
    pub fn new(
        db: &'a dyn StateStore,
        tenant: &str,
        app: &str,
        can_view: &'a dyn Fn(&str) -> bool,
    ) -> Result<Self> {
        if !identifier(tenant) || !identifier(app) {
            return Err(invalid());
        }
        Ok(Self {
            db,
            scope: encode(("experiments-v1", tenant, app))?,
            can_view,
        })
    }
    fn key(&self, kind: &str) -> String {
        format!("{}:{kind}", self.scope)
    }
    fn get<T: DeserializeOwned>(&self, kind: &str, id: &str) -> Result<T> {
        let record = self.db.load(&self.key(kind), id)?.ok_or_else(invalid)?;
        serde_json::from_value(record.value).map_err(|_| invalid())
    }
    fn put(&self, kind: &str, id: &str, data: &impl Serialize) -> Result<()> {
        let value = serde_json::to_value(data).map_err(|_| invalid())?;
        if self
            .db
            .compare_exchange(&self.key(kind), id, None, value.clone())
            .is_err()
            && self.get::<serde_json::Value>(kind, id)? != value
        {
            return Err(invalid());
        }
        Ok(())
    }
    pub fn publish(&self, d: &Dataset) -> Result<()> {
        if !identifier(&d.revision)
            || !identifier(&d.scorer)
            || d.cases.is_empty()
            || d.cases.len() > 1024
            || d.cases
                .iter()
                .any(|(k, c)| !identifier(k) || !identifier(&c.fixture))
        {
            return Err(invalid());
        }
        self.put("datasets", &d.revision, d)
    }
    pub fn start(&self, id: &str, revision: &str, release: &str) -> Result<()> {
        if !identifier(id) || !identifier(release) {
            return Err(invalid());
        }
        let dataset = self.get("datasets", revision)?;
        self.put(
            "experiments",
            id,
            &Experiment {
                dataset,
                release: release.into(),
            },
        )
    }
    pub fn experiment(&self, id: &str) -> Result<Experiment> {
        self.get("experiments", id)
    }
    pub fn compare(&self, a: &str, b: &str) -> Result<(Report, Report)> {
        if self.experiment(a)?.dataset != self.experiment(b)?.dataset {
            return Err(invalid());
        }
        Ok((self.report(a)?, self.report(b)?))
    }
    pub fn evaluate(
        &self,
        id: &str,
        case: &str,
        observed: Fact,
        scorer: &dyn Scorer,
    ) -> Result<Score> {
        let e = self.experiment(id)?;
        let c = e.dataset.cases.get(case).ok_or_else(invalid)?;
        if scorer.revision() != e.dataset.scorer
            || !identifier(&observed.run)
            || !(self.can_view)(&observed.run)
            || observed
                .diagnostics
                .as_ref()
                .is_some_and(|d| d.run != observed.run)
        {
            return Err(invalid());
        }
        let key = encode((id, case, scorer.revision()))?;
        if let Some(row) = self.db.load(&self.key("results"), &key)? {
            let (previous, score): (Fact, Score) =
                serde_json::from_value(row.value).map_err(|_| invalid())?;
            if previous != observed {
                return Err(invalid());
            }
            return Ok(score);
        }
        let score = scorer.score(c, &observed);
        if matches!(score,Score::BasisPoints(n) if n>10000) {
            return Err(invalid());
        }
        self.put("results", &key, &(observed, score))?;
        Ok(score)
    }
    pub fn result(&self, id: &str, case: &str) -> Result<(Fact, Score)> {
        let dataset = self.experiment(id)?.dataset;
        let result: (Fact, Score) = self.get("results", &encode((id, case, dataset.scorer))?)?;
        if !(self.can_view)(&result.0.run) {
            return Err(invalid());
        }
        Ok(result)
    }
    pub fn report(&self, id: &str) -> Result<Report> {
        let dataset = self.experiment(id)?.dataset;
        let mut report = Report::default();
        for name in dataset.cases.keys() {
            let Some(row) = self
                .db
                .load(&self.key("results"), &encode((id, name, &dataset.scorer))?)?
            else {
                report.pending += 1;
                continue;
            };
            let (fact, score): (Fact, Score) =
                serde_json::from_value(row.value).map_err(|_| invalid())?;
            if !(self.can_view)(&fact.run) {
                return Err(invalid());
            }
            if let Some(d) = fact.diagnostics {
                report.fallback += u32::from(d.fallback);
                report.unavailable += u32::from(!d.trace_available)
            } else {
                report.unavailable += 1;
            }
            match score {
                Score::BasisPoints(n) => {
                    report.scored += 1;
                    report.total_basis_points += u64::from(n)
                }
                Score::Timeout | Score::Error => report.errors += 1,
                Score::Skipped => report.skipped += 1,
                Score::Unscorable => report.unscorable += 1,
            }
        }
        Ok(report)
    }
    pub fn record_usage(&self, operation: &str, receipt: &Usage) -> Result<()> {
        if !identifier(operation) || !identifier(&receipt.model) {
            return Err(invalid());
        }
        if let Some(p) = &receipt.price {
            if !identifier(&p.revision)
                || p.currency.len() != 3
                || !p.currency.bytes().all(|c| c.is_ascii_uppercase())
                || p.micros_per_unit.checked_mul(receipt.units).is_none()
            {
                return Err(invalid());
            }
            self.put("prices", &encode((&receipt.model, &p.revision))?, p)?;
        }
        self.put("usage", operation, receipt)
    }
    pub fn totals(&self) -> Result<Totals> {
        let mut result = Totals::default();
        for (_, row) in self.db.list(&self.key("usage"))? {
            let u: Usage = serde_json::from_value(row.value).map_err(|_| invalid())?;
            if let Some(p) = u.price {
                let entry = result.micros.entry(p.currency).or_default();
                *entry = entry
                    .checked_add(p.micros_per_unit.checked_mul(u.units).ok_or_else(invalid)?)
                    .ok_or_else(invalid)?;
            } else {
                result.unknown += 1
            }
        }
        Ok(result)
    }
}
