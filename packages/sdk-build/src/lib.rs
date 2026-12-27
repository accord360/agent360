//! Cargo hook for Agent360 projects. Only explicit project imports create modules.
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, Error},
    path::Path,
};
use syn::UseTree;

fn digest(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for v in Sha256::digest(data) {
        write!(&mut text, "{v:02x}").unwrap();
    }
    text
}
type Digests = BTreeMap<String, String>;

fn walk(base: &Path, dir: &Path, hashes: &mut Digests) -> io::Result<()> {
    if dir.symlink_metadata()?.file_type().is_symlink() {
        return Err(Error::other("linked project source"));
    }
    for entry in fs::read_dir(dir)? {
        let item = entry?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| Error::other("expected UTF-8 project paths"))?;
        let kind = item.file_type()?;
        if kind.is_symlink() || name.contains(['\\', '\n', '\r']) {
            return Err(Error::other("unsafe project path"));
        }
        if name.starts_with('.') {
            continue;
        }
        let path = item.path();
        if kind.is_dir() {
            walk(base, &path, hashes)?;
        } else if kind.is_file() {
            let relative = path
                .strip_prefix(base)
                .unwrap()
                .to_str()
                .ok_or_else(|| Error::other("invalid path"))?
                .replace('\\', "/");
            hashes.insert(relative, digest(&fs::read(path)?));
        } else {
            return Err(Error::other("expected ordinary project files"));
        }
    }
    Ok(())
}

// A project imports super::family::module[::factory]. Never evaluate arbitrary
// source to infer a registration. Rust checks the selected factory's signature.
fn imports(
    tree: &UseTree,
    path: &mut Vec<String>,
    found: &mut BTreeSet<(String, String)>,
) -> io::Result<()> {
    if path.len() == 3 {
        if path[2] != "self" {
            found.insert((path[1].clone(), path[2].clone()));
        }
        return Ok(());
    }
    match tree {
        UseTree::Group(group) => {
            for node in &group.items {
                imports(node, path, found)?;
            }
        }
        UseTree::Glob(_) if !path.is_empty() => {
            return Err(Error::other(
                "use explicit component imports instead of globs",
            ));
        }
        UseTree::Path(p) => {
            let id = p.ident.to_string();
            if path.is_empty() && id != "super" {
                return Ok(());
            }
            path.push(id);
            imports(&p.tree, path, found)?;
            path.pop();
        }
        UseTree::Name(_) | UseTree::Rename(_) if path.len() == 2 => {
            let id = match tree {
                UseTree::Name(n) => &n.ident,
                UseTree::Rename(n) => &n.ident,
                _ => unreachable!(),
            };
            if id != "self" {
                found.insert((path[1].clone(), id.to_string()));
            }
        }
        _ => {}
    }
    Ok(())
}

fn generate(root: &Path) -> io::Result<(String, Digests)> {
    let root = root.canonicalize()?;
    for conflict in [
        "src/agent-defaults.json",
        "src/studio.json",
        "src/agent360_src.rs",
        "src/agent360_src/mod.rs",
    ] {
        if root.join(conflict).symlink_metadata().is_ok() {
            return Err(Error::other(format!("conflicting project file {conflict}")));
        }
    }
    let tree = root.join("src/agent360_src");
    if tree.canonicalize()? != tree {
        return Err(Error::other("linked project source root"));
    }
    let mut hashes = Digests::new();
    walk(&root, &tree, &mut hashes)?;
    let map = root.join("studio.bindings.json");
    let data = match map.symlink_metadata() {
        Ok(m) if m.is_file() => fs::read(map)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        _ => return Err(Error::other("invalid source manifest")),
    };
    hashes.insert("studio.bindings.json".into(), digest(&data));
    let project = tree.join("project.rs");
    let file =
        syn::parse_file(&fs::read_to_string(&project)?).map_err(|e| Error::other(e.to_string()))?;
    let mut found = BTreeSet::new();
    for item in &file.items {
        if let syn::Item::Use(u) = item {
            imports(&u.tree, &mut vec![], &mut found)?;
        }
    }
    let mut groups = BTreeMap::<String, String>::new();
    for (group, name) in found {
        let dir = tree.join(&group);
        let path = dir.join(format!("{name}.rs"));
        if group == "project"
            || name == "mod"
            || !path.is_file()
            || dir.join(&name).join("mod.rs").exists()
            || tree.join(format!("{group}.rs")).exists()
        {
            return Err(Error::other(format!(
                "missing or ambiguous component module {group}/{name}"
            )));
        }
        let out = groups.entry(group.clone()).or_default();
        out.push_str(&format!("#[path={path:?}] pub(crate) mod {name};\n"));
        if group == "agents" {
            out.push_str(&format!("const _:fn()->::agent360_sdk::Result<::agent360_sdk::authoring::Named<::agent360_sdk::LlmAgent>>={name}::{name}::definition;\n"));
        }
    }
    let mut code = format!("#[path={project:?}] pub(crate) mod project;\n");
    for (group, items) in groups {
        code.push_str(&format!("pub(crate) mod {group} {{\n{items}}}\n"));
    }
    Ok((code, hashes))
}

