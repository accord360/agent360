use agent360_sdk::sources::*;
use private_git::PrivateGit;
fn example() -> Reply<SourceHost> {
    let state = std::env::var_os("AGENT360_SOURCE_PROVIDER_STATE").ok_or(Failure::Denied)?;
    let mut host = SourceHost::new(
        "org".into(),
        "dev".into(),
        std::path::Path::new(&state),
        None,
    )?;
    let mut files = std::collections::BTreeMap::new();
    let mut grants = vec![];
    for (name, app) in [("gtm", "gtm-agents-demo"), ("coding", "coding-agents")] {
        let root = format!("apps/{name}");
        files.insert(
            format!("{root}/src/agent360_src/project.rs"),
            b"example".to_vec(),
        );
        grants.push(Allow {
            repository: "42".into(),
            project: agent360_sdk::workspace::ProjectBinding {
                id: name.into(),
                root,
                application: app.into(),
            },
            paths: vec![],
            evidence: None,
        });
    }
    files.insert("agent360.workspace.toml".into(),b"version=1\n[[projects]]\nid='gtm'\nroot='apps/gtm'\napplication='gtm-agents-demo'\n[[projects]]\nid='coding'\nroot='apps/coding'\napplication='coding-agents'\n".to_vec());
    let p = PrivateGit {
        version: VERSION,
        extension: false,
        revoked: Default::default(),
        commit: "a".repeat(40),
        files,
    };
    host.register(
        Grant {
            tenant: "org".into(),
            principal: "dev".into(),
            instance: "git".into(),
            installation: "engineering".into(),
            expires_ms: unix_time_ms() + 900_000,
            repositories: vec![Repository {
                id: "42".into(),
                locator: "org/mono".into(),
            }],
            local_apply: false,
            review: false,
        },
        grants,
        p,
    )?;
    Ok(host)
}
fn main() {
    serve_one(example)
}
