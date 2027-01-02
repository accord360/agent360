use super::*;
use std::{cmp::Ordering, collections::HashMap};

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Order {
    #[default]
    Newest,
    Oldest,
    Longest,
    Shortest,
    Workflow,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Search {
    query: String,
    conversation: String,
    source: String,
    status: String,
    since: Option<u64>,
    order: Order,
    offset: usize,
    limit: Option<usize>,
}

impl Search {
    fn accepts(&self, row: &Value) -> bool {
        (self.source.is_empty() || row["source"] == self.source)
            && (self.status.is_empty()
                || row["status"] == self.status
                || row["diagnostic"]["outcome"] == self.status)
            && self
                .since
                .is_none_or(|since| row["created_ms"].as_u64().is_some_and(|t| t >= since))
            && (self.query.is_empty()
                || [
                    &row["id"],
                    &row["trace_id"],
                    &row["workflow"],
                    &row["source"],
                    &row["agent"],
                    &row["conversation_id"],
                    &row["parent"],
                    &row["status"],
                    &row["failed_step"],
                    &row["reason"],
                    &row["diagnostic"]["reason"],
                    &row["diagnostic"]["operation"],
                ]
                .into_iter()
                .chain(row["agents"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .any(|s| s.to_lowercase().contains(&self.query)))
    }

    fn compare(&self, a: &Value, b: &Value) -> Ordering {
        let numeric = |key: &str, descending| match (a[key].as_u64(), b[key].as_u64()) {
            (Some(x), Some(y)) if descending => y.cmp(&x),
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            _ => Ordering::Equal,
        };
        match self.order {
            Order::Newest => numeric("created_ms", true),
            Order::Oldest => numeric("created_ms", false),
            Order::Longest => numeric("duration_ms", true),
            Order::Shortest => numeric("duration_ms", false),
            Order::Workflow => a["workflow"].as_str().cmp(&b["workflow"].as_str()),
        }
        .then_with(|| numeric("created_ms", true))
        .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    }
}

// The request body remains private. Only summaries leave this handler.
pub(super) async fn search<S: RunStore + 'static>(
    State(state): State<HttpState<S>>,
    headers: HeaderMap,
    Json(mut filter): Json<Search>,
) -> Reply {
    let access = access(&state, &headers)?;
    if !access.traces || access.components.is_some() {
        return Err(forbidden());
    }
    if [
        &filter.query,
        &filter.conversation,
        &filter.source,
        &filter.status,
    ]
    .iter()
    .any(|v| v.len() > 512)
    {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            Error("Invalid run search".into()),
        ));
    }
    filter.query = filter.query.trim().to_lowercase();
    filter.conversation = filter.conversation.trim().to_lowercase();
    let caller = access.caller;
    let app = state.app;
    let reader = app.clone();
    let owner = caller.clone();
    let Json(mut rows) = query(move || reader.studio_run_index(&owner, None)).await?;
    crate::observability::diagnostics(&mut rows);
    // Diagnostic filters must include persisted issues even when the harness cache is cold.
    // Keep a single deadline across all batches so unavailable stores don't block history.
    use crate::observability::victoria;
    let prefetch = victoria::enabled()
        && (!filter.query.is_empty() || matches!(filter.status.as_str(), "failure" | "fallback"));
    let partial = prefetch
        && !tokio::time::timeout(std::time::Duration::from_secs(3), async {
            for batch in rows.chunks_mut(150) {
                if !victoria::diagnostic_rows(batch).await {
                    return false;
                }
            }
            true
        })
        .await
        .unwrap_or(false);
    let Json(mut data) = query(move || {
        let mut conversations = HashMap::new();
        rows.retain(|row| {
            if !filter.accepts(row) {
                return false;
            }
            let term = &filter.conversation;
            if term.is_empty() {
                return true;
            }
            let Some(id) = row["conversation_id"].as_str() else {
                return false;
            };
            id.to_ascii_lowercase().contains(term)
                || *conversations.entry(id.to_owned()).or_insert_with(|| {
                    app.conversation(&caller, id).is_ok_and(|c| {
                        c.messages.iter().any(|m| {
                            m.content
                                .as_str()
                                .or_else(|| m.content["text"].as_str())
                                .is_some_and(|s| s.to_lowercase().contains(term))
                        })
                    })
                })
        });
        rows.sort_by(|a, b| filter.compare(a, b));
        let total = rows.len();
        let limit = filter.limit.unwrap_or(25).clamp(1, 100);
        let runs: Vec<_> = rows.into_iter().skip(filter.offset).take(limit).collect();
        Ok(json!({"runs":runs,"total":total,"diagnostics_partial":partial}))
    })
    .await?;
    if !prefetch {
        victoria::page(&mut data).await;
    }
    Ok(Json(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_order_missing_durations_and_combined_filters() {
        let mut rows = [
            json!({"id":"b","created_ms":3}),
            json!({"id":"c","duration_ms":4,"created_ms":2}),
            json!({"id":"a","duration_ms":4,"created_ms":2}),
            json!({"id":"d","duration_ms":3,"created_ms":1}),
        ];
        for (order, want) in [
            (Order::Longest, "acdb"),
            (Order::Shortest, "dacb"),
            (Order::Oldest, "dacb"),
            (Order::Newest, "bacd"),
        ] {
            let filter = Search {
                order,
                ..Default::default()
            };
            rows.sort_by(|a, b| filter.compare(a, b));
            assert_eq!(
                rows.iter()
                    .map(|r| r["id"].as_str().unwrap())
                    .collect::<String>(),
                want
            );
        }
        let f = Search {
            status: "fallback".into(),
            source: "Slack".into(),
            since: Some(3),
            query: "policy".into(),
            ..Default::default()
        };
        let mut row = json!({"source":"Slack","created_ms":3,"diagnostic":{"outcome":"fallback","operation":"POLICY"}});
        assert!(f.accepts(&row));
        row["created_ms"] = json!(2);
        assert!(!f.accepts(&row));
    }
}
