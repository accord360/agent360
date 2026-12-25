pub(crate) mod gtm;
pub(crate) mod hr;
pub(crate) use gtm::{GroundedGtmProvider, GtmFixture};
pub(crate) use hr::HrFixture;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Defaults {
    pub gtm: usize,
    pub hr: usize,
}
pub(crate) fn defaults() -> agent360_sdk::Result<Defaults> {
    let values: Defaults = serde_json::from_str(include_str!("agent-defaults.json"))
        .map_err(|_| agent360_sdk::Error("invalid agent defaults".into()))?;
    if !(1..=8).contains(&values.gtm) || !(1..=8).contains(&values.hr) {
        return Err(agent360_sdk::Error(
            "agent call limits must be within 1..=8".into(),
        ));
    }
    Ok(values)
}

#[test]
fn agent_files_match_exports_and_studio_bindings() {
    use serde_json::{Value, json};
    use std::{collections::BTreeSet, fs, path::Path};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bindings: Value = serde_json::from_str(include_str!("../studio.bindings.json")).unwrap();
    let components = &bindings["components"];
    let mut files = BTreeSet::from(["prompts".to_owned()]);
    for agent in [gtm::gtm::metadata(), hr::hr::metadata()] {
        let name = agent.name;
        files.insert(format!("{name}.rs"));
        let source = format!("src/agents/{name}.rs");
        let prompt = format!("src/agents/prompts/{name}.md");
        assert!(root.join(&prompt).is_file());
        assert_eq!(components[format!("agent/{name}")], json!([source]));
        assert_eq!(components[format!("prompt/{name}")], json!([prompt]));
    }
    let actual = fs::read_dir(root.join("src/agents"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with('.'))
        .collect::<BTreeSet<_>>();
    assert_eq!(actual, files);
}
