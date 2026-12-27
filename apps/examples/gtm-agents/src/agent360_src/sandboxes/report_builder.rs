use crate::agent360_src::workspaces::lead_reports;
use agent360_sdk::{
    Configured, Result, Sandbox,
    mounted::{Provider, SandboxSpec},
};
use std::time::Duration;

pub(crate) const ID: &str = "report-builder";
#[agent360_sdk::sandbox(name=ID)]
pub(crate) fn report_builder() -> Result<Configured<Sandbox>> {
    Sandbox::builder(SandboxSpec::new(Provider::Docker, "renderer").command("json-pretty-v1"))
        .workspace(lead_reports::ID)
        .stage_input("/input.json", "input.json")
        .capture_output("report.json", "/report.json")
        .max_output_bytes(1024)
        .timeout(Duration::from_secs(1))
        .build()
}
