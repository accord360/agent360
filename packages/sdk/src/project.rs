//! Source layout for a new Studio project. This module never initializes or changes Git.
use std::{fs, io, path::Path};

mod extensions;
mod index;
pub use extensions::{
    AppAdapter, AppOperation, AppRequirement, ChatSurfaceKind, ConnectedApp, McpServer,
    TriggerPreset,
};
mod review;
mod state;
pub use state::{ProjectMemory, ProjectStorage};
mod registry;
mod resources;
pub use registry::{
    AgentChannel, AgentProcessor, AgentSandbox, AgentSettings, LlmAgent, ModelProcessor,
    Notification as AuthoredNotification, Project, ProjectAgent, ProjectBuilder, ProjectResource,
    ProjectSource, ProjectTrigger, ReplyPolicy, RuntimeWorkspaceView, SelectedAgent, TriggerKind,
    WebhookAccess, WorkflowTrigger, WorkspaceRuntime, generation_only,
};
pub use resources::*;

pub const COMPONENT_ROOT: &str = "src/agent360_src";
/// The starter contains only the definitions selected by its project.
pub const GROUPS: [&str; 7] = [
    "agents",
    "agents/prompts",
    "model_profiles",
    "tools",
    "steps",
    "workflows",
    "observability",
];
const STARTER: &[(&str, &str)] = &[
    (
        "agent360_src/steps/format_total.rs",
        include_str!("../templates/src/agent360_src/steps/format_total.rs"),
    ),
    (
        "agent360_src/workflows/receipt.rs",
        include_str!("../templates/src/agent360_src/workflows/receipt.rs"),
    ),
    (
        "agent360_src/observability/local.rs",
        include_str!("../templates/src/agent360_src/observability/local.rs"),
    ),
    (
        "agent360_src/project.rs",
        include_str!("../templates/src/agent360_src/project.rs"),
    ),
    (
        "agent360_src/agents/prompts/analyst.md",
        include_str!("../templates/src/agent360_src/agents/prompts/analyst.md"),
    ),
    (
        "agent360_src/agents/prompts/reader.md",
        include_str!("../templates/src/agent360_src/agents/prompts/reader.md"),
    ),
    (
        "agent360_src/model_profiles/offline.rs",
        include_str!("../templates/src/agent360_src/model_profiles/offline.rs"),
    ),
    (
        "agent360_src/tools/double.rs",
        include_str!("../templates/src/agent360_src/tools/double.rs"),
    ),
    (
        "agent360_src/agents/analyst.rs",
        include_str!("../templates/src/agent360_src/agents/analyst.rs"),
    ),
    (
        "agent360_src/agents/reader.rs",
        include_str!("../templates/src/agent360_src/agents/reader.rs"),
    ),
];

/// Write the starter components and wiring. Existing host files are never replaced.
pub fn scaffold(root: &Path) -> io::Result<()> {
    use std::io::Write;
    let root = root.canonicalize()?;
    let src = root.join("src");
    if !src.try_exists()? {
        fs::create_dir(&src)?;
    }
    if src.canonicalize()? != src || src.join("agent360_src.rs").symlink_metadata().is_ok() {
        return Err(io::Error::other("invalid or occupied SDK source directory"));
    }
    reject_legacy(&root)?;
    let tree = root.join(COMPONENT_ROOT);
    fs::create_dir(&tree)?;
    for group in GROUPS {
        fs::create_dir(tree.join(group))?;
    }
    for (relative, content) in STARTER {
        fs::File::create_new(src.join(relative))?.write_all(content.as_bytes())?;
    }
    validate(&root)
}

fn reject_legacy(root: &Path) -> io::Result<()> {
    for path in ["src/agent-defaults.json", "src/studio.json"] {
        if root.join(path).try_exists()? {
            return Err(io::Error::other(
                "migrate legacy defaults into src/agent360_src/settings before validation",
            ));
        }
    }
    Ok(())
}

/// Layout check only. Registrations and source ownership are checked by Project.
pub fn validate(root: &Path) -> io::Result<()> {
    let root = root.canonicalize()?;
    reject_legacy(&root)?;
    let tree = root.join(COMPONENT_ROOT);
    if !tree.is_dir() || tree.canonicalize()? != tree {
        return Err(io::Error::other("missing or linked SDK source directory"));
    }
    for entry in fs::read_dir(tree)? {
        if entry?.file_type()?.is_symlink() {
            return Err(io::Error::other("linked SDK component"));
        }
    }
    Ok(())
}

#[test]
fn project_layout_is_explicit_and_non_destructive() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("agent360-layout-{}", std::process::id()));
    fs::create_dir(&root)?;
    assert!(validate(&root).is_err());
    scaffold(&root)?;
    assert!(scaffold(&root).is_err());
    fs::create_dir(root.join(COMPONENT_ROOT).join("skills"))?;
    validate(&root)?;
    fs::write(root.join("src/studio.json"), "{}")?;
    assert!(validate(&root).is_err());
    fs::remove_dir_all(root)
}

mod inline;
pub use inline::{AgentIdentity, Identity, Workspace, WorkspaceMount};
mod mounted;
pub use mounted::*;
