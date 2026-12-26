//! Supply a transport to the checked SDK pipeline without opening a port here.
use agent360_sdk::{
    Error, Launcher, Result, ServerSettings, VerifiedCaller,
    api::http::{HeaderMap, IdentityVerifier},
    server::{Capabilities, HostAdapter, Router},
};

struct LocalHost;
impl HostAdapter for LocalHost {
    fn capabilities(&self) -> Capabilities {
        Capabilities::STANDARD
    }
    async fn serve(self, addr: std::net::SocketAddr, router: Router) -> Result<()> {
        agent360_sdk::server::DefaultHost.serve(addr, router).await
    }
}
struct Deny;
impl IdentityVerifier for Deny {
    fn verify(&self, _: &HeaderMap) -> Result<VerifiedCaller> {
        Err(Error("supply a trusted verifier".into()))
    }
}
pub async fn serve() -> Result<()> {
    Launcher::new(agent360_sdk::compiled_project!())
        .server(ServerSettings::local().authenticate(Deny))
        .serve_with(LocalHost)
        .await
}
fn main() -> Result<()> {
    let project = agent360_sdk::compiled_project!().verified()?;
    assert!(project.agent("analyst").is_ok());
    assert!(project.workflow("receipt").is_ok());
    Ok(())
}
#[test]
fn verified_project_loads_without_a_listener() -> Result<()> {
    main()
}
