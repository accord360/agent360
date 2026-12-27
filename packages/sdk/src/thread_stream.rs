//! Optional private standalone stream storage. Only consumed text is saved on cancellation.
use crate::{BuiltAgent, Error, Generated, GenerationStream, Result, StateStore, VerifiedCaller};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThreadReply {
    pub message: String,
    pub text: String,
    pub interrupted: bool,
}
pub struct ThreadStream {
    stream: GenerationStream<String>,
    store: Arc<dyn StateStore>,
    scope: String,
    revision: u64,
    reply: ThreadReply,
}
fn scope(
    caller: &VerifiedCaller,
    application: &str,
    agent: &str,
    thread: &str,
    message: &str,
) -> Result<String> {
    if [application, agent, thread, message]
        .iter()
        .any(|id| id.trim().is_empty() || id.len() > 256)
    {
        return Err(Error("invalid private message identity".into()));
    }
    Ok(serde_json::json!(["thread-reply.v1", application, caller.id(), agent, thread]).to_string())
}
impl BuiltAgent {
    pub fn thread_stream(
        &self,
        store: Arc<dyn StateStore>,
        caller: &VerifiedCaller,
        application: &str,
        thread: &str,
        message: &str,
        input: impl Into<String>,
    ) -> Result<ThreadStream> {
        let scope = scope(
            caller,
            application,
            &self.definition().name,
            thread,
            message,
        )?;
        let stream_ready = tokio::runtime::Handle::try_current().is_ok()
            && matches!(
                self.definition().policy.strategy,
                crate::AgentStrategy::DefaultLoop
            );
        if !stream_ready
            || !store.capabilities().fenced_revisions
            || !store.capabilities().persistent
        {
            return Err(Error(
                "thread streaming requires a durable store and async default loop".into(),
            ));
        }
        let revision = store.compare_exchange(&scope, message, None, serde_json::Value::Null)?;
        Ok(ThreadStream {
            stream: self.stream(input)?,
            store,
            scope,
            revision,
            reply: ThreadReply {
                message: message.into(),
                text: String::new(),
                interrupted: false,
            },
        })
    }
    pub fn thread_reply(
        &self,
        store: &dyn StateStore,
        caller: &VerifiedCaller,
        application: &str,
        thread: &str,
        message: &str,
    ) -> Result<Option<ThreadReply>> {
        let scope = scope(
            caller,
            application,
            &self.definition().name,
            thread,
            message,
        )?;
        store
            .load(&scope, message)?
            .filter(|row| !row.value.is_null())
            .map(|row| {
                serde_json::from_value(row.value).map_err(|_| Error("invalid private reply".into()))
            })
            .transpose()
    }
}
impl ThreadStream {
    pub async fn next(&mut self) -> Result<Option<String>> {
        let Some(chunk) = self.stream.next().await else {
            return Ok(None);
        };
        if self.reply.text.len().saturating_add(chunk.len()) > 1048576 {
            self.stream.cancel();
            return Err(Error("thread reply exceeds one MiB".into()));
        }
        self.reply.text.push_str(&chunk);
        Ok(Some(chunk))
    }
    pub fn cancel(mut self) -> Result<ThreadReply> {
        self.stream.cancel();
        self.reply.interrupted = true;
        if !self.reply.text.is_empty() {
            self.store.compare_exchange(
                &self.scope,
                &self.reply.message,
                Some(self.revision),
                serde_json::json!(&self.reply),
            )?;
        }
        Ok(self.reply)
    }
    pub async fn finish(mut self) -> Result<Generated<String>> {
        let result = self.stream.finish().await?;
        if result.object.len() > 1048576 {
            return Err(Error("thread reply exceeds one MiB".into()));
        }
        self.reply.text.clone_from(&result.object);
        self.store.compare_exchange(
            &self.scope,
            &self.reply.message,
            Some(self.revision),
            serde_json::json!(&self.reply),
        )?;
        Ok(result)
    }
}
