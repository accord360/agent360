# Verification

Verified 2026-11-30.

- Required formatting, locked workspace checking, strict all-target Clippy and
  repository pre-commit hook passed. Workspace tests: 171 passed, zero failed;
  two opt-in PostgreSQL tests remain ignored in this default run. This change adds
  no SQL migration; PostgreSQL migration acceptance is recorded in the dependency.
- Local Slack protocol fixtures prove existing/new DM posting, Markdown blocks,
  receipt persistence across SQLite reopen, immutable send identities, rate-limit
  classification, uncertainty blocking and explicit safe reconciliation.
- Notification integration fixtures prove three-recipient cron execution,
  unauthorized/invalid/unbound batch rejection before sends, existing/new history,
  actual Slack reply-adapter routing after restart and conversation isolation.
- A crash-after-confirmation fixture proves that receipt recovery can finish local
  conversation history even after the original root is stopped, without another send.
- The actual API regression test admits a webhook after startup and verifies its
  children complete with cron admission disabled. This closes the observed gap
  where periodic API maintenance drained Slack replies and admitted cron roots
  but did not resume newly queued workflow children.
- Rebuilt only the Compose API, preserving PostgreSQL, its volume, verified user
  links, local database access and unrelated services. Existing scopes were reused.
- The first live test exposed the maintenance gap and sent no messages. Its queued
  root was explicitly cancelled before deployment of the fix; the original deadline
  and cancellation were preserved rather than bypassed.
- A fresh live webhook run `4266dee6bc595f78d23a24cb64b85a40` succeeded with two
  independently confirmed delivery children for the user-confirmed member
  U07R1JUBRUZ: one existing conversation and one new conversation. The API receipts,
  canonical history and thread mappings were persisted. Duplicate webhook replay
  reused the same successful root and did not post again.
- Strict all-artifact OpenSpec validation and diff/whitespace checks passed.

No model inference, email delivery or recurring live cron schedule was used by
these tests. Multiple actual humans were not live-tested: only one Slack member
is confirmed/linked; a second linked recipient remains required for that acceptance.
Contextual follow-up is verified with fixtures through the real Slack normalization
path after restart; no synthetic message was sent impersonating the user. The user
can reply in either delivered thread to continue normally with GTM Bot.

Transport effects remain cooperative and uncertain sends require reconciliation.
No distributed leases or arbitrary exactly-once external delivery are claimed.
