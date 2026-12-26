use super::*;

/// Values come from verified connector configuration, never from an HTTP request.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReviewScope {
    pub tenant: String,
    pub principal: String,
    pub instance: String,
    pub installation: String,
    pub repository: Repository,
    pub project: String,
    pub root: String,
    pub target: String,
}
impl ReviewScope {
    pub fn authorize(&self, g: &Grant, c: &ExecutionControl) -> Reply<()> {
        g.check(c)?;
        g.permits(&self.repository)?;
        if !g.review
            || g.tenant != self.tenant
            || g.principal != self.principal
            || g.instance != self.instance
            || g.installation != self.installation
            || !name(&self.project)
            || !(self.root == "." || safe_path(&self.root))
            || !safe_path(&self.target)
            || self.target.starts_with("agent360/")
        {
            return Err(Failure::Denied);
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ReviewPatch {
    pub files: BTreeMap<String, String>,
    pub created_ms: u64,
    pub expected: Option<ObjectId>,
}
/// Only the connector constructs contexts. The target cannot be selected by the patch.
pub struct ReviewContext<'a> {
    pub scope: &'a ReviewScope,
    pub grant: &'a Grant,
    pub base: &'a ObjectId,
    pub branch: &'a str,
    pub control: &'a ExecutionControl,
}
impl ReviewContext<'_> {
    pub fn check(&self) -> Reply<()> {
        self.scope.authorize(self.grant, self.control)?;
        self.base.format()?;
        check(
            self.branch
                .strip_prefix("agent360/")
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                && self.branch != self.scope.target,
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewState {
    Open,
    Merged,
    Closed,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RemoteReview {
    pub id: String,
    pub head: ObjectId,
    pub state: ReviewState,
    pub merged: Option<ObjectId>,
}
impl RemoteReview {
    pub fn validate(&self, expected: &ObjectId) -> Reply<()> {
        if self.head != *expected {
            return Err(Failure::Stale);
        }
        check(name(&self.id) && (self.state == ReviewState::Merged) == self.merged.is_some())?;
        if let Some(sha) = &self.merged {
            check(sha.format()? == expected.format()?)?
        }
        Ok(())
    }
}
impl Access {
    pub fn review_extension(
        &self,
        scope: &ReviewScope,
        c: &ExecutionControl,
    ) -> Reply<&dyn ReviewExtension> {
        scope.authorize(self.grant(), c)?;
        self.lookup(&scope.repository.locator, c)?;
        let support = self.info().review.ok_or(Failure::Unsupported)?;
        if !support.expected_head || !support.reconciliation {
            return Err(Failure::Unsupported);
        }
        self.provider.reviews().ok_or(Failure::Unsupported)
    }
}

/// Compose an independently authenticated review client with a discovery provider.
/// The host owns both clients. A read token alone never enables mutation.
pub struct WithReviews<P, R>(pub P, pub R);
impl<P: Provider, R: ReviewExtension + 'static> Provider for WithReviews<P, R> {
    fn describe(&self) -> ProviderInfo {
        self.0.describe()
    }
    fn authorize(&self, g: &Grant, c: &ExecutionControl) -> Reply<()> {
        self.0.authorize(g, c)
    }
    fn lookup(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Repository> {
        self.0.lookup(g, r, c)
    }
    fn refs(&self, g: &Grant, r: &Repository, c: &ExecutionControl) -> Reply<Vec<Revision>> {
        self.0.refs(g, r, c)
    }
    fn tree(
        &self,
        g: &Grant,
        r: &Repository,
        p: &ObjectId,
        c: &ExecutionControl,
    ) -> Reply<Vec<File>> {
        self.0.tree(g, r, p, c)
    }
    fn read(
        &self,
        g: &Grant,
        r: &Repository,
        p: &ObjectId,
        f: &File,
        c: &ExecutionControl,
    ) -> Reply<Vec<u8>> {
        self.0.read(g, r, p, f, c)
    }
    fn reviews(&self) -> Option<&dyn ReviewExtension> {
        Some(&self.1)
    }
}
