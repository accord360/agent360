# Proposal

## Why

Scheduled workflow fan-out is verified with an offline sink. Testing real notification delivery now requires a Slack sink and explicit routing to existing or new canonical conversations, without manufacturing recipients or using model calls.

## What Changes

- Add shared notification content and conversation destination contracts over the existing delivery interface.
- Register application-owned notification routes; resolve verified recipient links, authorize senders, snapshot destinations and record delivered messages in canonical conversation history.
- Bind live Slack delivery during API bootstrap using the already configured installation. Existing conversations reply to their mapped thread; new conversations start a bot DM message/thread using chat.postMessage and its confirmed receipt.
- Add an operator-only GTM notification webhook preparing a bounded batch and ordinary delivery children. Keep recurring live cron disabled; verify cron with fixtures and webhook with the confirmed live test recipient.
- Persist receipts and uncertainty before allowing retries; preserve cancellation, deadlines and per-child inspection.
- Test multiple fixture users and both destinations. Live testing is limited to explicitly confirmed linked members, currently U07R1JUBRUZ. A second real member remains user input, not an invented identity.

## Capabilities

### New Capabilities

- `conversation-notifications`: Authorized notification routing, live Slack transport binding, durable receipts and replyable conversation recording over the outbound-delivery contracts introduced by scheduled-workflow-fanout.

### Modified Capabilities
- `conversation-memory`: Delivered proactive notifications become canonical conversation messages with stable sender/run provenance; recipient replies retain notification context across restarts.

## Impact

Core owns neutral notification DTOs and optional delivery reconciliation. Application owns destination authorization, stable planning and history. Adapters own Slack requests, credentials and live transport binding. GTM owns the test webhook/graphs and explicit sender policy. No automatic audience enumeration, business digest generation, recurring live schedule or paid inference is added. Existing uncommitted work is preserved.
