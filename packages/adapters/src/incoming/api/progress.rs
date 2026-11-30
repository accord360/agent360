//! Per-request, bounded live status stream. Execution continues after disconnect.
use agent360_core::{AgentProgress, ProgressSink};
use axum::response::sse::Event;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc::{self, Receiver, SyncSender, TrySendError},
};

struct Sink {
    sender: Mutex<(u64, SyncSender<(u64, AgentProgress)>)>,
    dropped: Arc<AtomicU64>,
}
impl ProgressSink for Sink {
    fn emit(&self, progress: AgentProgress) {
        if let Ok(mut state) = self.sender.lock() {
            state.0 += 1;
            if matches!(
                state.1.try_send((state.0, progress)),
                Err(TrySendError::Full(_))
            ) {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}
pub(super) struct LiveProgress {
    receiver: Receiver<(u64, AgentProgress)>,
    dropped: Arc<AtomicU64>,
}
pub(super) fn channel() -> (Arc<dyn ProgressSink>, LiveProgress) {
    let (sender, receiver) = mpsc::sync_channel(256);
    let dropped = Arc::new(AtomicU64::new(0));
    (
        Arc::new(Sink {
            sender: Mutex::new((0, sender)),
            dropped: dropped.clone(),
        }),
        LiveProgress { receiver, dropped },
    )
}
impl LiveProgress {
    pub fn drain(&self, queue: &mut std::collections::VecDeque<Event>) {
        while let Ok((sequence, progress)) = self.receiver.try_recv() {
            let active = !matches!(
                progress.phase,
                agent360_core::AgentPhase::Completed
                    | agent360_core::AgentPhase::Failed
                    | agent360_core::AgentPhase::Cancelled
                    | agent360_core::AgentPhase::DeadlineExceeded
            );
            queue.push_back(Event::default().event("agent_status").data(serde_json::json!({"sequence":sequence,"status":progress,"message":progress.message(),"active":active}).to_string()));
        }
        let dropped = self.dropped.swap(0, Ordering::Relaxed);
        if dropped > 0 {
            queue.push_back(
                Event::default()
                    .event("agent_status_gap")
                    .data(serde_json::json!({"dropped":dropped}).to_string()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::response::{IntoResponse, Sse};
    #[tokio::test]
    async fn bounded_status_channel_preserves_order_reports_overflow_and_tolerates_disconnect() {
        let (sink, live) = channel();
        for _ in 0..300 {
            sink.emit(AgentProgress {
                agent: "main".into(),
                phase: agent360_core::AgentPhase::ModelStarted,
                tool: None,
            });
        }
        let mut queue = std::collections::VecDeque::new();
        live.drain(&mut queue);
        assert_eq!(queue.len(), 257);
        let response = Sse::new(futures_util::stream::iter(
            queue.into_iter().map(Ok::<_, std::convert::Infallible>),
        ))
        .into_response();
        let text = String::from_utf8(
            axum::body::to_bytes(response.into_body(), 1024 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(text.contains("event: agent_status_gap"));
        assert!(text.contains("\"dropped\":44"));
        assert!(text.find("\"sequence\":1,").unwrap() < text.find("\"sequence\":256,").unwrap());
        drop(live);
        sink.emit(AgentProgress {
            agent: "main".into(),
            phase: agent360_core::AgentPhase::Completed,
            tool: None,
        });
    }
}
