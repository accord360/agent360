mod dashboard;
use super::*;
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
};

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
    dashboard: Option<dashboard::Window>,
    related_to: Option<String>,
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

// Called only on summaries already authorized by studio_run_index. Do not
// promote orphans, or group runs by conversation, workflow or event name.
fn select_history(rows: &mut Vec<Value>, related: Option<&str>) {
    if let Some(anchor) = related {
        let mut children = HashMap::<&str, Vec<&str>>::new();
        for row in rows.iter() {
            if let (Some(parent), Some(id)) = (row["parent"].as_str(), row["id"].as_str()) {
                children.entry(parent).or_default().push(id);
            }
        }
        let mut include = HashSet::new();
        let mut pending = vec![anchor];
        if rows.iter().any(|r| r["id"] == anchor) {
            while let Some(id) = pending.pop() {
                if include.insert(id.to_owned())
                    && let Some(nested) = children.get(id)
                {
                    pending.extend(nested);
                }
            }
        }
        rows.retain(|r| r["id"].as_str().is_some_and(|id| include.remove(id)));
        return;
    }
    rows.retain(|row| row["parent"].as_str().is_none_or(str::is_empty));
    let oldest = Search {
        order: Order::Oldest,
        ..Default::default()
    };
    rows.sort_by(|a, b| oldest.compare(a, b));
    let mut runs = HashSet::new();
    let mut traces = HashSet::new();
    rows.retain(|row| {
        let Some(id) = row["id"].as_str() else {
            return false;
        };
        if !runs.insert(id.to_owned()) {
            return false;
        }
        row["trace_id"]
            .as_str()
            .filter(|t| {
                t.len() == 32
                    && t.bytes().all(|b| b.is_ascii_hexdigit())
                    && t.bytes().any(|b| b != b'0')
            })
            .is_none_or(|t| traces.insert(t.to_ascii_lowercase()))
    });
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
    if filter
        .related_to
        .as_ref()
        .is_some_and(|s| s.len() > 512 || s.is_empty() || filter.dashboard.is_some())
    {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            Error("Invalid related run".into()),
        ));
    }
    select_history(&mut rows, filter.related_to.as_deref());
    crate::observability::diagnostics(&mut rows);
    if let Some(window) = filter.dashboard.take() {
        return dashboard::overview(rows, window).await;
    }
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
    fn roots_and_explicit_relatives_precede_search_counts_and_pages() {
        let trace = "b".repeat(32);
        let rows = vec![
            json!({"id":"duplicate","trace_id":trace,"created_ms":12,"workflow":"hidden"}),
            json!({"id":"one","trace_id":trace,"created_ms":1}),
            json!({"id":"two","trace_id":"c".repeat(32),"created_ms":2}),
            json!({"id":"one","trace_id":trace,"created_ms":1}),
            json!({"id":"child","parent":"one","workflow":"hidden"}),
            json!({"id":"nested","parent":"child"}),
            json!({"id":"orphan","parent":"restricted"}),
            json!({"id":"legacy-a","trace_id":null}),
            json!({"id":"legacy-b","trace_id":"0".repeat(32)}),
        ];
        let mut roots = rows.clone();
        select_history(&mut roots, None);
        assert_eq!(roots.len(), 4);
        let search = Search {
            query: "hidden".into(),
            ..Default::default()
        };
        assert!(!roots.iter().any(|row| search.accepts(row)));
        roots.sort_by(|a, b| search.compare(a, b));
        assert_eq!(roots[0]["id"], "two");
        assert_eq!(roots[1]["id"], "one");
        assert_eq!(roots[2]["id"], "legacy-a");
        let mut related = rows.clone();
        select_history(&mut related, Some("one"));
        assert!(related.iter().any(|row| row["id"] == "nested"));
        assert!(
            related
                .iter()
                .all(|row| matches!(row["id"].as_str(), Some("one" | "child" | "nested")))
        );
        let mut denied = rows;
        select_history(&mut denied, Some("restricted"));
        assert!(denied.is_empty());
    }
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
