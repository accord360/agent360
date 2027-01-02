//! Private, bounded read path. The caller has already authorized the PostgreSQL run.
//! There is no browser-controlled query, upstream URL, tenant or trace ID.
use agent360_core::{
    Error, Result,
    telemetry::{
        self as t, Reason, metrics,
        vocabulary::{attribute, event},
    },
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
fn activity<'a>(get: impl Fn(&str) -> Option<&'a Value>) -> Value {
    let number = |key| {
        let value = get(key)?;
        value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .or_else(|| value.as_str()?.parse::<u32>().ok())
            .filter(|n| *n > 0)
    };
    let reference = |key| get(key)?.as_str().filter(|id| valid(id, 32));
    json!({"target":get(attribute::TARGET).and_then(Value::as_str).and_then(t::tool_label),"turn":number(attribute::TURN),"attempt":number(attribute::ATTEMPT),"call":number(attribute::CALL),
    "tool":get(attribute::TOOL_NAME).and_then(Value::as_str).and_then(t::tool_label),
    "question_ref":reference(attribute::QUESTION_REF),"reply_ref":reference(attribute::REPLY_REF)})
}
// Victoria exposes unrestricted SDK and resource tags. Copy only fields whose
// producers and possible values are known. Never return process blobs or URLs.
fn resource(process: &Value, service: Option<&str>) -> Value {
    let mut fields = json!({});
    if let Some(name) = service.and_then(t::tool_label)
        && process["serviceName"] == name
    {
        fields["service.name"] = json!(name);
    }
    for tag in process["tags"].as_array().into_iter().flatten() {
        let (Some(key), Some(value)) = (tag["key"].as_str(), tag["value"].as_str()) else {
            continue;
        };
        let allowed = match key {
            "telemetry.sdk.language" => value == "rust",
            "telemetry.sdk.name" => value == "opentelemetry",
            "telemetry.sdk.version" => {
                value.len() <= 24
                    && value.split('.').count() == 3
                    && value.split('.').all(|part| part.parse::<u32>().is_ok())
            }
            _ => false,
        };
        if allowed {
            fields[key] = json!(value)
        }
    }
    fields
}
fn span(raw: &Value, id: &str) -> Option<Value> {
    if raw["traceID"] != id {
        return None;
    }
    let sid = raw["spanID"].as_str().filter(|s| valid(s, 16))?;
    let operation = metrics::operation(raw["operationName"].as_str()?.split(" · ").next()?);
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
    // Jaeger fields can include arbitrary exceptions. Only retain our typed event.
    let events: Vec<_> = raw["logs"].as_array().into_iter().flatten().filter_map(|log| {
        let fields = log["fields"].as_array()?;
        let field = |key:&str| fields.iter().find(|f| f["key"]==key).map(|f| &f["value"]);
        if field("event")? != event::DIAGNOSTIC {return None}
        Some(json!({"name":event::DIAGNOSTIC,"time_us":log["timestamp"].as_u64(),"reason":code(field("agent360.reason")?)?}))
    }).take(100).collect();
    let run_id = tag("agent360.run.id")
        .and_then(Value::as_str)
        .filter(|v| valid(v, 32));
    let execution_id = tag("agent360.execution.id")
        .and_then(Value::as_str)
        .filter(|v| valid(v, 64));
    let mut attributes = json!({});
    for (key, allowed) in [
        (
            "span.kind",
            &["internal", "client", "server", "producer", "consumer"][..],
        ),
        ("otel.scope.name", &["agent360"][..]),
        ("error", &["unset", "error", "ok", "true", "false"][..]),
        ("operation", &[operation][..]),
    ] {
        if let Some(value) = tag(key)
            .and_then(Value::as_str)
            .filter(|v| allowed.contains(v))
        {
            attributes[key] = json!(value);
        }
    }
    if let Some(value) = tag("error").and_then(Value::as_bool) {
        attributes["error"] = json!(value);
    }
    let recorded = tag(attribute::KEY_STEP)
        .and_then(|v| v.as_bool().or_else(|| v.as_str()?.parse::<bool>().ok()));
    if let Some(flag) = recorded {
        attributes[attribute::KEY_STEP] = json!(flag);
    }
    let key_step = recorded.unwrap_or_else(|| {
        t::key_step(
            operation,
            outcome,
            reason.is_some()
                || workspace
                    .as_ref()
                    .is_some_and(|w| w["cleanup"] == "check_required")
                || matches!(attributes["error"], Value::Bool(true))
                || matches!(attributes["error"].as_str(), Some("error" | "true")),
        )
    });
    let activity = activity(tag);
    let mut retain = |key: &str, value: Value| {
        if !value.is_null()
            && let Some(raw) = tag(key)
            && (raw == &value
                || value.is_number() && raw.as_str() == Some(value.to_string().as_str()))
        {
            // Preserve the OTLP storage type. The activity projection also
            // exposes parsed counters for sorting and the timeline.
            attributes[key] = raw.clone();
        }
    };
    retain("outcome", json!(outcome));
    retain(attribute::TRIGGER_KIND, json!(trigger));
    retain(attribute::RUN_ID, json!(run_id));
    retain(attribute::EXECUTION_ID, json!(execution_id));
    retain(attribute::REASON, json!(reason));
    for (k, alias) in [
        (attribute::TARGET, "target"),
        (attribute::TURN, "turn"),
        (attribute::ATTEMPT, "attempt"),
        (attribute::CALL, "call"),
        (attribute::TOOL_NAME, "tool"),
        (attribute::QUESTION_REF, "question_ref"),
        (attribute::REPLY_REF, "reply_ref"),
    ] {
        retain(k, activity[alias].clone());
    }
    if let Some(w) = &workspace {
        for (key, alias) in [
            ("lease", "lease"),
            ("job", "operation"),
            ("consumer", "consumer"),
            ("adapter", "adapter"),
            ("bytes", "bytes"),
            ("cleanup", "cleanup"),
        ] {
            retain(&format!("agent360.{key}"), w[alias].clone());
        }
    }
    let withheld = raw["tags"]
        .as_array()?
        .len()
        .saturating_sub(attributes.as_object()?.len());
    let event_fields: usize = raw["logs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["fields"].as_array().map(Vec::len))
        .sum();
    let start = raw["startTime"].as_u64()?;
    Some(json!({
        "attributes":attributes, "activity":activity, "events":events,
        "key_step":key_step, "key_step_source":if recorded.is_some(){"recorded"}else{"legacy"},
        "withheld":{"span":withheld,"events":event_fields.saturating_sub(2*events.len())},
        "run_id":run_id, "execution_id":execution_id, "workspace":workspace,
        "context":{"span_id":sid,"trace_id":id}, "parent_span_id":parent,
        "operation":operation, "outcome":outcome, "reason":reason, "trigger":trigger,
        "started_us":start, "started_ms":start/1000,
        "duration_seconds":raw["duration"].as_u64()? as f64/1e6
    }))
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
fn project_log(row: &Value, id: &str, sid: &str, operation: &str) -> Value {
    let outcome = metrics::outcome(row["outcome"].as_str().unwrap_or(""));
    let reason = code(&row["agent360.reason"]);
    let mut entry = json!({
        "context":{"span_id":sid},"span_id":sid,"trace_id":id,"event":t::SIGNAL,
        "time":row["_time"].as_str().filter(|s|s.len()<=40 && s.chars().all(|c|c.is_ascii_digit()||"-:.TZ+".contains(c))),
        "operation":operation,"outcome":outcome,"reason":reason,
        "trigger":row["agent360.trigger.kind"].as_str().filter(|v|matches!(*v,"user_message"|"cron"|"webhook")),
        "duration_seconds":row["duration_seconds"].as_str().and_then(|v|v.parse::<f64>().ok()).filter(|n|n.is_finite() && *n>=0.0)
    });
    if row[attribute::LOG_VERSION] == "1"
        && let Some(record) = t::application_log(operation, outcome, reason)
    {
        entry["activity"] = activity(|key| row.get(key));
        entry["event"] = json!(event::APPLICATION);
        entry["message"] = json!(record.message);
        entry["severity"] = json!(record.severity);
    }
    entry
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
        entries.push(project_log(&row, id, sid, operation));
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

async fn totals(metric: &str, time: u64, seconds: u64) -> Option<Totals> {
    let expr =
        format!(r#"sum by (operation,outcome) (increase({{__name__="{metric}"}}[{seconds}s]))"#);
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
    dashboard_at(agent360_core::unix_time_ms() / 1000, 300).await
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
        Some(end) => dashboard_at(end, 300).await,
        None => json!({"status":"unavailable"}),
    }
}

pub(crate) async fn dashboard_at(time: u64, seconds: u64) -> Value {
    if !enabled() {
        return json!({"status":"disabled"});
    }
    let (counts, durations) = tokio::join!(
        totals(t::COUNT, time, seconds),
        totals("agent360.operation.duration_seconds_sum", time, seconds)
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
    json!({"status":"ok","end":time,"seconds":seconds,"rows":rows})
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
    let service = std::env::var("OTEL_SERVICE_NAME").ok();
    for raw_span in remote.into_iter().flatten() {
        let Some(mut s) = span(raw_span, &id) else {
            continue;
        };
        if let Some(process) = raw_span["processID"]
            .as_str()
            .and_then(|key| payload.as_ref()?["data"][0]["processes"].get(key))
        {
            let resource = resource(process, service.as_deref());
            let total = process["tags"].as_array().map_or(0, Vec::len)
                + usize::from(process["serviceName"].is_string());
            s["withheld"]["resource"] =
                json!(total.saturating_sub(resource.as_object().map_or(0, |m| m.len())));
            s["resource"] = resource;
        }
        count += 1;
        issue(data, &s);
        let sid = s["context"]["span_id"].as_str().unwrap();
        if let Some(&i) = seen.get(sid) {
            for key in ["attributes", "resource", "withheld"] {
                if s[key].is_object() {
                    spans[i][key] = s[key].clone();
                }
            }
            if s["events"]
                .as_array()
                .is_some_and(|events| !events.is_empty())
            {
                spans[i]["events"] = s["events"].clone();
            }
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
    fn versioned_logs_use_reviewed_messages_only() {
        let mut row = json!({"outcome":"failure","agent360.reason":"timeout","_msg":"private","severity":"private"});
        let legacy = project_log(&row, "trace", "span", t::MODEL);
        assert!(legacy["message"].is_null() && legacy["severity"].is_null());
        row[attribute::LOG_VERSION] = json!("1");
        let entry = project_log(&row, "trace", "span", t::MODEL);
        assert_eq!(entry["severity"], "ERROR");
        assert_eq!(entry["message"], "Model request failed");
        assert!(!entry.to_string().contains("private"));
    }
    #[test]
    fn inspector_attribute_types_and_resource_boundary() {
        let id = "a".repeat(32);
        let process = json!({"serviceName":"agent360-gtm","tags":[
          {"key":"telemetry.sdk.name","value":"opentelemetry"},
          {"key":"telemetry.sdk.language","value":"rust"},
          {"key":"telemetry.sdk.version","value":"0.32.0"},
          {"key":"host.name","value":"private"},{"key":"telemetry.sdk.version","value":"private"}
        ]});
        assert_eq!(
            resource(&process, Some("agent360-gtm"))
                .as_object()
                .unwrap()
                .len(),
            4
        );
        assert!(resource(&process, Some("different"))["service.name"].is_null());
        assert!(!resource(&process, None).to_string().contains("private"));
        let raw = json!({"traceID":id,"spanID":"b".repeat(16),"operationName":"agent360.tool · qualify_lead","duration":1000,"startTime":50000,
            "tags":[{"key":"operation","value":"agent360.tool"},{"key":"outcome","value":"success"},
            {"key":"error","value":false},{"key":"span.kind","value":"internal"},
            {"key":"otel.scope.name","value":"agent360"},{"key":"gen_ai.tool.name","value":"qualify_lead"},
            {"key":"agent360.turn","value":"2"},{"key":"agent360.target","value":"https://private"},
            {"key":"exception.message","value":"private"},{"key":"agent360.question.ref","value":"private"}]});
        let safe = span(&raw, &id).unwrap();
        assert_eq!(safe["attributes"]["error"], false);
        assert_eq!(safe["attributes"]["agent360.turn"], "2");
        assert_eq!(safe["withheld"]["span"], 3);
        assert_eq!(safe["key_step"], true);
        assert_eq!(safe["key_step_source"], "legacy");
        let mut overridden = raw.clone();
        overridden["tags"]
            .as_array_mut()
            .unwrap()
            .push(json!({"key":"agent360.key_step","value":false}));
        let low = span(&overridden, &id).unwrap();
        assert_eq!(low["key_step"], false);
        assert_eq!(low["key_step_source"], "recorded");
        assert_eq!(safe["attributes"]["span.kind"], "internal");
        assert_eq!(safe["activity"]["turn"], 2);
        assert_eq!(safe["activity"]["tool"], "qualify_lead");
        assert!(!safe.to_string().contains("private"));
    }
    #[test]
    fn project_only_safe_fields_from_matching_trace() {
        let id = "a".repeat(32);
        let mut raw = json!({"traceID":id,"spanID":"b".repeat(16),"operationName":"agent360.policy","duration":4500,"startTime":65000,
            "tags":[{"key":"outcome","value":"fallback"},{"key":"agent360.reason","value":"qualification_missing"},{"key":"content","value":"private"}]});
        assert!(span(&raw, &"c".repeat(32)).is_none());
        raw["logs"] = json!([{"timestamp":66000,"fields":[{"key":"event","value":event::DIAGNOSTIC},{"key":"agent360.reason","value":"timeout"},{"key":"exception","value":"private"}]}]);
        let safe = span(&raw, &id).unwrap();
        assert_eq!(safe["events"][0]["reason"], "timeout");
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
