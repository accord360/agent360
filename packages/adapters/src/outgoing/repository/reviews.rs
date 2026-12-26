//! Review clients use a different, short-lived credential from source discovery.
use super::*;
use Cloud::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

pub struct CloudReviews {
    api: Cloud,
    client: Hosted,
    auth: String,
    scope: ReviewScope,
    expires_ms: u64,
}
impl CloudReviews {
    pub fn new(api: Cloud, scope: ReviewScope, token: String, expires_ms: u64) -> Reply<Self> {
        let now = agent360_core::unix_time_ms();
        check(expires_ms > now && expires_ms - now <= 3_600_000 && token.len() <= 16384)?;
        let auth = match api {
            GitHub => format!(
                "Authorization: Basic {}",
                STANDARD.encode(format!("x-access-token:{token}"))
            ),
            Bitbucket | Azure => format!("Authorization: Bearer {token}"),
        };
        let client = Hosted::new(api, scope.installation.clone(), token)?;
        Ok(Self {
            api,
            client,
            scope,
            auth,
            expires_ms,
        })
    }
    fn base(&self, ctx: &ReviewContext<'_>) -> Reply<String> {
        ctx.check()?;
        if ctx.scope != &self.scope || agent360_core::unix_time_ms() >= self.expires_ms {
            return Err(Failure::Denied);
        }
        self.client
            .base(ctx.grant, &ctx.scope.repository, ctx.control)
    }
    fn parse(&self, v: &Value, ctx: &ReviewContext<'_>) -> Reply<RemoteReview> {
        let r = &ctx.scope.repository;
        let target = &ctx.scope.target;
        let text = |field: &Value| field.as_str().map(str::to_owned).ok_or(Failure::Invalid);
        let (id, head, state, merge) = match self.api {
            GitHub => {
                for side in ["head", "base"] {
                    check(
                        v[side]["repo"]["id"]
                            .as_u64()
                            .is_some_and(|id| id.to_string() == r.id),
                    )?;
                }
                check(v["head"]["ref"] == ctx.branch && v["base"]["ref"] == *target)?;
                (
                    &v["number"],
                    &v["head"]["sha"],
                    match v["state"].as_str() {
                        Some("open") => ReviewState::Open,
                        Some("closed") if v["merged_at"].is_string() => ReviewState::Merged,
                        Some("closed") => ReviewState::Closed,
                        _ => return Err(Failure::Invalid),
                    },
                    &v["merge_commit_sha"],
                )
            }
            Bitbucket => {
                for side in ["source", "destination"] {
                    check(text(&v[side]["repository"]["uuid"])?.trim_matches(['{', '}']) == r.id)?;
                }
                check(
                    v["source"]["branch"]["name"] == ctx.branch
                        && v["destination"]["branch"]["name"] == *target,
                )?;
                (
                    &v["id"],
                    &v["source"]["commit"]["hash"],
                    match v["state"].as_str() {
                        Some("OPEN") => ReviewState::Open,
                        Some("MERGED") => ReviewState::Merged,
                        Some("DECLINED" | "SUPERSEDED") => ReviewState::Closed,
                        _ => return Err(Failure::Invalid),
                    },
                    &v["merge_commit"]["hash"],
                )
            }
            Azure => {
                check(
                    v["repository"]["id"] == r.id
                        && v["forkSource"].is_null()
                        && v["sourceRefName"] == format!("refs/heads/{}", ctx.branch)
                        && v["targetRefName"] == format!("refs/heads/{target}"),
                )?;
                (
                    &v["pullRequestId"],
                    &v["lastMergeSourceCommit"]["commitId"],
                    match v["status"].as_str() {
                        Some("active") => ReviewState::Open,
                        Some("completed") => ReviewState::Merged,
                        Some("abandoned") => ReviewState::Closed,
                        _ => return Err(Failure::Invalid),
                    },
                    &v["lastMergeCommit"]["commitId"],
                )
            }
        };
        let review = RemoteReview {
            id: id
                .as_u64()
                .filter(|n| *n > 0)
                .ok_or(Failure::Invalid)?
                .to_string(),
            head: ObjectId(text(head)?),
            merged: if state == ReviewState::Merged {
                Some(ObjectId(text(merge)?))
            } else {
                None
            },
            state,
        };
        review.validate(&review.head)?;
        Ok(review)
    }
}
impl ReviewExtension for CloudReviews {
    fn support(&self) -> ReviewSupport {
        ReviewSupport {
            expected_head: true,
            reconciliation: true,
            verified_events: true,
        }
    }
    fn write(&self, ctx: &ReviewContext<'_>, patch: &ReviewPatch) -> Reply<ObjectId> {
        self.base(ctx)?;
        let repo = &ctx.scope.repository;
        self.client.lookup(ctx.grant, repo, ctx.control)?;
        let url = match self.api {
            GitHub => format!("https://github.com/{}.git", repo.locator),
            Bitbucket => format!("https://bitbucket.org/{}.git", repo.locator),
            Azure => {
                let (prefix, _) = repo.locator.rsplit_once('/').ok_or(Failure::Invalid)?;
                format!("https://dev.azure.com/{prefix}/_git/{}", repo.id)
            }
        };
        let mut limited = ctx.grant.clone();
        limited.expires_ms = limited.expires_ms.min(self.expires_ms);
        branch::write(
            &ReviewContext {
                grant: &limited,
                ..*ctx
            },
            patch,
            &url,
            &self.auth,
        )
    }
    fn find(&self, ctx: &ReviewContext<'_>) -> Reply<Option<RemoteReview>> {
        let base = self.base(ctx)?;
        let name = ctx.branch;
        let target = &ctx.scope.target;
        let url = match self.api {
            GitHub => {
                let owner = ctx
                    .scope
                    .repository
                    .locator
                    .split('/')
                    .next()
                    .ok_or(Failure::Invalid)?;
                format!("{base}/pulls?state=all&head={owner}:{name}&base={target}&per_page=2")
            }
            Bitbucket => format!(
                "{base}/pullrequests?state=OPEN&state=MERGED&state=DECLINED&state=SUPERSEDED&q=source.branch.name%3D%22{name}%22&pagelen=2"
            ),
            Azure => format!(
                "{base}/pullrequests?searchCriteria.status=all&searchCriteria.sourceRefName=refs/heads/{name}&searchCriteria.targetRefName=refs/heads/{target}&$top=2&api-version=7.1"
            ),
        };
        let (page, more) = self.client.json(ctx.control, &url)?;
        check(more.is_none() && page["next"].is_null())?;
        let matches = match self.api {
            GitHub => &page,
            Bitbucket => &page["values"],
            Azure => &page["value"],
        }
        .as_array()
        .ok_or(Failure::Invalid)?;
        check(matches.len() <= 1)?;
        matches.first().map(|v| self.parse(v, ctx)).transpose()
    }
    fn open(&self, ctx: &ReviewContext<'_>, head: &ObjectId) -> Reply<RemoteReview> {
        if let Some(existing) = self.find(ctx)? {
            existing.validate(head)?;
            return Ok(existing);
        }
        let title = format!("Review Agent360 changes for {}", ctx.scope.project);
        let name = ctx.branch;
        let target = &ctx.scope.target;
        let refs = self
            .client
            .refs(ctx.grant, &ctx.scope.repository, ctx.control)?;
        if !refs.iter().any(|r| r.name == name && r.commit == *head)
            || !refs
                .iter()
                .any(|r| r.name == *target && r.commit == *ctx.base)
        {
            return Err(Failure::Stale);
        }
        let base = self.base(ctx)?;
        let (url, body) = match self.api {
            GitHub => (
                format!("{base}/pulls"),
                json!({"title":title,"head":name,"base":target}),
            ),
            Bitbucket => (
                format!("{base}/pullrequests"),
                json!({"title":title,"source":{"branch":{"name":name}},"destination":{"branch":{"name":target}}}),
            ),
            Azure => (
                format!("{base}/pullrequests?api-version=7.1"),
                json!({"title":title,"sourceRefName":format!("refs/heads/{name}"),"targetRefName":format!("refs/heads/{target}")}),
            ),
        };
        let result = self.client.http.post(&url, &body)?;
        let review = self.parse(
            &serde_json::from_slice(&result.body).map_err(|_| Failure::Invalid)?,
            ctx,
        )?;
        review.validate(head)?;
        Ok(review)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    struct MockApi {
        api: Cloud,
        pr: Value,
        opened: Arc<AtomicBool>,
        head: String,
        branch: String,
    }
    impl Transport for MockApi {
        fn get(&self, url: &str, _: bool) -> Reply<Response> {
            let head = &self.head;
            let b = &self.branch;
            let key = if self.api == GitHub {
                "/pulls?"
            } else {
                "/pullrequests?"
            };
            let v = if url.contains(key) {
                assert!(url.contains(b));
                let rows = if self.opened.load(Ordering::Acquire) {
                    vec![&self.pr]
                } else {
                    vec![]
                };
                match self.api {
                    GitHub => json!(rows),
                    Azure => json!({"value":rows}),
                    Bitbucket => json!({"values":rows}),
                }
            } else {
                let base = "a".repeat(40);
                match self.api {
                    GitHub => {
                        json!([{"name":"main","commit":{"sha":base}},{"name":b,"commit":{"sha":head}}])
                    }
                    Azure => {
                        json!({"value":[{"name":"refs/heads/main","objectId":base},{"name":format!("refs/heads/{b}"),"objectId":head}]})
                    }
                    Bitbucket => {
                        json!({"values":[{"name":"main","target":{"hash":base}},{"name":b,"target":{"hash":head}}]})
                    }
                }
            };
            Ok(Response {
                body: v.to_string().into_bytes(),
                continuation: None,
            })
        }
        fn post(&self, url: &str, body: &Value) -> Reply<Response> {
            assert!(!self.opened.swap(true, Ordering::AcqRel));
            match self.api {
                GitHub => assert!(
                    url.ends_with("/pulls")
                        && body["base"] == "main"
                        && body["head"] == self.branch
                ),
                Azure => assert!(
                    url.ends_with("/pullrequests?api-version=7.1")
                        && body["targetRefName"] == "refs/heads/main"
                        && body["sourceRefName"] == format!("refs/heads/{}", self.branch)
                ),
                Bitbucket => assert!(
                    url.ends_with("/pullrequests")
                        && body["source"]["branch"]["name"] == self.branch
                        && body["destination"]["branch"]["name"] == "main"
                ),
            }
            Err(Failure::Unavailable)
        }
    }
    #[test]
    fn reconcile_lost_create_across_cloud_apis() -> Reply<()> {
        let head = ObjectId("b".repeat(40));
        let base = ObjectId("a".repeat(40));
        let branch = format!("agent360/{}", "c".repeat(64));
        let control = ExecutionControl::default();
        for api in [GitHub, Bitbucket, Azure] {
            let repository = Repository {
                id: "42".into(),
                locator: if api == Azure {
                    "org/project/mono"
                } else {
                    "org/mono"
                }
                .into(),
            };
            let expires_ms = agent360_core::unix_time_ms() + 60_000;
            let g = Grant {
                tenant: "tenant".into(),
                principal: "dev".into(),
                instance: "git".into(),
                installation: "org".into(),
                repositories: vec![repository.clone()],
                expires_ms,
                local_apply: false,
                review: true,
            };
            let scope = ReviewScope {
                tenant: g.tenant.clone(),
                principal: g.principal.clone(),
                instance: g.instance.clone(),
                installation: g.installation.clone(),
                repository,
                project: "gtm".into(),
                root: "apps/gtm".into(),
                target: "main".into(),
            };
            let pr = match api {
                GitHub => {
                    json!({"number":13,"head":{"ref":branch,"sha":head,"repo":{"id":42}},"base":{"ref":"main","repo":{"id":42}},"state":"open"})
                }
                Bitbucket => {
                    json!({"id":13,"source":{"branch":{"name":branch},"commit":{"hash":head},"repository":{"uuid":"{42}"}},"destination":{"branch":{"name":"main"},"repository":{"uuid":"{42}"}},"state":"OPEN"})
                }
                Azure => {
                    json!({"pullRequestId":13,"sourceRefName":format!("refs/heads/{branch}"),"targetRefName":"refs/heads/main","repository":{"id":"42"},"lastMergeSourceCommit":{"commitId":head},"status":"active"})
                }
            };
            let http = MockApi {
                api,
                pr,
                opened: Arc::default(),
                head: head.0.clone(),
                branch: branch.clone(),
            };
            let ext = CloudReviews {
                api,
                scope: scope.clone(),
                client: Hosted::with_transport(api, "org".into(), http),
                auth: String::new(),
                expires_ms,
            };
            let ctx = ReviewContext {
                scope: &scope,
                grant: &g,
                control: &control,
                base: &base,
                branch: &branch,
            };
            assert_eq!(ext.open(&ctx, &head), Err(Failure::Unavailable));
            assert_eq!(ext.open(&ctx, &head)?.id, "13");
            assert_eq!(ext.open(&ctx, &base), Err(Failure::Stale));
        }
        Ok(())
    }
}
