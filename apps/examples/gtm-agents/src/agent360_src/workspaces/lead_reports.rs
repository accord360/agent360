#[cfg(test)]
use agent360_sdk::{AgentWorkspace, Configured, Result, WorkspaceDefinition, mounted::Lifetime};
use agent360_sdk::{
    Sandbox, SandboxBuilder,
    mounted::{Provider, SandboxSpec},
};
use std::time::Duration;

pub(crate) const INPUT_BYTES: usize = 512;
pub(crate) const OUTPUT_BYTES: usize = 1024;
pub(crate) const ID: &str = "lead-reports";
pub(crate) const RENDERER: &str = "report-builder";

#[cfg(test)]
#[agent360_sdk::workspace(name=ID)]
pub(crate) fn lead_reports() -> Result<WorkspaceDefinition> {
    Ok(WorkspaceDefinition::new(files()?).sandbox(RENDERER, renderer()))
}

pub(crate) fn renderer() -> SandboxBuilder {
    Sandbox::builder(SandboxSpec::new(Provider::Docker, "renderer").command("json-pretty-v1"))
        .stage_input("/input.json", "input.json")
        .capture_output("report.json", "/report.json")
        .max_output_bytes(1024)
        .timeout(Duration::from_secs(1))
}

#[cfg(test)]
pub(crate) fn configured_renderer() -> Result<Configured<Sandbox>> {
    renderer().workspace(ID).build()
}

#[cfg(test)]
pub(crate) fn files() -> Result<Configured<AgentWorkspace>> {
    AgentWorkspace::builder()
        .report_files(INPUT_BYTES, OUTPUT_BYTES)
        .lifetime(Lifetime::Run, Duration::from_secs(900))
        .build()
}
