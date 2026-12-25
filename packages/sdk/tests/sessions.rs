use agent360_sdk::{
    AccessRequest, Grant, ModelProvider, ModelRequest, ModelResponse, ModelResult, Operation,
    RunStatus, prelude::*,
};
use std::{
    future::{Future, poll_fn},
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        mpsc,
    },
    task::Poll,
    time::Duration,
};
use tokio::sync::oneshot;

const TIMEOUT: Duration = Duration::from_secs(10);

struct BlockingProvider {
    started: Mutex<Option<oneshot::Sender<()>>>,
    release: Mutex<mpsc::Receiver<()>>,
    calls: Arc<AtomicUsize>,
}
impl ModelProvider for BlockingProvider {
    fn complete(&self, request: &ModelRequest) -> ModelResult<ModelResponse> {
        if self.calls.fetch_add(1, SeqCst) == 0 {
            self.started
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .send(())
                .unwrap();
            self.release.lock().unwrap().recv_timeout(TIMEOUT).unwrap();
        }
        Ok(ModelResponse::text(
            "fixture",
            request.messages.last().unwrap().text_content(),
        ))
    }
}

struct Fixture {
    builder: ApplicationBuilder,
    started: oneshot::Receiver<()>,
    release: mpsc::Sender<()>,
    calls: Arc<AtomicUsize>,
}
fn fixture() -> Result<Fixture> {
    let (tx, started) = oneshot::channel();
    let (release, rx) = mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let model = Model::new(
        BlockingProvider {
            started: Mutex::new(Some(tx)),
            release: Mutex::new(rx),
            calls: calls.clone(),
        },
        "fixture",
    );
    let agent = |name| {
        AgentBuilder::new(name)
            .model(model.clone())
            .short_term_memory(8)
            .build()
    };
    let builder = ApplicationBuilder::new("sessions")
        .agent(agent("one")?)
        .agent(agent("two")?);
    Ok(Fixture {
        builder,
        started,
        release,
        calls,
    })
}

// Poll each competitor once, in a known order, while the first worker is blocked.
async fn pending<F: Future>(mut f: Pin<&mut F>) {
    poll_fn(|cx| {
        assert!(f.as_mut().poll(cx).is_pending());
        Poll::Ready(())
    })
    .await;
}

#[tokio::test]
async fn ordered_submission_reuses_receipts_and_serializes_legacy_chat_across_agents() -> Result<()>
{
    let f = fixture()?;
    let host = f.builder.build()?;
    let caller = VerifiedCaller::new("alice")?;
    let first = host.session("one", caller.clone(), "thread")?;
    let task = tokio::spawn(async move { first.submit("alpha", "a").await });
    tokio::time::timeout(TIMEOUT, f.started)
        .await
        .unwrap()
        .unwrap();

    let queue = host.session("one", caller.clone(), "thread")?;
    let reject = host
        .session("one", caller.clone(), "thread")?
        .busy_policy(BusyPolicy::Reject);
    let other = host
        .session("two", caller.clone(), "thread")?
        .busy_policy(BusyPolicy::Reject);
    let accepted = reject.submit("alpha", "a").await?;
    assert!(reject.submit("changed", "a").await.is_err());
    assert_eq!(
        other.submit("beta", "b").await.unwrap_err().0,
        "session busy"
    );
    let mut duplicate = std::pin::pin!(queue.submit("alpha", "a"));
    let mut second = std::pin::pin!(queue.submit("beta", "b"));
    let mut chat = host.chat("two", caller.clone(), "thread")?;
    let mut third = std::pin::pin!(chat.send("gamma"));
    pending(duplicate.as_mut()).await;
    pending(second.as_mut()).await;
    pending(third.as_mut()).await;
    assert_eq!(f.calls.load(SeqCst), 1);

    f.release.send(()).unwrap();
    let id = task.await.unwrap()?;
    assert_eq!(accepted, id);
    assert_eq!(duplicate.await?, id);
    let second_id = second.await?;
    assert_ne!(id, second_id);
    let conversation = third.await?.conversation.unwrap();
    assert_eq!(queue.submit("alpha", "a").await?, id);
    assert!(queue.submit("changed", "a").await.is_err());
    assert!(queue.submit("alpha", " ").await.is_err());
    assert_eq!(f.calls.load(SeqCst), 3);
    let saved = host.application().conversation(&caller, &conversation)?;
    let texts: Vec<_> = saved
        .messages
        .iter()
        .filter(|m| m.author == "alice")
        .map(|m| m.content.as_str().unwrap())
        .collect();
    assert_eq!(texts, ["alpha", "beta", "gamma"]);
    assert_eq!(saved.messages.len(), 6);
    Ok(())
}