/// Standalone starter. Only paths inside the package contribute build evidence.
pub fn build() {
    build_in(
        ".",
        &[
            "Cargo.toml",
            "Cargo.lock",
            "src",
            "build.rs",
            "studio.bindings.json",
        ],
    );
}

/// Use an explicit workspace root and the build's reviewed input set in a monorepo.
pub fn build_in(workspace: &str, inputs: &[&str]) {
    let root = Path::new(workspace);
    for input in
        inputs
            .iter()
            .copied()
            .chain([".git/HEAD", ".git/index", ".git/refs", ".git/packed-refs"])
    {
        let path = root.join(input);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=studio.bindings.json");
    let (code, hashes) = generate(Path::new(&env::var_os("CARGO_MANIFEST_DIR").unwrap()))
        .expect("invalid Agent360 project");
    let out = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&out);
    fs::write(out.join("agent360_modules.rs"), code).unwrap();
    fs::write(
        out.join("digests.json"),
        serde_json::to_vec(&hashes).unwrap(),
    )
    .unwrap();
    println!(
        "cargo:rustc-env=AGENT360_GIT_EVIDENCE={}",
        agent360_core::catalog::git::checkout::capture(root, inputs)
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_sources_only_and_incremental_evidence() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "sdk-hook-{}-{}",
            std::process::id(),
            agent360_core::unix_time_ms()
        ));
        fs::create_dir(&dir)?;
        let root = dir.as_path();
        let tree = root.join("src/agent360_src");
        let project = tree.join("project.rs");
        let a = tree.join("agents/alpha.rs");
        fs::create_dir_all(tree.join("agents/prompts"))?;
        fs::write(&project, "use super::agents::alpha::alpha;")?;
        assert!(generate(root).is_err());
        fs::write(&a, "")?;
        let first = generate(root)?;
        assert_eq!(first, generate(root)?);
        fs::write(
            tree.join("agents/ignored.rs"),
            "compile_error!(\"do not include\");",
        )?;
        fs::write(tree.join("agents/prompts/a.md"), "changed")?;
        let second = generate(root)?;
        assert_eq!(first.0, second.0);
        assert_ne!(first.1, second.1);
        fs::rename(&a, tree.join("agents/beta.rs"))?;
        assert!(generate(root).is_err());
        fs::write(&project, "use super::agents::beta::beta;")?;
        assert!(generate(root)?.0.contains("mod beta;"));
        fs::create_dir_all(tree.join("agents/beta"))?;
        fs::write(tree.join("agents/beta/mod.rs"), "")?;
        assert!(generate(root).is_err());
        fs::write(&project, "use super::agents::*;")?;
        assert!(generate(root).is_err());
        fs::write(&project, "")?;
        assert!(!generate(root)?.0.contains("agents"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&project, &a)?;
            assert!(generate(root).is_err());
        }
        fs::remove_dir_all(root)
    }
}
