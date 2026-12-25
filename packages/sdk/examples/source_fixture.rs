//! Offline Studio/CLI contract tests only. Never deploy this fixture host.
#[path = "../tests/support/connector.rs"]
mod connector;
use agent360_sdk::sources::*;
use connector::*;
fn build() -> Reply<SourceHost> {
    let dir = std::path::PathBuf::from(
        std::env::var_os("AGENT360_SOURCE_PROVIDER_FIXTURE").ok_or(Failure::Denied)?,
    );
    let pin = std::env::var("AGENT360_SOURCE_PROVIDER_PIN").map_err(|_| Failure::Invalid)?;
    let mut host = SourceHost::new(
        "org".into(),
        "dev".into(),
        &dir.join("session.sqlite"),
        None,
    )?;
    let data = files();
    for api in [Cloud::GitHub, Cloud::Bitbucket, Cloud::Azure] {
        let (mut g, provider, _, _) = cloud_fixture(api, data.clone(), pin.clone());
        g.instance = provider.describe().key;
        let projects = allowed(&g);
        host.register(g, projects, provider)?;
    }
    let mut g = grant();
    g.instance = "local".into();
    let local = Local::open(&dir.join("repo"))?;
    g.repositories[0].id = local.identity().to_owned();
    let projects = allowed(&g);
    host.register(g, projects, local)?;
    let g = grant();
    let projects = allowed(&g);
    host.register(
        g,
        projects,
        PrivateGit {
            files: data,
            commit: pin,
            ..private()
        },
    )?;
    Ok(host)
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("fixture") {
        println!("{}", serde_json::to_string(&files()).unwrap());
    } else {
        serve_one(build)
    }
}
