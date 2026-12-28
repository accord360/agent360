//! Public source connection contracts and trusted host.
pub use agent360_application::check_generation_schema;
pub use agent360_core::repository::*;
pub use agent360_core::{ExecutionControl, unix_time_ms};
pub mod conformance;
pub use agent360_adapters::outgoing::repository::*;
mod connection;
mod planner;
pub use connection::{
    CheckedEdit, Hosting, Request, ReviewAction, ReviewEvent, ReviewPolicy, SourceHost, nonce,
    register_modules, validate_source_fields, validate_source_text,
};
pub use planner::{Allow, Binding, Component, Evidence, Identity, Runtime, SourceView, Target};
mod rpc;
pub use rpc::{command, serve_one};
