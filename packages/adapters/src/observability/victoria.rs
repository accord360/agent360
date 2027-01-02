//! Private, bounded read path. The caller has already authorized the PostgreSQL run.
//! There is no browser-controlled query, upstream URL, tenant or trace ID.
use agent360_core::{
    Error, Result,
    telemetry::{self as t, Reason, metrics},
};
use base64::Engine;
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
    time::Duration,
};

pub(crate) fn enabled() -> bool {
    std::env::var("AGENT360_VICTORIA").as_deref() == Ok("1")
}
fn auth() -> Option<&'static str> {
    static AUTH: OnceLock<String> = OnceLock::new();
    if let Some(v) = AUTH.get() {
        return Some(v);
    }
    let password = std::fs::read_to_string("/telemetry-key/password").ok()?;
    if password.len() != 64 || !password.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = base64::engine::general_purpose::STANDARD.encode(format!("agent360:{password}"));
    Some(AUTH.get_or_init(|| format!("Basic {value}")))
}
pub(super) fn headers() -> Result<HashMap<String, String>> {
    if !enabled() {
        return Ok(HashMap::new());
    }
    for (signal, url) in [
        (
            "LOGS",
            "http://victoria-logs:9428/insert/opentelemetry/v1/logs",
        ),
        (
            "TRACES",
            "http://victoria-traces:10428/insert/opentelemetry/v1/traces",
        ),
        (
            "METRICS",
            "http://victoria-metrics:8428/opentelemetry/v1/metrics",
        ),
    ] {
        if std::env::var(format!("OTEL_EXPORTER_OTLP_{signal}_ENDPOINT")).as_deref() != Ok(url) {
            return Err(Error("invalid private OTLP endpoint".into()));
        }
    }
    let value = auth().ok_or_else(|| Error("private telemetry credential unavailable".into()))?;
    Ok(HashMap::from([(
        "Authorization".to_owned(),
        value.to_owned(),
    )]))
}
async fn read(url: &str, params: &[(&str, &str)]) -> Option<Vec<u8>> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    static PERMITS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(12);
    let _permit = PERMITS.try_acquire().ok()?;
    let client = CLIENT
        .get_or_init(|| {
            Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_millis(1200))
                .build()
                .ok()
        })
        .as_ref()?;
    let mut response = client
        .get(url)
        .query(params)
        .header("Authorization", auth()?)
        .send()
        .await
        .ok()?;
    if response.status() == reqwest::StatusCode::NOT_FOUND
        && url.starts_with("http://victoria-traces:10428/select/jaeger/api/traces/")
    {
        return Some(br#"{"data":[]}"#.to_vec());
    }
    response.error_for_status_ref().ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > 4 * 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}
