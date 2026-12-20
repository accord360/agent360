# Tasks

## 1. Notification routing and conversation state

- [x] 1.1 Add shared notification contracts and application route registration/binding; verify existing delivery contracts remain compatible and unbound routes reject sends.
- [x] 1.2 Implement authorized whole-batch preparation, stable destination plans, canonical conversation history and surface links; test cross-user denial, existing/new destinations and contextual replies after restart.

## 2. Slack transport and example workflow

- [x] 2.1 Bind the configured Slack installation to notification routes at API startup and implement durable classified posting/receipt/reconciliation behavior; test local Slack fixtures including rate limits and interruption without duplicate posts.
- [x] 2.2 Add an explicit operator-only GTM notification webhook and bounded delivery children; test multi-recipient webhook and simulated cron execution without paid models or automatic live schedules, and document payloads and reply behavior.

## 3. Verification and bounded live test

- [x] 3.1 Run required formatting, locked checks, strict Clippy, workspace tests and OpenSpec validation; preserve prior harness behavior and record actual verification.
- [x] 3.2 Rebuild only the API and run a labeled bounded webhook test for the confirmed linked member, covering an existing and a new conversation; verify real receipts, persisted children/history and repeat-event deduplication without inventing a second recipient.
