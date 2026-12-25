//! Resolve portable settings exclusively from embedded, reviewed files.
use super::registry::Definition;
use crate::*;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Deserialize)]
struct Fields(#[serde(deserialize_with = "unique_source_map")] BTreeMap<String, Value>);
fn decode(text: &str) -> Result<BTreeMap<String, Value>> {
    let mut de = serde_json::Deserializer::from_str(text);
    let fields: BTreeMap<String, Fields> = unique_source_map(&mut de).map_err(|_| git::drift())?;
    de.end().map_err(|_| git::drift())?;
    Ok(fields
        .into_iter()
        .map(|(key, Fields(fields))| (key, Value::Object(fields.into_iter().collect())))
        .collect())
}
impl Project {
    /// The same projection is used for local inspection and a verified deployment.
    pub fn reviewed_settings(&self) -> Result<BTreeMap<String, Value>> {
        let mut settings = None;
        for (key, d) in &self.declarations {
            if let Definition::Resource(r) = &d.value
                && r.writer == Some(SourceWriter::Settings)
            {
                if key != "configuration/defaults" || settings.is_some() {
                    return Err(git::drift());
                }
                settings = Some(decode(d.source.text)?);
            }
        }
        Ok(settings.unwrap_or_default())
    }
    /// Offline build step. Supply the generated map checked against the reviewed
    /// checkout or the embedded hashes. Never open production stores here.
    pub fn git_candidate(
        &self,
        build: git::Build,
        sources: ProjectSources,
    ) -> Result<git::Candidate> {
        let expected = self.source_index()?;
        if expected.reviewed_digest != sources.reviewed_digest
            || expected.digests != sources.digests
            || serde_json::to_value(expected).ok() != serde_json::to_value(&sources).ok()
        {
            return Err(git::drift());
        }
        let mut config = self.config(Arc::new(MemoryRunStore::default()))?;
        config.runtime.project_sources = Some(sources);
        Host::from_config(config)?
            .application()
            .git_candidate(build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owners_are_unique() {
        assert!(decode(r#"{"agent/a":{},"agent/a":{}}"#).is_err());
        assert!(decode(r#"{"agent/a":{"n":1,"n":2}}"#).is_err());
        assert!(decode(r#"{"agent/a":null}"#).is_err());
        assert!(decode("{}").unwrap().is_empty());
    }
}