fn valid(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|c| c.is_ascii_hexdigit())
}
fn code(value: &Value) -> Option<Reason> {
    serde_json::from_value(value.clone()).ok()
}
fn span(raw: &Value, id: &str) -> Option<Value> {
    if raw["traceID"] != id {
        return None;
    }
    let sid = raw["spanID"].as_str().filter(|s| valid(s, 16))?;
    let operation = metrics::operation(raw["operationName"].as_str()?);
    if operation == "other" {
        return None;
    }
    let tag = |k: &str| {
        raw["tags"]
            .as_array()?
            .iter()
            .find(|x| x["key"] == k)
            .map(|x| &x["value"])
    };
    let outcome = metrics::outcome(tag("outcome")?.as_str()?);
    let reason = tag("agent360.reason").and_then(code);
    let trigger = tag("agent360.trigger.kind")
        .and_then(Value::as_str)
        .filter(|s| matches!(*s, "user_message" | "cron" | "webhook"));
    let parent = raw["references"]
        .as_array()
        .and_then(|refs| {
            refs.iter()
                .find(|r| r["refType"] == "CHILD_OF" && r["traceID"] == id)
        })
        .and_then(|r| r["spanID"].as_str())
        .filter(|s| valid(s, 16));
    let opaque = |key: &str| tag(key)?.as_str().filter(|s| valid(s, 16));
    let workspace=opaque("agent360.lease").map(|lease|json!({"lease":lease,"operation":opaque("agent360.job"),"consumer":opaque("agent360.consumer"),"adapter":tag("agent360.adapter").and_then(Value::as_str).filter(|v|matches!(*v,"local"|"docker"|"custom"|"files")),"bytes":tag("agent360.bytes").and_then(Value::as_str).and_then(|v|v.parse::<u64>().ok()),"cleanup":tag("agent360.cleanup").and_then(Value::as_str).filter(|v|matches!(*v,"normal"|"check_required"))}));
    Some(
        json!({"workspace":workspace,"context":{"span_id":sid,"trace_id":id},"parent_span_id":parent,"operation":operation,"outcome":outcome,"reason":reason,"trigger":trigger,"started_us":raw["startTime"],"started_ms":raw["startTime"].as_u64()?/1000,"duration_seconds":raw["duration"].as_u64()? as f64/1e6}),
    )
}
fn issue(row: &mut Value, signal: &Value) {
    if signal["reason"].is_null() {
        return;
    }
    let rank = |s: &Value| match s["operation"].as_str() {
        Some(t::PROVIDER_PARSE) => 5,
        Some(t::PROVIDER_HTTP) => 4,
        Some(t::TOOL | t::TOOL_VALIDATE | t::DELIVERY | t::REPLY | t::MODEL) => 3,
        Some(t::POLICY) => 2,
        _ => 0,
    };
    if rank(signal) > rank(&row["diagnostic"]) {
        row["diagnostic"] = json!({"operation":signal["operation"],"outcome":signal["outcome"],"reason":signal["reason"],"span":signal["context"]["span_id"]});
    }
}
async fn logs(ids: &[&str], diagnostic: bool) -> Option<Vec<Value>> {
    let mut query = format!("trace_id:in({})", ids.join(","));
    if diagnostic {
        query.push_str(" AND agent360.reason:*")
    }
    let bytes = read(
        "http://victoria-logs:9428/select/logsql/query",
        &[("query", &query), ("limit", "2000"), ("timeout", "1s")],
    )
    .await?;
    let mut entries = vec![];
    for line in bytes.split(|b| *b == b'\n').filter(|line| !line.is_empty()) {
        let row: Value = serde_json::from_slice(line).ok()?;
        let Some(id) = row["trace_id"].as_str().filter(|id| ids.contains(id)) else {
            continue;
        };
        let Some(sid) = row["span_id"].as_str().filter(|s| valid(s, 16)) else {
            continue;
        };
        let operation = metrics::operation(row["operation"].as_str().unwrap_or(""));
        if operation == "other" {
            continue;
        }
        entries.push(json!({"context":{"span_id":sid},"span_id":sid,"trace_id":id,"event":t::SIGNAL,"time":row["_time"].as_str().filter(|s|s.len()<=40 && s.chars().all(|c|c.is_ascii_digit()||"-:.TZ+".contains(c))),"operation":operation,"outcome":metrics::outcome(row["outcome"].as_str().unwrap_or("")),"reason":code(&row["agent360.reason"])}));
    }
    Some(entries)
}
pub(crate) async fn page(data: &mut Value) {
    if !enabled() {
        return;
    }
    let Some(rows) = data["runs"].as_array_mut() else {
        return;
    };
    diagnostic_rows(rows).await;
}

pub(crate) async fn diagnostic_rows(rows: &mut [Value]) -> bool {
    let ids: Vec<_> = rows
        .iter()
        .filter_map(|r| r["trace_id"].as_str())
        .filter(|s| valid(s, 32))
        .collect();
    if ids.is_empty() {
        return true;
    }
    let Some(entries) = logs(&ids, true).await else {
        return false;
    };
    let complete = entries.len() < 2000;
    for entry in entries {
        for row in rows
            .iter_mut()
            .filter(|r| r["trace_id"] == entry["trace_id"])
        {
            issue(row, &entry)
        }
    }
    complete
}
type Totals = std::collections::BTreeMap<(&'static str, &'static str), f64>;

