use super::*;
/// A host-supplied embedding adapter. Remote implementations require a second egress grant.
pub trait Embeddings: Send + Sync {
    fn revision(&self) -> String;
    fn dimensions(&self) -> usize;
    fn remote(&self) -> bool;
    fn embed(&self, text: &str) -> Result<Vec<f32>>;
}
#[derive(Clone)]
pub struct Hit {
    pub path: String,
    pub revision: String,
    pub snippet: String,
}
struct Document {
    hit: Hit,
    words: Vec<String>,
    vector: Vec<f32>,
}
pub struct Index<'a> {
    lease: &'a Lease,
    model: Option<(&'a dyn Embeddings, Grant)>,
    embedding: String,
    docs: Vec<Document>,
    mode: SearchMode,
}
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}
impl Lease {
    pub fn embedding_authority(&self, s: &Scope, m: &dyn Embeddings) -> Result<String> {
        self.check(s, "search")?;
        hash(&(&self.pin, m.revision(), m.dimensions(), m.remote()))
    }
    pub fn index<'a>(
        &'a self,
        s: &Scope,
        m: Option<(&'a dyn Embeddings, Grant)>,
    ) -> Result<Index<'a>> {
        self.check(s, "search")?;
        let mode = self.request.search.ok_or_else(denied)?;
        let embedding = match (mode, m.as_ref()) {
            (SearchMode::Keyword, None) => String::new(),
            (SearchMode::Vector | SearchMode::Hybrid, Some((model, _)))
                if (1..=4096).contains(&model.dimensions()) && !model.revision().is_empty() =>
            {
                self.embedding_authority(s, *model)?
            }
            _ => return Err(Error("embedding_unavailable".into())),
        };
        let mut i = Index {
            lease: self,
            model: m,
            embedding,
            docs: vec![],
            mode,
        };
        i.refresh(s)?;
        Ok(i)
    }
    pub(super) fn walk(&self, s: &Scope, roots: &[String]) -> Result<BTreeMap<String, FileView>> {
        let mut pending = roots.to_vec();
        let mut files = BTreeMap::new();
        let mut entries = 0;
        while let Some(dir) = pending.pop() {
            for n in self.list(s, &dir)? {
                entries += 1;
                if entries > self.spec.max_files {
                    return Err(Error("quota".into()));
                }
                let path = format!("{}/{n}", dir.trim_end_matches('/'));
                match self.read(s, &path) {
                    Ok(file) => {
                        files.insert(path, file);
                    }
                    Err(_) => pending.push(path),
                }
            }
        }
        Ok(files)
    }
}
impl Index<'_> {
    pub fn purge(&mut self) {
        self.docs.clear()
    }
    fn check(&self, s: &Scope) -> Result<()> {
        self.lease.check(s, "search")?;
        if let Some((m, g)) = &self.model {
            if self.lease.embedding_authority(s, *m)? != self.embedding {
                return Err(Error("embedding_changed".into()));
            }
            g.check(&self.embedding, "embed")?;
            if m.remote() {
                g.check(&self.embedding, "egress")?
            }
        }
        Ok(())
    }
    fn vector(&self, s: &Scope, text: &str) -> Result<Vec<f32>> {
        self.check(s)?;
        let Some((m, _)) = &self.model else {
            return Ok(vec![]);
        };
        let mut v = m.embed(text).map_err(|_| denied())?;
        self.check(s)?;
        let norm = v.iter().map(|a| a * a).sum::<f32>().sqrt();
        if v.len() != m.dimensions() || !norm.is_finite() || norm == 0.0 {
            return Err(denied());
        }
        for x in &mut v {
            *x /= norm
        }
        Ok(v)
    }
    pub fn refresh(&mut self, s: &Scope) -> Result<()> {
        self.check(s)?;
        let roots = &self.lease.spec.search.as_ref().ok_or_else(denied)?.roots;
        let mut docs = vec![];
        for (path, f) in self.lease.walk(s, roots)? {
            let Ok(text) = std::str::from_utf8(&f.data) else {
                continue;
            };
            let mut chars = text.chars().peekable();
            while chars.peek().is_some() {
                if docs.len() >= self.lease.spec.max_files {
                    return Err(Error("quota".into()));
                }
                let part: String = chars.by_ref().take(1024).collect();
                docs.push(Document {
                    words: words(&part),
                    vector: self.vector(s, &part)?,
                    hit: Hit {
                        path: path.clone(),
                        revision: f.revision.clone(),
                        snippet: part.chars().take(180).collect(),
                    },
                });
            }
        }
        self.check(s)?;
        self.docs = docs;
        Ok(())
    }
    pub fn query(&mut self, s: &Scope, q: &str, limit: usize) -> Result<Vec<Hit>> {
        if self.lease.pin.expires <= unix_time_ms() {
            self.purge()
        }
        self.check(s)?;
        if q.len() > 1024 || q.trim().is_empty() || !(1..=64).contains(&limit) {
            return Err(denied());
        }
        let vector = self.vector(s, q)?;
        let keys = words(q);
        self.docs.retain(|d| {
            self.lease
                .read(s, &d.hit.path)
                .is_ok_and(|f| f.revision == d.hit.revision)
        });
        let count = self.docs.len() as f64;
        if count == 0.0 {
            return Ok(vec![]);
        }
        let avg = (self.docs.iter().map(|d| d.words.len()).sum::<usize>() as f64 / count).max(1.);
        let mut scores = vec![0f64; self.docs.len()];
        for semantic in [false, true] {
            if (semantic && self.mode == SearchMode::Keyword)
                || (!semantic && self.mode == SearchMode::Vector)
            {
                continue;
            }
            let mut rank = vec![0f64; self.docs.len()];
            if semantic {
                for (i, d) in self.docs.iter().enumerate() {
                    rank[i] = d
                        .vector
                        .iter()
                        .zip(&vector)
                        .map(|(a, b)| f64::from(*a * *b))
                        .sum()
                }
            } else {
                for key in keys.iter().take(32) {
                    let df = self.docs.iter().filter(|d| d.words.contains(key)).count() as f64;
                    let idf = ((count + 1.) / (df + 0.5)).ln();
                    for (i, d) in self.docs.iter().enumerate() {
                        let tf = d.words.iter().filter(|w| *w == key).count() as f64;
                        rank[i] += idf * tf * 2.2
                            / (tf + 1.2 * (0.25 + 0.75 * d.words.len() as f64 / avg));
                    }
                }
            }
            let mut ids = (0..rank.len())
                .filter(|&i| rank[i] > 0.)
                .collect::<Vec<_>>();
            ids.sort_by(|a, b| rank[*b].total_cmp(&rank[*a]));
            for (pos, i) in ids.into_iter().enumerate() {
                scores[i] += 1. / (61. + pos as f64)
            }
        }
        let mut ids = (0..scores.len())
            .filter(|&i| scores[i] > 0.)
            .collect::<Vec<_>>();
        ids.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
        let mut seen = BTreeSet::new();
        let mut result = vec![];
        for i in ids {
            let h = &self.docs[i].hit;
            if seen.insert(&h.path) && self.lease.read(s, &h.path)?.revision == h.revision {
                result.push(h.clone())
            }
            if result.len() == limit {
                break;
            }
        }
        self.check(s)?;
        Ok(result)
    }
}
