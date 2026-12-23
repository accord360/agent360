//! Built-in message steps. Applications supply bindings, never delivery implementations.
use crate::{DeliveryInput, FanOutInput, TypedStep};
pub use agent360_application::messaging::{
    Card, Content, Destination, MessageContent, Mode, Notice, NotificationReport,
    NotificationResult, NotificationWebhook, Producer, ReactWeb, RecipientResult, Reply, Slack,
    SurfaceConverter, Validated, content, preview, reply_content,
};
use agent360_application::messaging::{Kind, MessagingTask};
fn step<I, O>(id: impl Into<String>, kind: Kind, sink: String, max: usize) -> TypedStep<I, O> {
    TypedStep::messaging(
        MessagingTask {
            kind,
            sink,
            max,
            mode: Mode::Auto,
            producer: None,
            delivery_input: false,
            keyed_child: None,
        },
        id.into(),
    )
}
/// Continue the verified originating DM or authorized shared thread.
pub fn reply(id: impl Into<String>) -> TypedStep<Content, Reply> {
    step(id, Kind::Reply, String::new(), 1)
}
pub fn notify(
    id: impl Into<String>,
    sink: impl Into<String>,
) -> TypedStep<Notice, NotificationResult> {
    step(id, Kind::Notify, sink.into(), 1)
}
pub fn notify_group(
    id: impl Into<String>,
    sink: impl Into<String>,
    limit: usize,
) -> TypedStep<Vec<Notice>, NotificationReport> {
    step(id, Kind::NotifyGroup, sink.into(), limit)
}

/// Ready-to-copy React consumer for ReactWeb. Map the shadcn/ui import to your
/// local components and include the TSX in Tailwind's source detection.
pub const REACT_CHAT_TSX: &str = include_str!("../ui/ReactChat.tsx");

/// Bind SDK Notify to an existing delivery workflow with a canonical recipient and new private conversation intent.
pub fn notify_delivery(
    id: impl Into<String>,
    sink: impl Into<String>,
) -> TypedStep<DeliveryInput, NotificationResult> {
    TypedStep::messaging(
        MessagingTask {
            kind: Kind::Notify,
            mode: Mode::FinalOnly,
            sink: sink.into(),
            max: 1,
            producer: None,
            delivery_input: true,
            keyed_child: None,
        },
        id.into(),
    )
}
/// Preserve a keyed webhook's child keys and existing named delivery workflow.
pub fn notify_keyed_group(
    id: impl Into<String>,
    sink: impl Into<String>,
    workflow: impl Into<String>,
    limit: usize,
) -> TypedStep<FanOutInput, NotificationReport> {
    TypedStep::messaging(
        MessagingTask {
            kind: Kind::NotifyGroup,
            mode: Mode::FinalOnly,
            sink: sink.into(),
            max: limit,
            producer: None,
            delivery_input: false,
            keyed_child: Some(workflow.into()),
        },
        id.into(),
    )
}
