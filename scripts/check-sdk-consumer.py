"""Offline downstream import check. No workspace membership or application dependencies."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
sdk = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else root / "packages/sdk"


# Keep retired implementation files and registration records out of the example.
def check_inventory():
    app = root / "apps/examples/gtm-agents"
    tree = app / "src/agent360_src"
    entries = json.loads((app / "studio.bindings.json").read_text())["components"]
    obsolete = {
        "workflow/qualify-lead", "function/assess-lead", "registration/triggers",
        "registration/releases", "registration/recovery",
        "registration/routes", "registration/graph", "settings/loader", "recovery/legacy",
    }
    mapped = {file for owners in entries.values() for file in owners}
    present = {str(p.relative_to(app)) for p in tree.rglob("*") if p.is_file() and p.name != ".DS_Store"}
    if obsolete.intersection(entries) or mapped != present:
        raise RuntimeError("retired registration or stale GTM owner index")
    for old in ("compatibility/releases.rs", "compatibility/recovery.rs",
                "steps/legacy.rs", "steps/graph.rs", "steps/generate_response.rs",
                "workflows/qualify_lead.rs", "triggers/routes.rs", "settings/defaults.rs",
                "settings/inputs.rs", "models/offline.rs", "models/gemini_flash.rs"):
        if (tree / old).exists():
            raise RuntimeError(f"retired GTM implementation still present at {old}")
    if any((tree / "triggers").glob("*.json")) or (app / "src/application.rs").exists():
        raise RuntimeError("duplicate GTM registration or startup path")
    print(f"Verified {len(entries)} active index entries across {len(mapped)} files")


if len(sys.argv) == 1:
    check_inventory()

with tempfile.TemporaryDirectory(prefix="agent360-consumer-") as tmp:
    package = Path(tmp)
    (package / "Cargo.toml").write_text(
        '[package]\nname = "sdk-consumer"\nversion = "0.0.0"\nedition = "2024"\n'
        '[dependencies]\nagent360-sdk = { path = ' + json.dumps(str(sdk)) + ' }\n'
        '[workspace]\n'
    )
    (package / "src").mkdir()
    example = """
#![deny(warnings)]
#[allow(unused_imports)]
use agent360_sdk::{
    AgentBuilder, AgentRegistration, AgentOptions, Callable, ChatSurface, ConnectedApp,
    Function, Graph, McpServer, McpServerDefinition, Model, ModelProcessor, NotificationRoute,
    Project, ProjectAgent, ProjectBindings, ProjectBuilder, ProjectMemory, ProjectResource,
    ProjectSource, ProjectStorage, ProjectTable, ProjectTrigger, ReplyPolicy, RuntimeWorkspace,
    SandboxPolicy, SourceWriter, StepDefinition, StoragePlan, Tool, TriggerPreset, TypedStep,
    WorkflowBuilder, agent, agent_registration, project, project_source, register, step,
    tool, typed_tool, workflow,
};
use agent360_sdk::Effect;
use agent360_sdk::prelude::Result;

/// Double a number.
#[tool(args)]
pub fn double(value: u32) -> u64 {
    u64::from(value) * 2
}

fn main() -> Result<()> {
    let source = ProjectSource::new("src/agent360_src/project.rs", "example");
    let _project = Project::builder("customer", source)
        .tool(double::register(), source)
        .memory(ProjectMemory::new("short", "primary").history(8), source);
    let _typed = Callable::<String, String>::step("draft").as_step("write", Effect::Pure);
    assert_eq!(double(4), 8);
    Ok(())
}
"""
    if len(sys.argv) == 1:
        example = example.replace("McpServerDefinition", "authoring::McpServer as Server").replace(
            "SandboxPolicy", "Sandbox"
        ).replace('ProjectMemory::new("short", "primary").history(8)',
                  'agent360_sdk::AgentMemory::new("primary").short_term(agent360_sdk::ShortTerm::history(8)).named("short")'
        ).replace("    Ok(())", """    let typed: agent360_sdk::authoring::Tool<_, u64> = double::definition();
    assert_eq!(typed.call(double::Arguments { value: 4 })?, 8);
    Ok(())""")
    main = package / "src/main.rs"
    main.write_text(example)
    flags = ["--quiet", "--offline", "--target-dir", root / "target"]
    subprocess.run(["cargo", "run", *flags], cwd=package, check=True)
    if len(sys.argv) == 1:
        for name in ("SandboxPolicy", "McpServerDefinition"):
            main.write_text(f"use agent360_sdk::{name}; fn main() {{}}")
            failure = subprocess.run(["cargo", "check", *flags], cwd=package,
                                     text=True, stderr=subprocess.PIPE)
            if failure.returncode == 0 or "E0432" not in failure.stderr or name not in failure.stderr:
                raise RuntimeError(f"expected the retired import {name} to be unresolved")
print("Checked public SDK imports, builder calls and local execution")
