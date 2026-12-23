# Triggered conversation notifications

Notifications now run through the same durable parent/child workflow and delivery
contracts as the fixture digest. The GTM application exposes an explicit test
webhook. It does not enable a repeating live cron job or invoke a model to send.

## Send a bounded test batch

With the API using its configured live Slack connection, POST an authenticated
request to `/v1/webhooks/notification-test`:

```json
{
  "event_id": "notification-test-001",
  "payload": {
    "items": [
      {
        "key": "first-recipient",
        "input": {
          "recipient": "canonical-user-id",
          "content": {
            "text": "Notification test: reply in this thread to continue.",
            "conversation": { "kind": "new" }
          }
        }
      },
      {
        "key": "new-thread",
        "input": {
          "recipient": "another-canonical-user-id",
          "content": {
            "text": "Notification test: a new conversation.",
            "conversation": { "kind": "new" }
          }
        }
      }
    ]
  }
}
```

Recipients are canonical `users.user_id` values, not unverified Slack member IDs.
Each needs a verified surface account for the selected Slack installation. The
GTM demo explicitly grants its configured demo owner notification send permission;
other callers fail closed. Hosts can grant a route-specific sender with
`NotificationRoute::allow_sender` or configure an operator. Registered cron service
execution is also supported. No account is created or linked merely by naming it
in the webhook payload.

The preparation step validates the whole batch before child admission, including
sender, recipient, agent, installation and conversation ownership. This example
allows at most 16 destinations with two concurrent children. Each key must be
unique. Repeating the same event ID and identical payload reuses the parent and
receipts. A changed payload under the same event ID is rejected.

Inspect `GET /v1/runs/{parent}` and `/v1/runs/{parent}/children`; SQL `workflow_runs`
retains the parent/child and trigger IDs. A confirmed child's receipt metadata
includes `conversation_id`, `thread_ref`, channel and message timestamp. Failed
children use the existing explicit retry controls; uncertain sends require
operator reconciliation, not a blind retry.

## New private conversations

Reply continues the verified originating conversation. Notify and Notify Group reject existing destinations, channel overrides and duplicate recipients. For a daily sales digest, resolve the authorized Sales roster before constructing the batch. Only selected users get a message. Each gets a separate root. Use Notify for a single recipient.

A new destination allocates a stable canonical conversation identity before the
send. Slack receives a new bot DM root message; it opens the DM if necessary or
reuses the existing DM channel. This starts a new message thread, not a second DM
channel for the same user/bot. New destinations omit `thread_ts`. This uses the installation's existing `chat:write`
scope: [Slack chat.postMessage documentation](https://docs.slack.dev/reference/methods/chat.postMessage/).
No additional `im:write` scope or manifest change is required for this path.

After confirmation, the application records the agent-authored notification once
in canonical history and links the surface thread. **Reply in the notification
thread** to continue with the agent using that context, including after restart.
A new unthreaded message in the DM can start a separate conversation under Slack's
normal routing. The GTM app retains its existing bounded conversation history and
lead-detail grounding behavior.

## Recovery, transport binding and limits

The application owns notification DTOs, recipient authorization, stable destination
plans and history. API startup binds registered `NotificationRoute` sinks to the
already authenticated Slack connection. Missing live bindings reject delivery;
credentials are never embedded in workflow inputs. Embedded SDK hosts can bind
other transports explicitly with `bind_notification_transport`.

Slack persists a request-bound claim before posting, then saves the full confirmed
receipt. A crash while a send is unconfirmed is uncertain. Its `recorded` capability
reads durable outcomes without network calls. Maintenance can finish local history
and thread linking from a confirmed receipt even if the original run stopped.
History recovery never sends a message. The API resumes accepted workflow work
at startup and on each maintenance tick, independently of whether cron admission
is enabled. Operator `reconcile_delivery` coordinates
the adapter's ledger with the shared delivery record, recording a verified receipt
or a verified safe retry decision. Retry-after bounds remain enforced.

Transport calls honor the remaining deadline up to the Slack client timeout;
custom synchronous adapters remain cooperative. Production distributed leases,
provider-independent exactly-once external effects, automatic audience discovery,
production schedules and business digest generation remain outside this change.
Cron multi-recipient behavior and contextual replies are tested with local fixtures;
a live multi-user acceptance run requires separately confirmed linked recipients.

## Direct webhook binding

Register a verified notification route and use the SDK binding in the application configuration. The SDK registers the webhook trigger, runs Notify Group and manages one Notify execution per recipient.

```rust
use agent360_sdk::messaging::NotificationWebhook;

config.notification_webhooks.push(NotificationWebhook {
    trigger: "notification-test".into(),
    sink: "slack-notifications".into(),
    limit: 16,
    previous: vec![], // A new application has no retired webhook destinations.
});
```

The trigger points to the notification route in the catalog. Studio lists eight project workflows in the GTM example. Internal SDK runs remain inspectable by authorized callers. The webhook accepts 2–16 distinct authorized recipients and preserves caller-supplied keys. Each transport request carries `text`, `a2ui` and a converted `ui` view. Read results from `children[i].content`.

GTM release v3 maps the prior v1 and v2 webhook receipts back to `notification-batch`. Retired batch and `notification-delivery` graphs are compiled only for replay, pending work and eligible retries with the original release, child IDs and receipts. Keep these release mappings as long as that state must be recoverable. New webhook calls require no project delivery graphs.
