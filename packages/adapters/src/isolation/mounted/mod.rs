//! Portable workspace and command contracts. No host handles are serialized.
use super::{Grant, denied, hash};
use agent360_core::{Error, Result, unix_time_ms};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

mod contract;
pub use contract::*;

mod lease;
pub use lease::*;
mod memory;
pub use memory::*;

mod session;
pub use session::*;

mod router;
pub use router::*;

#[cfg(unix)]
mod local;
#[cfg(not(unix))]
impl LocalFilesystem {
    pub fn rooted(
        _: &Scope,
        _: &str,
        _: &WorkspaceSpec,
        _: &str,
        _: &std::path::Path,
        _: &str,
    ) -> Result<Arc<dyn WorkspaceFilesystem>> {
        Err(Error("unsupported_host".into()))
    }
}

fn nonce() -> Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| denied())?;
    hash(&bytes)
}
mod execution;
pub use execution::*;
#[cfg(unix)]
mod journal;
#[cfg(unix)]
pub use journal::*;
#[cfg(unix)]
mod process;
#[cfg(unix)]
pub use process::*;
mod skills;
pub use skills::*;
mod search;
pub use search::*;
mod desktop;
pub use desktop::*;
mod language;
pub use language::*;
