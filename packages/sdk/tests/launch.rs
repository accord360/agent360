use agent360_sdk::MemoryRunStore;
use agent360_sdk::{ApplicationDefinition, Component, IdentityPolicy, SlackAgent, StorageServices};
use agent360_sdk::{
    Trigger, VerifiedCaller,
    settings::{Configured, EnvField, Environment, Requirement, SettingOverrides},
};
use std::{cell::Cell, collections::BTreeMap, ffi::OsString, rc::Rc, sync::Arc};

fn run(
    definition: ApplicationDefinition,
    args: &[&str],
    vars: &dyn Environment,
) -> agent360_sdk::Result<()> {
    definition.run_with(
        args.iter().map(|arg| (*arg).into()).collect(),
        vars,
        SettingOverrides::default(),
    )
}

struct NoReads;
impl Environment for NoReads {
    fn get(&self, _: &str) -> Option<OsString> {
        panic!("discovery or template generation read the process environment");
    }
}

#[test]
fn declaration_discovery_has_no_startup_side_effects() {
    for args in [
        &[
            "discover-env",
            "--storage",
            "postgres",
            "--slack-mode",
            "socket",
        ][..],
        &["env-example"][..],
    ] {
        let definition = ApplicationDefinition::new("test-app", |_, _| {
            panic!("created application during discovery")
        })
        .with_slack(vec![SlackAgent::new("sales", "sales-slack")]);
        run(definition.with_environment_prefix("DEMO_"), args, &NoReads).unwrap();
    }
}

#[test]
fn preflight_reports_all_settings_errors_before_touching_storage() {
    let token = EnvField::secret("COMPONENT_ACCESS_TOKEN", "Component token.", |value| {
        value.starts_with("expected-")
    });
    let built = Rc::new(Cell::new(false));
    let flag = built.clone();
    let mut definition = ApplicationDefinition::new("test-app", move |_, _| {
        flag.set(true);
        Ok(())
    });
    definition
        .settings()
        .declare("Tool", &token, Requirement::Required)
        .unwrap();
    let identity = IdentityPolicy::new().with_local_caller(VerifiedCaller::new("caller").unwrap());
    let directory = std::env::temp_dir().join(format!("agent360-preflight-{}", std::process::id()));
    let path = directory.join("should-not-exist.sqlite");
    let values = BTreeMap::from([
        ("DEMO_DB".into(), path.to_string_lossy().into_owned()),
        ("DEMO_POSTGRES_HOST".into(), "localhost".into()),
        ("COMPONENT_ACCESS_TOKEN".into(), "invalid-sensitive".into()),
    ]);
    let error = run(
        definition
            .with_environment_prefix("DEMO_")
            .with_identity(identity),
        &["start-cli", "help"],
        &values,
    )
    .unwrap_err();
    let error = error.to_string();
    assert!(error.contains("choose either PostgreSQL or SQLite"));
    assert!(error.contains("COMPONENT_ACCESS_TOKEN"));
    assert!(!error.contains("invalid-sensitive"));
    assert!(!directory.exists());
    assert!(!built.get());
}

#[test]
fn injects_typed_component_settings_with_host_storage() {
    let setting = EnvField::new("CUSTOM_PRIORITY", "Priority.", |text| {
        text.parse::<u8>().ok()
    });
    let field = setting.clone();
    let seen = Rc::new(Cell::new(0));
    let observed = seen.clone();
    let component = Configured::new(
        move |catalog| catalog.declare("Custom trigger", &field, Requirement::Required),
        move |values| values.require(&setting).copied(),
        move |priority| {
            observed.set(priority);
            Ok(Component::Trigger("custom".into(), Trigger::Webhook))
        },
    );
    let mut definition = ApplicationDefinition::new("test-app", |_, _| Ok(()));
    definition.with_component(component).unwrap();
    let services = StorageServices::shared(Arc::new(MemoryRunStore::default()), false);
    let identity = IdentityPolicy::new().with_local_caller(VerifiedCaller::new("caller").unwrap());
    let values = BTreeMap::from([
        ("CUSTOM_PRIORITY".into(), "8".into()),
        (
            "DEMO_POSTGRES_HOST".into(),
            "invalid value ignored with supplied storage".into(),
        ),
    ]);
    run(
        definition
            .with_environment_prefix("DEMO_")
            .with_identity(identity)
            .with_storage(services),
        &["start-cli", "list", "triggers"],
        &values,
    )
    .unwrap();
    assert_eq!(seen.get(), 8);
}

#[test]
fn linking_cannot_bypass_the_host_policy() {
    let definition =
        ApplicationDefinition::new("demo", |_, _| panic!("unauthorized link built app"))
            .with_slack(vec![SlackAgent::new("sales", "slack")]);
    let identity = IdentityPolicy::new().with_slack_link_policy(|_, _| {
        Err(agent360_sdk::Error("membership not authorized".into()))
    });
    let env = BTreeMap::default();
    let error = run(
        definition
            .with_environment_prefix("DEMO_")
            .with_identity(identity),
        &["link-slack-user", "U0123"],
        &env,
    )
    .unwrap_err();
    assert!(error.to_string().contains("membership not authorized"));
}

#[test]
fn agent_channel_permission_does_not_enable_slack_transport() {
    let caller = VerifiedCaller::new("channel-owner").unwrap();
    let definition = ApplicationDefinition::new("channel-app", |_, config| {
        config
            .surfaces
            .push(("slack".into(), agent360_sdk::ChatSurface::Slack));
        // The policy permits Slack, but no SlackAgent connection is enabled by the host.
        config.agents.push(agent360_sdk::AgentRegistration::owned(
            "agent",
            agent360_sdk::Agent::new("Agent", "Answer", "fixture").with_policy(
                agent360_sdk::AgentPolicy {
                    surfaces: ["slack".to_owned()].into_iter().collect(),
                    ..Default::default()
                },
            ),
            Arc::new(NeverCalledProvider),
            vec![],
        ));
        Ok(())
    })
    .with_identity(IdentityPolicy::new().with_local_caller(caller));
    run(
        definition,
        &["start-cli", "list", "agents"],
        &BTreeMap::<String, String>::new(),
    )
    .unwrap();
}

struct NeverCalledProvider;
impl agent360_sdk::ModelProvider for NeverCalledProvider {
    fn complete(
        &self,
        _: &agent360_sdk::ModelRequest,
    ) -> agent360_sdk::ModelResult<agent360_sdk::ModelResponse> {
        panic!("channel permissions must not start a provider or transport")
    }
}
