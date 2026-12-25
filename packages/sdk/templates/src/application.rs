use crate::agent360_src::project::project;
use agent360_sdk::{DiscoveryScope, Error, Host, MemoryRunStore, Result};
use std::{path::Path, sync::Arc};

pub fn run() -> Result<()> {
    let project = project()?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let command = std::env::args().nth(1);
    if command.as_deref() == Some("generate") {
        return project.generate_sources(root);
    }
    let config = project.verified_config(root, Arc::new(MemoryRunStore::default()))?;
    let host = Host::from_config(config)?;
    let app = host.application();
    match command.as_deref() {
        Some("check") => {
            let manifest = app
                .source_manifest()?
                .ok_or_else(|| Error("missing sources".into()))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&manifest).map_err(|e| Error(e.to_string()))?
            );
        }
        None => {
            let registry = host.registry(DiscoveryScope::All);
            registry.resolve("tool/double")?;
            assert!(registry.resolve("agent/unregistered").is_err());
            assert_eq!(app.invoke("analyst", "double 21")?, "42");
            assert_eq!(
                app.invoke("reader", "double 21").unwrap_err().0,
                "tool unavailable"
            );
            println!("analyst returned 42, reader denied");
        }
        _ => return Err(Error("expected generate, check or no argument".into())),
    }
    Ok(())
}
