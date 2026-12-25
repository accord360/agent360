use super::*;
use agent360_sdk::settings::Environment;
use std::collections::BTreeMap;
#[test]
fn exported_settings_override_the_studio_fallback() {
    let mut process = BTreeMap::new();
    let file = || Some(SecretString::new("file-value"));
    let env = LocalEnvironment {
        process: &process,
        token: file(),
    };
    assert_eq!(env.get(STUDIO_TOKEN), Some("file-value".into()));
    assert_eq!(env.get("GEMINI_API_KEY"), None);
    process.insert(STUDIO_TOKEN.to_string(), "exported".into());
    let env = LocalEnvironment {
        process: &process,
        token: file(),
    };
    assert_eq!(env.get(STUDIO_TOKEN), Some("exported".into()));
}