#[tokio::test]
async fn independent_threads_and_principals_do_not_share_keys_or_conversation() -> Result<()> {
    let f = fixture()?;
    let host = f.builder.build()?;
    let alice = VerifiedCaller::new("alice")?;
    let bob = VerifiedCaller::new("bob")?;
    let first = host.session("one", alice.clone(), "thread")?;
    let task = tokio::spawn(async move { first.submit("private", "key").await });
    tokio::time::timeout(TIMEOUT, f.started)
        .await
        .unwrap()
        .unwrap();
    let independent = |user: VerifiedCaller, thread| {
        let session = host
            .session("one", user, thread)
            .unwrap()
            .busy_policy(BusyPolicy::Reject);
        async move {
            tokio::time::timeout(TIMEOUT, session.submit("other", "key"))
                .await
                .unwrap()
        }
    };
    let foreign = independent(bob.clone(), "thread").await?;
    let separate = independent(alice.clone(), "other").await?;
    let different_target = host
        .session("two", bob.clone(), "thread")?
        .submit("different", "key")
        .await?;
    assert_ne!(different_target, foreign);
    f.release.send(()).unwrap();
    let id = task.await.unwrap()?;
    assert_ne!(id, separate);
    assert_ne!(id, foreign);
    let run = host.run_handle(id.clone(), alice).inspect()?;
    assert_eq!(run.status, RunStatus::Succeeded);
    assert!(host.run_handle(id, bob.clone()).inspect().is_err());
    assert!(
        host.application()
            .conversation(&bob, run.context.conversation.as_ref().unwrap())
            .is_err()
    );
    assert!(
        !host
            .run_handle(foreign, bob)
            .inspect()?
            .output
            .unwrap()
            .to_string()
            .contains("private")
    );
    Ok(())
}

#[tokio::test]
async fn revoked_while_queued_blocks_new_work_and_receipt_lookup() -> Result<()> {
    let f = fixture()?;
    let enabled = Arc::new(AtomicBool::new(true));
    let live = enabled.clone();
    let host = f
        .builder
        .authorizer(move |request: &AccessRequest| {
            let expired =
                matches!(request.operation, Operation::Dispatch { .. }) && !live.load(SeqCst);
            Some(Grant {
                request: request.clone(),
                expires_at_ms: if expired { 0 } else { u64::MAX },
            })
        })
        .build()?;
    let caller = VerifiedCaller::new("alice")?;
    let first = host.session("one", caller.clone(), "thread")?;
    let task = tokio::spawn(async move { first.submit("first", "a").await });
    tokio::time::timeout(TIMEOUT, f.started)
        .await
        .unwrap()
        .unwrap();
    let session = host.session("one", caller.clone(), "thread")?;
    let mut queued = std::pin::pin!(session.submit("second", "b"));
    pending(queued.as_mut()).await;
    enabled.store(false, SeqCst);
    let reject = host
        .session("one", caller.clone(), "thread")?
        .busy_policy(BusyPolicy::Reject);
    assert_eq!(
        reject.submit("first", "a").await.unwrap_err().0,
        "operation denied"
    );
    f.release.send(()).unwrap();
    let id = task.await.unwrap()?;
    assert_eq!(queued.await.unwrap_err().0, "operation denied");
    assert!(session.submit("first", "a").await.is_err());
    let conversation = host
        .application()
        .graph_run(&id)?
        .context
        .conversation
        .unwrap();
    assert_eq!(
        host.application()
            .conversation(&caller, &conversation)?
            .messages
            .len(),
        2
    );
    assert_eq!(f.calls.load(SeqCst), 1);
    Ok(())
}