async fn totals(metric: &str, time: u64) -> Option<Totals> {
    let expr = format!(r#"sum by (operation,outcome) (increase({{__name__="{metric}"}}[5m]))"#);
    let bytes = read(
        "http://victoria-metrics:8428/api/v1/query",
        &[("query", &expr), ("time", &time.to_string())],
    )
    .await?;
    let data: Value = serde_json::from_slice(&bytes).ok()?;
    if data["status"] != "success" {
        return None;
    }
    Some(
        data["data"]["result"]
            .as_array()?
            .iter()
            .filter_map(|r| {
                let op = metrics::operation(r["metric"]["operation"].as_str()?);
                let outcome = metrics::outcome(r["metric"]["outcome"].as_str()?);
                let value = r["value"][1].as_str()?.parse::<f64>().ok()?;
                (op != "other" && outcome != "other" && value >= 0.0 && value.is_finite())
                    .then_some(((op, outcome), value))
            })
            .collect(),
    )
}

/// Fixed service-wide query. No run, trace, arbitrary label or query is accepted.
pub(crate) async fn dashboard() -> Value {
    dashboard_at(agent360_core::unix_time_ms() / 1000).await
}

// Include the first scrape after completion without querying into the future.
fn window_end(data: &Value, now: u64) -> Option<u64> {
    data["ended_ms"]
        .as_u64()
        .or_else(|| data["created_ms"].as_u64())
        .map(|t| (t / 1000).saturating_add(60).min(now))
}

pub(crate) async fn run_metrics(data: &Value) -> Value {
    match window_end(data, agent360_core::unix_time_ms() / 1000) {
        Some(end) => dashboard_at(end).await,
        None => json!({"status":"unavailable"}),
    }
}

async fn dashboard_at(time: u64) -> Value {
    if !enabled() {
        return json!({"status":"disabled"});
    }
    let (counts, durations) = tokio::join!(
        totals(t::COUNT, time),
        totals("agent360.operation.duration_seconds_sum", time)
    );
    let Some(counts) = counts else {
        return json!({"status":"unavailable"});
    };
    let rows: Vec<_> = counts
        .into_iter()
        .filter(|(_, count)| *count > 0.0)
        .map(|((operation, outcome), count)| {
            let mean_ms = durations
                .as_ref()
                .and_then(|d| d.get(&(operation, outcome)))
                .map(|sum| 1000.0 * sum / count);
            json!({"operation":operation,"outcome":outcome,"count":count,"mean_ms":mean_ms})
        })
        .collect();
    json!({"status":"ok","end":time,"seconds":300,"rows":rows})
}

pub(crate) async fn enrich(data: &mut Value) {
    if !enabled() {
        return;
    }
    let Some(id) = data["trace_id"]
        .as_str()
        .filter(|id| valid(id, 32))
        .map(str::to_owned)
    else {
        return;
    };
    let url = format!("http://victoria-traces:10428/select/jaeger/api/traces/{id}");
    let ids = [id.as_str()];
    let (raw, events) = tokio::join!(read(&url, &[]), logs(&ids, false));
    let payload = raw.and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    let remote = payload
        .as_ref()
        .and_then(|v| v["data"][0]["spans"].as_array());
    let mut spans = data["spans"].take().as_array().cloned().unwrap_or_default();
    let mut seen: HashMap<String, usize> = spans
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((s["context"]["span_id"].as_str()?.to_owned(), i)))
        .collect();
    let mut count = 0;
    for s in remote.into_iter().flatten().filter_map(|v| span(v, &id)) {
        count += 1;
        issue(data, &s);
        let sid = s["context"]["span_id"].as_str().unwrap();
        if let Some(&i) = seen.get(sid) {
            if spans[i]["started_ms"] == s["started_ms"] {
                spans[i]["started_us"] = s["started_us"].clone();
            }
        } else {
            seen.insert(sid.to_owned(), spans.len());
            spans.push(s)
        }
    }
    spans.sort_by_key(|s| {
        s["started_us"]
            .as_u64()
            .or_else(|| s["started_ms"].as_u64().map(|t| t.saturating_mul(1000)))
            .unwrap_or(u64::MAX)
    });
    data["spans"] = Value::Array(spans);
    data["stores"] =
        json!({"spans":count,"traces":payload.is_some(),"logs":events.as_ref().map(Vec::len)});
    if let Some(events) = events {
        let mut seen = HashSet::new();
        for e in &events {
            issue(data, e);
            seen.insert(e["span_id"].clone());
        }
        let mut combined = events;
        combined.extend(
            data["logs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| !seen.contains(&l["span_id"]))
                .cloned(),
        );
        data["logs"] = Value::Array(combined);
    }
}
pub(crate) fn measurements(spans: &Value) -> Value {
    let mut groups = std::collections::BTreeMap::new();
    for s in spans.as_array().into_iter().flatten() {
        let key = (
            s["operation"].as_str(),
            s["outcome"].as_str(),
            s["trigger"].as_str(),
        );
        let entry = groups
            .entry(key)
            .or_insert((0, 0.0, &s["context"]["span_id"]));
        entry.0 += 1;
        entry.1 += s["duration_seconds"].as_f64().unwrap_or_default();
    }
    Value::Array(groups.into_iter().map(|((op,outcome,trigger),(count,duration,id))|json!({"operation":op,"outcome":outcome,"trigger":trigger,"count":count,"duration_seconds":duration,"exemplar":{"span_id":id}})).collect())
}

#[test]
fn service_window_uses_run_time_and_caps_at_now() {
    assert_eq!(
        window_end(&json!({"created_ms":1000,"ended_ms":2500}), 100),
        Some(62)
    );
    assert_eq!(window_end(&json!({"created_ms":80000}), 100), Some(100));
    assert_eq!(window_end(&json!({}), 100), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_only_safe_fields_from_matching_trace() {
        let id = "a".repeat(32);
        let mut raw = json!({"traceID":id,"spanID":"b".repeat(16),"operationName":"agent360.policy","duration":4500,"startTime":65000,
            "tags":[{"key":"outcome","value":"fallback"},{"key":"agent360.reason","value":"qualification_missing"},{"key":"content","value":"private"}]});
        assert!(span(&raw, &"c".repeat(32)).is_none());
        let safe = span(&raw, &id).unwrap();
        assert_eq!(safe["reason"], "qualification_missing");
        assert_eq!(safe["started_ms"], 65);
        assert_eq!(safe["started_us"], 65000);
        assert_eq!(safe["duration_seconds"], 0.0045);
        assert!(!safe.to_string().contains("private"));
        raw["tags"][1]["value"] = json!("private");
        assert!(span(&raw, &id).unwrap()["reason"].is_null());
        raw["spanID"] = json!("private");
        assert!(span(&raw, &id).is_none());
    }
}
