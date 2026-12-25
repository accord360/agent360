//! Create a standalone offline SDK project without initializing Git.
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let root = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| io::Error::other("expected a new project directory"))?,
    );
    fs::create_dir(&root)?;
    agent360_sdk::project::scaffold(&root)?;
    fs::write(
        root.join("Cargo.toml"),
        format!(
            r#"[package]
name = "agent360-starter"
version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
agent360-sdk = {{ path = {} }}
serde_json = "1"
"#,
            serde_json::to_string(env!("CARGO_MANIFEST_DIR"))?
        ),
    )?;
    fs::write(
        root.join("src/main.rs"),
        include_str!("../templates/src/main.rs"),
    )?;
    fs::write(
        root.join("src/application.rs"),
        include_str!("../templates/src/application.rs"),
    )
}
