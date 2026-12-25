//! Source layout for a new Studio project. This module never initializes or changes Git.
use std::{fs, io, path::Path};

pub const COMPONENT_ROOT: &str = "src/agent360_src";
pub const GROUPS: [&str; 6] = [
    "agents",
    "agents/prompts",
    "workflows",
    "steps",
    "tools",
    "surfaces",
];

/// Prepare a new source tree in an existing checkout without replacing hand-written files.
/// The caller registers components and supplies their reviewed Studio map.
pub fn scaffold(root: &Path) -> io::Result<()> {
    let root = root.canonicalize()?;
    let src = root.join("src");
    if !src.try_exists()? {
        fs::create_dir(&src)?;
    }
    if src.canonicalize()? != src {
        return Err(io::Error::other("invalid SDK source directory"));
    }
    let tree = root.join(COMPONENT_ROOT);
    fs::create_dir(&tree)?;
    for group in GROUPS {
        fs::create_dir(tree.join(group))?;
    }
    validate(&root)
}

/// A nonstandard layout needs a reviewed mapping before Studio can write to it.
pub fn validate(root: &Path) -> io::Result<()> {
    let tree = root.canonicalize()?.join(COMPONENT_ROOT);
    for group in GROUPS {
        let path = tree.join(group);
        if !path.is_dir() || path.canonicalize()? != path {
            return Err(io::Error::other(
                "missing standard component directory or unsafe link",
            ));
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
    fs::remove_dir_all(root)
}
