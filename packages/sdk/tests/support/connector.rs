#[path = "../../examples/custom-source/src/lib.rs"]
mod customer;
use agent360_sdk::sources::*;
pub use customer::PrivateGit;
pub fn grant() -> Grant {
    Grant {
        tenant: "org".into(),
        principal: "dev".into(),
        instance: "git".into(),
        installation: "engineering".into(),
        expires_ms: unix_time_ms() + 120000,
        repositories: vec![Repository {
            id: "42".into(),
            locator: "org/mono".into(),
        }],
        local_apply: true,
        review: true,
    }
}
pub fn private() -> PrivateGit {
    PrivateGit {
        files: [("project.rs".into(), b"example".to_vec())].into(),
        commit: "a".repeat(40),
        version: VERSION,
        revoked: Default::default(),
        extension: false,
    }
}
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
pub fn files() -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    files.insert(
        "agent360.workspace.toml".into(),
        br#"version=1
[[projects]]
id="gtm"
root="apps/gtm"
application="gtm-agents-demo"
[[projects]]
id="coding"
root="apps/coding"
application="coding-agents"
"#
        .to_vec(),
    );
    for (root, app) in [
        ("apps/gtm", "gtm-agents-demo"),
        ("apps/coding", "coding-agents"),
    ] {
        let mut components = BTreeMap::from([(
            format!("application/{app}"),
            vec!["src/agent360_src/project.rs".to_owned()],
        )]);
        if root == "apps/gtm" {
            for key in [
                "table/leads",
                "table/lead_qualifications",
                "workspace/lead-reports",
                "sandbox/report-builder",
            ] {
                let p = format!("src/agent360_src/{key}.rs");
                components.insert(key.into(), vec![p.clone()]);
                files.insert(
                    format!("{root}/{p}"),
                    b"compile_error!(\"never run\");".to_vec(),
                );
            }
        }
        files.insert(
            format!("{root}/studio.bindings.json"),
            json!({"version":2,"project":app,"components":components})
                .to_string()
                .into_bytes(),
        );
        files.insert(
            format!("{root}/src/agent360_src/project.rs"),
            b"example".to_vec(),
        );
    }
    files
}
struct Fixture {
    api: Cloud,
    sha: String,
    files: BTreeMap<String, Vec<u8>>,
    deny: Arc<AtomicBool>,
    moved: Arc<AtomicBool>,
}
impl Transport for Fixture {
    fn get(&self, url: &str, raw: bool) -> Reply<Response> {
        if self.deny.load(Ordering::Acquire) {
            return Err(Failure::Denied);
        }
        let sha = self.sha.clone();
        let head = if self.moved.load(Ordering::Acquire) {
            "c".repeat(40)
        } else {
            sha.clone()
        };
        let tree = "b".repeat(40);
        let mut continuation = None;
        let blob = |n: usize| format!("{:040x}", n + 1);
        let content = |path: &str| String::from_utf8(self.files[path].clone()).unwrap();
        let v = match self.api {
            Cloud::GitHub => {
                if url.contains("/installation/repositories?") {
                    json!({"repositories":[{"id":42,"full_name":"engineering/mono"}]})
                } else if url.contains("/branches?") {
                    json!([{"name":"main","commit":{"sha":head}},{"name":"preview","commit":{"sha":sha}}])
                } else if url.ends_with(&format!("/git/commits/{sha}")) {
                    json!({"sha":sha,"tree":{"sha":tree}})
                } else if url.ends_with(&format!("/git/trees/{tree}?recursive=1")) {
                    json!({"sha":tree,"truncated":false,"tree":self.files.keys().enumerate().map(|(n,p)|json!({"type":"blob","mode":"100644","path":p,"sha":blob(n)})).collect::<Vec<_>>()})
                } else {
                    let n = usize::from_str_radix(url.rsplit('/').next().unwrap(), 16).unwrap();
                    let bytes = self.files.values().nth(n - 1).unwrap();
                    use base64::{Engine, engine::general_purpose::STANDARD};
                    json!({"sha":blob(n-1),"encoding":"base64","content":STANDARD.encode(bytes)})
                }
            }
            Cloud::Bitbucket => {
                if url.contains("/refs/branches?") {
                    if url.ends_with("page=1") {
                        json!({"values":[{"name":"main","target":{"hash":head}}],"next":"https://api.bitbucket.org/2.0/repositories/engineering/mono/refs/branches?page=2"})
                    } else {
                        json!({"values":[{"name":"preview","target":{"hash":sha}}]})
                    }
                } else if url.contains(&format!("/src/{sha}/?")) {
                    json!({"values":self.files.keys().map(|p|json!({"type":"commit_file","attributes":[],"path":p,"commit":{"hash":sha}})).collect::<Vec<_>>()})
                } else if raw {
                    let path = url.split_once(&format!("/src/{sha}/")).unwrap().1;
                    return Ok(Response {
                        body: self.files[path].clone(),
                        continuation: None,
                    });
                } else {
                    json!({"uuid":"{42}","workspace":{"slug":"engineering"},"full_name":"engineering/mono"})
                }
            }
            Cloud::Azure => {
                assert!(url.starts_with(
                    "https://dev.azure.com/engineering/project/_apis/git/repositories/42"
                ));
                if url.contains("/refs?") {
                    if url.contains("continuationToken=next") {
                        json!({"value":[{"name":"refs/heads/preview","objectId":sha}]})
                    } else {
                        continuation = Some("next".into());
                        json!({"value":[{"name":"refs/heads/main","objectId":head}]})
                    }
                } else if url.contains("/items?path=/&") {
                    json!({"commitId":sha,"objectId":tree,"gitObjectType":"tree"})
                } else if url.contains("/trees/") {
                    json!({"treeId":tree,"treeEntries":self.files.keys().enumerate().map(|(n,p)|json!({"gitObjectType":"blob","mode":"100644","relativePath":p,"objectId":blob(n)})).collect::<Vec<_>>()})
                } else if url.contains("/items?path=/") {
                    assert!(url.contains(&format!("versionDescriptor.version={sha}")));
                    let p = url
                        .split_once("path=/")
                        .unwrap()
                        .1
                        .split('&')
                        .next()
                        .unwrap();
                    json!({"content":content(p),"objectId":blob(self.files.keys().position(|k|k==p).unwrap()),"path":format!("/{p}"),"gitObjectType":"blob","commitId":sha})
                } else {
                    json!({"id":"42","project":{"id":"project"},"name":"mono"})
                }
            }
        };
        Ok(Response {
            body: v.to_string().into_bytes(),
            continuation,
        })
    }
}
pub fn cloud_fixture(
    api: Cloud,
    files: BTreeMap<String, Vec<u8>>,
    sha: String,
) -> (Grant, Hosted, Arc<AtomicBool>, Arc<AtomicBool>) {
    let mut g = grant();
    g.repositories[0].locator = if api == Cloud::Azure {
        "engineering/project/mono"
    } else {
        "engineering/mono"
    }
    .into();
    let deny = Arc::new(AtomicBool::new(false));
    let moved = Arc::new(AtomicBool::new(false));
    let p = Hosted::with_transport(
        api,
        g.installation.clone(),
        Fixture {
            api,
            files,
            sha,
            deny: deny.clone(),
            moved: moved.clone(),
        },
    );
    (g, p, deny, moved)
}

