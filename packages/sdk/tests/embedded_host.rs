use agent360_sdk::{
    api::http::{HeaderMap, IdentityVerifier},
    launch::{BuildInputs, CompiledProject},
    server::{Capabilities, HostAdapter, Router},
    *,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

fn project() -> Result<Project> {
    let src = ProjectSource::new("src/agent360_src/project.rs", "inventory");
    let a = ProjectSource::new("src/agent360_src/agents/a.rs", "agent");
    let prompt = ProjectSource::new("src/agent360_src/agents/prompts/a.md", "test");
    let config = || {
        authoring::Named::new(
            "signals",
            src,
            Observability::new()
                .enabled(true)
                .metrics(observability::Bounded),
        )
    };
    let builder = config().select_observability(Project::builder("embedded", src))?;
    assert!(config().select_observability(builder).is_err());
    config()
        .select_observability(Project::builder("embedded", src))?
        .model("local", Model::new(prelude::EchoProvider, "fixture"), src)
        .agent(ProjectAgent::new("a", a, prompt, "local"))
        .build()
}
struct Auth;
impl IdentityVerifier for Auth {
    fn verify(&self, _: &HeaderMap) -> Result<VerifiedCaller> {
        Err(Error("untrusted".into()))
    }
}
struct Adapter {
    support: bool,
    served: Arc<AtomicUsize>,
    dropped: Arc<AtomicUsize>,
}
impl Drop for Adapter {
    fn drop(&mut self) {
        self.dropped.fetch_add(1, SeqCst);
    }
}
impl HostAdapter for Adapter {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            streaming: self.support,
            ..Capabilities::STANDARD
        }
    }
    async fn serve(self, _: std::net::SocketAddr, _: Router) -> Result<()> {
        assert!(Observability::new().enabled(true).start(true).is_err());
        self.served.fetch_add(1, SeqCst);
        Err(Error("test listener stopped".into()))
    }
}
#[tokio::test]
async fn verify_before_mount_and_drop_acquired_host_once() -> Result<()> {
    let hashes = Box::leak(
        serde_json::to_string(&project()?.source_index()?.digests)
            .unwrap()
            .into_boxed_str(),
    );
    for (support, inputs, admit) in [
        (false, &*hashes, false),
        (true, "{}", false),
        (true, hashes, true),
    ] {
        let served = Arc::new(AtomicUsize::new(0));
        let dropped = Arc::new(AtomicUsize::new(0));
        let host = Adapter {
            support,
            served: served.clone(),
            dropped: dropped.clone(),
        };
        let startup = CompiledProject::new(BuildInputs::embedded(".", inputs, "unknown"), project);
        let error = Launcher::new(startup)
            .server(ServerSettings::local().authenticate(Auth))
            .serve_with(host)
            .await
            .unwrap_err();
        assert_eq!(served.load(SeqCst), usize::from(admit), "{error}");
        assert_eq!(dropped.load(SeqCst), 1);
        drop(Observability::new().enabled(true).start(true)?);
    }
    Ok(())
}

#[test]
fn configured_launch_validates_effective_listener_and_identity_before_startup() -> Result<()> {
    use agent360_sdk::launch::ProjectSettings;
    let hashes = Box::leak(
        serde_json::to_string(&project()?.source_index()?.digests)
            .unwrap()
            .into_boxed_str(),
    );
    let inputs = BuildInputs::embedded(".", hashes, "unknown");
    let settings = || {
        ProjectSettings::from_project("embedded", project)
            .identity(IdentityPolicy::new().with_api_verifier(Arc::new(Auth)))
    };
    let error = settings()
        .server(ServerSettings::local())
        .run(inputs, vec!["start-api".into(), "0.0.0.0:3619".into()])
        .unwrap_err();
    assert!(error.0.contains("server configuration"), "{error}");
    let error = settings()
        .server(ServerSettings::local().authenticate(Auth))
        .run(inputs, vec!["start-api".into()])
        .unwrap_err();
    assert!(error.0.contains("authentication once"), "{error}");
    let error = ProjectSettings::from_project("unrelated", project)
        .run(inputs, vec!["start-cli".into(), "help".into()])
        .unwrap_err();
    assert!(error.0.contains("wrong compiled project"));
    Ok(())
}
