//! Module wiring for the example's components. The host registers them in application.rs.
pub(crate) mod agents {
    pub(crate) mod gtm;
    pub(crate) mod hr;

    pub(crate) use gtm::{GroundedGtmProvider, GtmFixture};
    pub(crate) use hr::HrFixture;
}

pub(crate) mod workflows {
    pub(crate) mod gtm;
    pub(crate) mod hr;
    pub(crate) mod notifications;
    pub(crate) mod pipeline;
    pub(crate) mod showcase;
}

mod steps {
    mod generate_response;
    mod legacy;

    pub(super) use generate_response::generate_response;
    pub(super) use legacy::answer as legacy_answer;
}

pub(crate) mod tools {
    #[path = "qualify_lead.rs"]
    mod handlers;

    pub(crate) use handlers::{LeadInput, qualify_lead};
}

mod surfaces {
    mod slack;
    mod web;

    pub(super) use slack::slack;
    pub(super) use web::web;
}

#[test]
fn component_folders_match_exports_and_studio_bindings() {
    use serde_json::{Value, json};
    use std::{collections::BTreeSet, fs, path::Path};

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let bindings: Value = serde_json::from_str(include_str!("../studio.bindings.json")).unwrap();
    let components = &bindings["components"];
    let mut files = BTreeSet::from(["prompts".to_owned()]);
    for agent in [agents::gtm::gtm::metadata(), agents::hr::hr::metadata()] {
        let name = agent.name;
        files.insert(format!("{name}.rs"));
        let source = format!("src/agent360_src/agents/{name}.rs");
        let prompt = format!("src/agent360_src/agents/prompts/{name}.md");
        assert!(root.join(&prompt).is_file());
        assert_eq!(components[format!("agent/{name}")], json!([source]));
        assert_eq!(components[format!("prompt/{name}")], json!([prompt]));
    }
    fn entries(path: &Path) -> BTreeSet<String> {
        fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| !name.starts_with('.'))
            .collect()
    }
    let components_dir = root.join("src/agent360_src");
    assert_eq!(entries(&components_dir.join("agents")), files);
    let folders = ["agents", "steps", "surfaces", "tools", "workflows"];
    assert_eq!(entries(&components_dir), folders.map(str::to_owned).into());
    for folder in folders {
        assert!(!components_dir.join(folder).join("mod.rs").exists());
    }
}
