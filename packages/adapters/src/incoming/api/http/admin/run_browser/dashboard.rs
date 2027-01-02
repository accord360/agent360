//! Aggregate only the caller's authorized summaries, before display pagination.
use super::*;
use crate::observability::victoria;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Window {
    hours: u64,
    #[serde(default)]
    latest: bool,
}

#[derive(Default)]
struct Stats {
    count: usize,
    succeeded: usize,
    failed: usize,
    cancelled: usize,
    durations: Vec<u64>,
}
impl Stats {
    fn add(&mut self, row: &Value) {
        self.count += 1;
        match row["status"].as_str() {
            Some("succeeded") => self.succeeded += 1,
            Some("failed") => self.failed += 1,
            Some("cancelled") => self.cancelled += 1,
            _ => return,
        }
        if let Some(ms) = row["duration_ms"].as_u64() {
            self.durations.push(ms)
        }
    }
    fn finish(mut self) -> Value {
        self.durations.sort_unstable();
        let n = self.durations.len();
        let percentile = |p: usize| (n > 0).then(|| self.durations[(n * p).div_ceil(100) - 1]);
        json!({"count":self.count,"succeeded":self.succeeded,"failed":self.failed,"cancelled":self.cancelled,
            "timed":n,"p50":percentile(50),"p95":percentile(95),"p99":percentile(99)})
    }
}
const BUCKETS: usize = 12;
fn summarize(mut rows: Vec<Value>, end: u64, seconds: u64) -> Value {
    let start = (end - seconds) * 1000;
    let width = seconds * 1000 / BUCKETS as u64;
    let mut untimed = 0;
    rows.retain(|row| match row["created_ms"].as_u64() {
        Some(ms) => (start..end * 1000).contains(&ms),
        None => {
            untimed += 1;
            false
        }
    });
    let mut total = Stats::default();
    let mut buckets = std::array::from_fn::<_, BUCKETS, _>(|_| Stats::default());
    for row in &rows {
        total.add(row);
        let index = (row["created_ms"].as_u64().unwrap() - start) / width;
        buckets[index as usize].add(row);
    }
    let order = Search::default();
    rows.sort_by(|a, b| order.compare(a, b));
    let failures: Vec<_> = rows
        .iter()
        .filter(|r| r["status"] == "failed")
        .take(5)
        .collect();
    json!({"start":start,"end":end*1000,"untimed":untimed,"stats":total.finish(),"buckets":buckets.map(Stats::finish),
        "failures":failures,"recent":rows.iter().take(5).collect::<Vec<_>>()})
}

pub(super) async fn overview(rows: Vec<Value>, window: Window) -> Reply {
    if !matches!(window.hours, 1 | 6 | 24 | 168 | 720) {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            Error("Invalid dashboard window".into()),
        ));
    }
    // The exclusive end must include runs created in the current second.
    let now = agent360_core::unix_time_ms() / 1000 + 1;
    let seconds = window.hours * 3600;
    let end = if window.latest {
        rows.iter()
            .filter_map(|r| r["created_ms"].as_u64())
            .map(|ms| ms / 1000 + 1)
            .filter(|&t| t <= now)
            .max()
            .unwrap_or(now)
            .max(seconds)
    } else {
        now
    };
    let Json(mut data) = query(move || Ok(summarize(rows, end, seconds))).await?;
    let (metrics, complete) = tokio::join!(victoria::dashboard_at(end, seconds), async {
        if !victoria::enabled() {
            return true;
        }
        let mut complete = true;
        for key in ["failures", "recent"] {
            if let Some(rows) = data[key].as_array_mut() {
                complete &= victoria::diagnostic_rows(rows).await;
            }
        }
        complete
    });
    data["metrics"] = metrics;
    data["diagnostics_partial"] = json!(!complete);
    Ok(Json(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_range_before_page_limits_with_exclusive_end() {
        let mut rows:Vec<_>=(1..=300).map(|n|json!({"id":n.to_string(),"created_ms":3600000+n,"status":"succeeded","duration_ms":n})).collect();
        rows.extend([
            json!({"created_ms":3600000,"status":"failed"}),
            json!({"created_ms":7199999,"status":"running"}),
            json!({"created_ms":7200000,"status":"failed"}),
            json!({"status":"failed"}),
        ]);
        let data = summarize(rows, 7200, 3600);
        assert_eq!(
            data["stats"],
            json!({"count":302,"succeeded":300,"failed":1,"cancelled":0,"timed":300,"p50":150,"p95":285,"p99":297})
        );
        assert_eq!(data["buckets"][0]["count"], 301);
        assert_eq!(data["buckets"][11]["count"], 1);
        assert!(data["buckets"][11]["p95"].is_null());
        assert_eq!(data["untimed"], 1);
        assert_eq!(data["recent"].as_array().unwrap().len(), 5);
        assert_eq!(data["failures"].as_array().unwrap().len(), 1);
    }
}
