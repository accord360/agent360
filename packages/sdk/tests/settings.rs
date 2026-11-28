use agent360_sdk::settings::{
    EnvField, Profile, Requirement, Resolution, SecretString, SettingOverrides, SettingsCatalog,
    manage_template, merge_template,
};
use std::collections::BTreeMap;

#[test]
fn resolves_override_and_default_with_conditional_fields() {
    let port = EnvField::new("APP_PORT", "Port number.", |text| text.parse::<u16>().ok())
        .with_default("3600");
    let retries = EnvField::new("APP_RETRIES", "Retry limit.", |text| {
        text.parse::<u8>().ok()
    })
    .with_default("3");
    let token = EnvField::secret("APP_TOKEN", "Remote token.", |text| {
        text.starts_with("token-")
    });
    let mut catalog = SettingsCatalog::default();
    catalog
        .declare("HTTP", &port, Requirement::Optional)
        .unwrap();
    catalog
        .declare("HTTP", &retries, Requirement::Optional)
        .unwrap();
    catalog
        .declare(
            "Remote",
            &token,
            Requirement::When {
                active: vec![],
                required: vec!["remote".into()],
                condition: "Required for remote mode.".into(),
            },
        )
        .unwrap();
    let values = BTreeMap::from([
        ("APP_PORT".into(), "6000".into()),
        ("APP_TOKEN".into(), "unused-invalid".into()),
    ]);
    let mut overrides = SettingOverrides::default();
    overrides.set(&port, 7000);
    let mut result = Resolution::default();
    let profile = Profile::default();
    catalog.resolve_fields(&profile, &values, &overrides, &mut result);
    let settings = result.finish().ok().unwrap();
    assert_eq!(settings.get(&port), Some(&7000));
    assert_eq!(settings.get(&retries), Some(&3));
    assert!(settings.get(&token).is_none());
    assert!(!catalog.discover(&profile).contains("APP_TOKEN"));
}

#[test]
fn groups_independent_errors_and_hides_secret_values() {
    let secret = EnvField::secret("APP_TOKEN", "API token.", |text| text.starts_with("token-"));
    let origin = EnvField::new("APP_ORIGIN", "Public origin.", |text| {
        text.starts_with("https://").then(|| text.to_owned())
    });
    let mut catalog = SettingsCatalog::default();
    catalog
        .declare("Z API", &secret, Requirement::Required)
        .unwrap();
    catalog
        .declare("A adapter", &origin, Requirement::Required)
        .unwrap();
    let mut overrides = SettingOverrides::default();
    overrides.set(&secret, SecretString::new("sensitive-invalid"));
    let values = BTreeMap::default();
    let mut result = Resolution::default();
    catalog.resolve_fields(&Profile::default(), &values, &overrides, &mut result);
    let error = result.finish().err().unwrap().to_string();
    assert!(error.find("APP_ORIGIN").unwrap() < error.find("APP_TOKEN").unwrap());
    assert!(!error.contains("sensitive-invalid"));
    assert_eq!(
        format!("{:?}", SecretString::new("real-secret")),
        "[redacted]"
    );
    assert!(
        catalog
            .declare("Another adapter", &secret, Requirement::Optional)
            .unwrap_err()
            .to_string()
            .contains("Z API and Another adapter")
    );
    let unsafe_default = EnvField::new("APP_VALUE", "Value.", |text| Some(text.to_owned()))
        .with_default("$(command)");
    assert!(
        catalog
            .declare("Template", &unsafe_default, Requirement::Optional)
            .is_err()
    );
}

#[test]
fn example_template_updates_only_the_generated_block() {
    let mut catalog = SettingsCatalog::default();
    let secret = EnvField::secret("APP_TOKEN", "API token.", |_| true);
    catalog
        .declare("API", &secret, Requirement::Required)
        .unwrap();
    let generated = catalog.render_template();
    assert!(generated.contains("# APP_TOKEN=\n"));
    let original = format!("# Compose notes\n{generated}# End notes\n");
    assert_eq!(merge_template(&original, &generated).unwrap(), original);

    let directory =
        std::env::temp_dir().join(format!("agent360-template-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let actual = directory.join(".env");
    let example = directory.join(".env.example");
    std::fs::write(&actual, "APP_TOKEN=private\n").unwrap();
    std::fs::write(&example, original.replace("# APP_TOKEN=", "# OLD_NAME=")).unwrap();
    assert!(manage_template(&actual, &generated, false).is_err());
    assert!(manage_template(&example, &generated, true).is_err());
    manage_template(&example, &generated, false).unwrap();
    manage_template(&example, &generated, true).unwrap();
    assert_eq!(std::fs::read_to_string(example).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(actual).unwrap(),
        "APP_TOKEN=private\n"
    );
    std::fs::remove_dir_all(directory).unwrap();
}