#[tokio::test]
async fn dropped_submitter_does_not_unlock_a_running_worker() -> Result<()> {
    let f = fixture()?;
    let host = f.builder.build()?;
    let caller = VerifiedCaller::new("alice")?;
    let first = host.session("one", caller.clone(), "thread")?;
    let task = tokio::spawn(async move { first.submit("first", "a").await });
    tokio::time::timeout(TIMEOUT, f.started)
        .await
        .unwrap()
        .unwrap();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    let reject = host
        .session("one", caller.clone(), "thread")?
        .busy_policy(BusyPolicy::Reject);
    assert_eq!(
        reject.submit("second", "b").await.unwrap_err().0,
        "session busy"
    );
    let id = reject.submit("first", "a").await?;
    f.release.send(()).unwrap();
    let queue = host.session("one", caller, "thread")?;
    assert_eq!(queue.submit("first", "a").await?, id);
    assert_eq!(f.calls.load(SeqCst), 1);
    Ok(())
}

#[tool(args)]
fn echo(text: String) -> String {
    text
}

#[tokio::test]
async fn request_identity_survives_reopening_storage_and_is_scoped_by_application() -> Result<()> {
    let path = std::env::temp_dir().join(format!(
        "agent360-session-{}.sqlite",
        agent360_core::telemetry::TraceContext::fresh().trace_id
    ));
    let open = |application: &str| {
        let db = Arc::new(agent360_sdk::SqliteStore::open(&path)?);
        ApplicationBuilder::new(application)
            .storage(db)
            .agent(
                AgentBuilder::new("helper")
                    .model(Model::new(EchoProvider, "fixture/echo"))
                    .tool(echo::register())
                    .build()?,
            )
            .build()
    };
    let caller = VerifiedCaller::new("alice")?;
    let id = open("example")?
        .session("helper", caller.clone(), "thread")?
        .submit("message", "request")
        .await?;
    {
        let host = open("example")?;
        let session = host.session("helper", caller.clone(), "thread")?;
        assert_eq!(session.submit("message", "request").await?, id);
        assert!(session.submit("different", "request").await.is_err());
        let run = host.run_handle(&id, caller.clone()).inspect()?;
        assert_eq!(run.status, RunStatus::Succeeded);
        let conversation = host
            .application()
            .conversation(&caller, run.context.conversation.as_ref().unwrap())?;
        assert_eq!(
            conversation
                .messages
                .iter()
                .filter(|m| m.author == "alice")
                .count(),
            1
        );
    }
    let other = open("other")?
        .session("helper", caller, "thread")?
        .submit("message", "request")
        .await?;
    assert_ne!(id, other);
    std::fs::remove_file(path).unwrap();
    Ok(())
}

#[tokio::test]
async fn observer_detach_during_generation_is_read_only_and_revocable() -> Result<()> {
    use agent360_sdk::Observation;
    let f = fixture()?;
    let allowed = Arc::new(AtomicBool::new(true));
    let permit = allowed.clone();
    let host = f
        .builder
        .authorizer(move |r: &AccessRequest| {
            if matches!(r.operation, Operation::SubscribeRun(_)) && !permit.load(SeqCst) {
                return None;
            }
            Some(Grant {
                request: r.clone(),
                expires_at_ms: u64::MAX,
            })
        })
        .build()?;
    let caller = VerifiedCaller::new("reader")?;
    let session = host.session("one", caller.clone(), "thread")?;
    let task = tokio::spawn(async move { session.submit("hello", "key").await });
    tokio::time::timeout(TIMEOUT, f.started)
        .await
        .unwrap()
        .unwrap();
    let id = host
        .session("one", caller.clone(), "thread")?
        .busy_policy(BusyPolicy::Reject)
        .submit("hello", "key")
        .await?;
    let handle = host.run_handle(&id, caller.clone());
    let Observation::Committed {
        cursor, transient, ..
    } = handle.observe(None)?
    else {
        panic!()
    };
    assert_eq!(transient, ["model_delta", "progress"]);
    drop(handle);
    f.release.send(()).unwrap();
    assert_eq!(task.await.unwrap()?, id);
    let handle = host.run_handle(id, caller);
    let Observation::Committed { events, status, .. } = handle.observe(Some(cursor.clone()))?
    else {
        panic!()
    };
    assert_eq!(status, RunStatus::Succeeded);
    assert!(!events.is_empty() && events.iter().all(|e| e.sequence > cursor.sequence));
    allowed.store(false, SeqCst);
    assert!(handle.observe(Some(cursor)).is_err());
    assert_eq!(f.calls.load(SeqCst), 1);
    Ok(())
}