pub fn allowed(g: &Grant) -> Vec<Allow> {
    [("gtm", "gtm-agents-demo"), ("coding", "coding-agents")]
        .into_iter()
        .map(|(id, app)| Allow {
            repository: g.repositories[0].id.clone(),
            project: agent360_sdk::workspace::ProjectBinding {
                id: id.into(),
                root: format!("apps/{id}"),
                application: app.into(),
            },
            paths: vec![],
            evidence: None,
        })
        .collect()
}

#[allow(dead_code)]
pub fn attest(
    g: &Grant,
    kind: &str,
    pin: &str,
    files: &std::collections::BTreeMap<String, Vec<u8>>,
) -> Vec<Allow> {
    use sha2::{Digest, Sha256};
    let mut policy = allowed(g);
    for a in &mut policy {
        let digest = |p: &str| {
            use std::fmt::Write;
            let mut out = String::new();
            for byte in Sha256::digest(&files[&format!("{}/{p}", a.project.root)]) {
                write!(out, "{byte:02x}").unwrap()
            }
            out
        };
        a.evidence = Some(Evidence {
            identity: Identity {
                tenant: g.tenant.clone(),
                provider: kind.into(),
                instance: g.instance.clone(),
                installation: g.installation.clone(),
                repository: a.repository.clone(),
                project: a.project.clone(),
            },
            commit: ObjectId(pin.into()),
            entry_digest: digest("src/agent360_src/project.rs"),
            index_digest: digest("studio.bindings.json"),
        });
    }
    policy
}

#[allow(dead_code)]
pub fn git(path: &std::path::Path, args: &[&str]) {
    assert!(
        std::process::Command::new("git")
            .current_dir(path)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null"
            ])
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[allow(dead_code)]
pub fn commit_fixture(
    path: &std::path::Path,
    assets: &std::collections::BTreeMap<String, Vec<u8>>,
) -> String {
    for (n, bytes) in assets {
        let p = path.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    git(path, &["init", "-b", "main"]);
    git(path, &["add", "."]);
    git(path, &["commit", "-m", "fixture"]);
    let output = std::process::Command::new("git")
        .current_dir(path)
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().into()
}
