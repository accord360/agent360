# Implementation tasks

## 1. Transactional state revisions

- [x] 1.1 Define the store contract around `Store::capabilities() -> StoreCaps`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/storage/src/database.rs`.
- [x] 1.2 Implement the behavior to atomically commit journal entries, checkpoint revisions and outgoing intents on capable stores. Verify with a regression test that when a write fails after staging a checkpoint, reopening either SQL backend exposes only the previous complete revision.
- [x] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reopen migrated SQLite and PostgreSQL snapshots and race stale writes.

## 2. Pinned workflow plans

- [x] 2.1 Define the workflow contract around `WorkflowBuilder::compile() -> VersionedPlan`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/runtime/src/graph.rs`.
- [x] 2.2 Implement the behavior to bind input schemas, branches, joins and nested steps to the admitted plan revision. Verify with a regression test that when an incompatible plan replaces one awaiting a join, the original plan continues or reports incompatibility without replaying completed branches.
- [x] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Replay a completed join without duplicating branches and reject incompatible schemas.

## 3. Fenced worker claims

- [x] 3.1 Define the worker contract around `WorkQueue::claim(WorkerId, Ttl) -> Lease`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [x] 3.2 Implement the behavior to issue expiring claims with increasing fences and check ownership at every durable transition. Verify with a regression test that when a suspended worker returns after another worker takes over, only the current owner can commit or issue new effects.
- [x] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Drop a stale commit after lease loss and recover under contention.

## 4. Recoverable subscriptions

- [x] 4.1 Define the bus contract around `EventBus::subscribe(Topic, After) -> Subscription`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/core/src/platform.rs`.
- [x] 4.2 Implement the behavior to persist acknowledged offsets per authorized subscriber and catch up from journal sequence after lost notifications. Verify with a regression test that when a notification is lost before subscriber restart, the missing event is read from history and acknowledged without triggering the run again.
- [x] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Recover from dropped wakeups using the journal as authority.

## 5. Independent execution branches

- [x] 5.1 Define the fork contract around `RunAdmin::fork(CheckpointRef, EffectPolicy) -> RunId`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/runtime/src/graph.rs`.
- [x] 5.2 Implement the behavior to create a distinct run from an authorized compatible checkpoint with parent lineage and external effects disabled by default. Verify with a regression test that when a fork reaches a previously approved external write, the parent remains unchanged and no approval or write authority transfers.
- [x] 5.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Fork keeps parent immutable and disables external effects by default.

## 6. Durable schedule occurrences

- [x] 6.1 Define the schedule contract around `ScheduleStore::due(Clock, Cursor) -> Batch`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [x] 6.2 Implement the behavior to persist timezone, missed-tick policy and stable occurrence identity across worker restarts. Verify with a regression test that when two workers claim the same due occurrence during a clock change, only one dispatch is admitted for that identity.
- [x] 6.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Simulate missed ticks, timezone transitions and duplicate fire.

## 7. Scoped durable signals

- [x] 7.1 Define the signal contract around `Inbox::push(Subject, SignalId, Payload) -> Ack`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/notifications.rs`.
- [x] 7.2 Implement the behavior to bind each signal to an authorized target and deduplicate by source, target and signal identity. Verify with a regression test that when a sender retries after losing an acknowledgement across restart, one inbox item exists and the retry receives its original acknowledgement.
- [x] 7.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Deduplicate across restart and reject delivery to another tenant.

## 8. Integrated acceptance

- [x] 8.1 Run an offline integration fixture and assert that when an owner disappears after a tool receipt commits and its claim expires, a replacement continues from the committed revision and reuses the receipt.
