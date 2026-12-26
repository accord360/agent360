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
    let mut data = files();
    if std::env::var("AGENT360_SOURCE_PROVIDER_REVIEW_FIXTURE").as_deref() == Ok("yes") {
        let file = "src/agent360_src/agents/prompts/sample.md";
        let path = "apps/gtm/studio.bindings.json";
        let mut idx: serde_json::Value = serde_json::from_slice(&data[path]).unwrap();
        idx["components"]["prompt/sample"] = serde_json::json!([file]);
        idx["writers"] = serde_json::json!({"prompt/sample":"markdown"});
        data.insert(path.into(), serde_json::to_vec(&idx).unwrap());
        data.insert(format!("apps/gtm/{file}"), b"Sample instructions".to_vec());
        let g = grant();
        let scope = ReviewScope {
            tenant: g.tenant.clone(),
            principal: g.principal.clone(),
            instance: g.instance.clone(),
            installation: g.installation.clone(),
            repository: g.repositories[0].clone(),
            project: "gtm".into(),
            root: "apps/gtm".into(),
            target: "main".into(),
        };
        let projects = attest(&g, "private", &pin, &data);
        host.register(
            g,
            projects,
            WithReviews(
                PrivateGit {
                    files: data,
                    commit: pin,
                    ..private()
                },
                OfflineReview(dir),
            ),
        )?;
        host.enable_reviews(ReviewPolicy {
            scope,
            hosting: Hosting::SelfHosted,
            owners: ["prompt/sample".into()].into(),
            checks: vec![],
        })?;
        return Ok(host);
    }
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

// Explicit opt-in for offline Studio integration tests. No network or Git writes.
struct OfflineReview(std::path::PathBuf);
impl ReviewExtension for OfflineReview {
    fn support(&self) -> ReviewSupport {
        ReviewSupport {
            expected_head: true,
            reconciliation: true,
            verified_events: false,
        }
    }
    fn write(&self, c: &ReviewContext<'_>, p: &ReviewPatch) -> Reply<ObjectId> {
        c.check()?;
        check(
            p.files.len() == 1
                && p.files
                    .contains_key("apps/gtm/src/agent360_src/agents/prompts/sample.md"),
        )?;
        Ok(ObjectId(agent360_sdk::git::digest(p).unwrap()[..40].into()))
    }
    fn find(&self, c: &ReviewContext<'_>) -> Reply<Option<RemoteReview>> {
        c.check()?;
        let path = self.0.join(c.branch.replace('/', "-"));
        if !path.exists() {
            return Ok(None);
        }
        Ok(Some(
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
        ))
    }
    fn open(&self, c: &ReviewContext<'_>, head: &ObjectId) -> Reply<RemoteReview> {
        c.check()?;
        let pr = RemoteReview {
            id: "135".into(),
            state: ReviewState::Open,
            head: head.clone(),
            merged: None,
        };
        std::fs::write(
            self.0.join(c.branch.replace('/', "-")),
            serde_json::to_vec(&pr).unwrap(),
        )
        .unwrap();
        Ok(pr)
    }
}
