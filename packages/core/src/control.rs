//! Cooperative execution control shared by every provider and execution surface.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Cancelled,
    DeadlineExceeded,
}
impl StopReason {
    pub fn error(self) -> Error {
        Error(
            match self {
                Self::Cancelled => "run cancelled",
                Self::DeadlineExceeded => "run deadline exceeded",
            }
            .into(),
        )
    }
    pub fn from_error(error: &Error) -> Option<Self> {
        match error.0.as_str() {
            "run cancelled" => Some(Self::Cancelled),
            "run deadline exceeded" => Some(Self::DeadlineExceeded),
            _ => None,
        }
    }
}
pub fn unix_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
#[derive(Debug, Clone, Default)]
pub struct ExecutionControl {
    cancelled: Arc<AtomicBool>,
    pub(crate) model_attempt: Option<Arc<crate::ModelAttempt>>,
    calls: Arc<std::sync::atomic::AtomicUsize>,
    pub deadline_unix_ms: Option<u64>,
}
impl ExecutionControl {
    /// Track dispatch on the request's clone without changing sibling controls.
    #[doc(hidden)]
    pub fn track_model(&mut self, attempt: Arc<crate::ModelAttempt>) {
        self.model_attempt = Some(attempt);
    }
    pub fn new(deadline_unix_ms: Option<u64>) -> Self {
        Self {
            deadline_unix_ms,
            ..Self::default()
        }
    }
    pub fn charge(&self, limit: usize) -> Result<()> {
        self.check()?;
        // Keep the minimum supported compiler and never increment a saturated counter.
        let mut current = self.calls.load(Ordering::Acquire);
        while current < limit {
            match self.calls.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return Ok(()),
                Err(observed) => current = observed,
            }
        }
        Err(Error("composition call budget exhausted".into()))
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
    pub fn check(&self) -> Result<()> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(StopReason::Cancelled.error());
        }
        if self
            .deadline_unix_ms
            .is_some_and(|deadline| unix_time_ms() >= deadline)
        {
            return Err(StopReason::DeadlineExceeded.error());
        }
        Ok(())
    }
}
