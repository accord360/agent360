//! Embed the reviewed source index and digests, without shipping a filesystem
//! reader, private runtime settings or executable source text through Studio.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs, path::Path};

fn walk(root: &Path, files: &mut BTreeMap<String, String>) {
    for child in fs::read_dir(root).unwrap() {
        let child = child.unwrap();
        let path = child.path();
        let name = child.file_name().into_string().unwrap();
        if name.starts_with('.') {
            continue;
        }
        let kind = child.file_type().unwrap();
        assert!(!kind.is_symlink(), "linked project source");
        if kind.is_dir() {
            walk(&path, files);
            continue;
        }
        assert!(kind.is_file());
        let relative = path.to_str().unwrap().replace('\\', "/");
        if relative.contains("/agents/") && !relative.contains("/prompts/") {
            let text = fs::read_to_string(&path).unwrap();
            assert!(
                text.contains("pub(crate) fn agent() -> ProjectAgent") && name.ends_with(".rs"),
                "agent file must export an agent"
            );
        }
        files.insert(relative, digest(fs::read(path).unwrap()));
    }
}
fn digest(bytes: impl AsRef<[u8]>) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in Sha256::digest(bytes) {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}
#[path = "../../../packages/core/src/catalog/git/checkout.rs"]
mod checkout;
fn main() {
    let root = Path::new("../../..");
    let inputs = [
        "Cargo.toml",
        "Cargo.lock",
        "packages",
        "apps/examples/gtm-agents",
        ".cargo",
        "rust-toolchain.toml",
        "agent360.workspace.json",
    ];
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
    println!(
        "cargo:rustc-env=AGENT360_GIT_EVIDENCE={}",
        checkout::capture(root, &inputs)
    );
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=studio.bindings.json");
    for old in ["src/agent-defaults.json", "src/studio.json"] {
        assert!(
            !Path::new(old).exists(),
            "conflicting legacy defaults at {old}. Review and migrate them before building"
        );
    }
    let mut hashes = BTreeMap::new();
    walk(Path::new("src/agent360_src"), &mut hashes);
    let map = fs::read("studio.bindings.json").unwrap_or_default();
    hashes.insert("studio.bindings.json".into(), digest(&map));
    let registry: Value = serde_json::from_slice(
        &fs::read("src/agent360_src/triggers/trigger-sources.json").unwrap(),
    )
    .unwrap();
    let mut triggers = String::from("&[\n");
    for (id, path) in registry["sources"].as_object().unwrap() {
        let file = path.as_str().unwrap();
        assert!(
            hashes.contains_key(file) && file == format!("src/agent360_src/triggers/{id}.json")
        );
        triggers.push_str(&format!("({id:?},{file:?},include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/\",{file:?}))),\n"));
    }
    triggers.push(']');
    let out = env::var_os("OUT_DIR").unwrap();
    for (file, bytes) in [
        ("digests.json", serde_json::to_vec(&hashes).unwrap()),
        ("trigger_inputs.rs", triggers.into_bytes()),
    ] {
        fs::write(Path::new(&out).join(file), bytes).unwrap();
    }
}
