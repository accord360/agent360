use agent360_core::ExecutionControl;
use agent360_core::repository::*;
mod local;
pub use local::Local;
mod cloud;
pub use cloud::{Cloud, Hosted, Response, Transport};
