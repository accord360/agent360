# Implementation tasks

## 1. Scoped discovery

- [x] 1.1 Define the host contract around `Registry::resolve(Key, Scope) -> Descriptor`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/sdk/src/host.rs`.
- [x] 1.2 Implement the behavior to expose versioned descriptors only for authorized keys. Verify with a regression test that when a principal lists a registry containing a hidden agent, only visible descriptors appear and hidden lookup matches an unknown key.
- [x] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reject duplicate keys and hide unauthorized registrations across local and remote hosts.

## 2. Schema consistency

- [x] 2.1 Define the author contract around `Project::validate(Manifest) -> Diagnostics`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/sdk/src/authoring.rs`.
- [x] 2.2 Implement the behavior to derive identical schemas for equivalent builder and macro declarations. Verify with a regression test that when two components declare the same canonical key, registration fails before the host serves any component.
- [x] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Detect conflicting registrations and preserve round-trip schema.

## 3. Revocable grants

- [ ] 3.1 Define the auth contract around `Authorizer::check(Subject, Action, Resource) -> Grant`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/identity.rs`.
- [ ] 3.2 Implement the behavior to bind grants to principal, action, resource and expiry and recheck each mutation and subscription emission. Verify with a regression test that when a viewer loses access during an open subscription, the stream closes before the next payload and subsequent commands are denied.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Enforce per-operation access on commands, subscriptions and resumption.

## 4. Operation negotiation

- [ ] 4.1 Define the model contract around `ModelAdapter::capabilities(ModelId) -> ModelCaps`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/providers/src/lib.rs`.
- [ ] 4.2 Implement the behavior to resolve model-specific input, tool, streaming and structured output support against versioned adapter evidence. Verify with a regression test that when a chat model lacks a required image option, the request fails as unsupported before transport.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Exercise each model and option pair and reject unsupported input before HTTP.

## 5. Bounded turn outcomes

- [ ] 5.1 Define the agent contract around `Agent::turn(TurnInput, Limits) -> TurnOutcome`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/model_loop.rs`.
- [ ] 5.2 Implement the behavior to enforce shared deadlines and call budgets across model and tool steps and return typed finish reasons and validated output. Verify with a regression test that when a tool consumes the remaining turn budget, the result reports budget exhaustion without another model request.
- [ ] 5.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Enforce remaining budget across model and tool boundaries and preserve finish reason.

## 6. Concurrent session submission

- [ ] 6.1 Define the session contract around `Session::submit(Message, RequestId) -> RunId`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/sdk/src/host.rs`.
- [ ] 6.2 Implement the behavior to serialize authorized sends by thread with explicit queue or reject behavior and scoped request keys. Verify with a regression test that when an accepted message is submitted again with the same key and content, both callers receive the same run identity and only one message is appended.
- [ ] 6.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Serialize competing sends and reject a stale grant or foreign session.

## 7. Authorized tool receipts

- [ ] 7.1 Define the tool contract around `ToolRegistry::invoke(AuthorizedCall) -> Receipt`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/model_loop.rs`.
- [ ] 7.2 Implement the behavior to check allowlists, batch identifiers, schemas and required argument-bound approvals before effects and validate outputs before reuse. Verify with a regression test that when approved arguments change before dispatch, the old approval cannot authorize the call and no batch effect starts.
- [ ] 7.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Invalid batch member prevents all effects and duplicate IDs reject.

## 8. Ordered processor decisions

- [ ] 8.1 Define the processing contract around `Processor::apply(Stage, Frame) -> Decision`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/model_loop.rs`.
- [ ] 8.2 Implement the behavior to apply input, context, model, tool and output processors in configured order with terminal denial and persistent redaction. Verify with a regression test that when a processor masks a field and the next denies the request, later processors cannot allow it and diagnostic output contains no masked value.
- [ ] 8.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Ordered deny cannot be reversed and redacted fields never reach exporters.

## 9. Native provider deltas

- [ ] 9.1 Define the stream contract around `StreamingModel::start(Request) -> DeltaStream`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/core/src/model.rs`.
- [ ] 9.2 Implement the behavior to deliver bounded text and structured deltas in order and validate complete tool batches before dispatch. Verify with a regression test that when a stream is cancelled midway through a tool argument, the consumer sees cancellation and the incomplete call never executes.
- [ ] 9.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Assemble split tool arguments before validation and stop on cancellation.

## 10. Integrated acceptance

- [ ] 10.1 Run an offline integration fixture and assert that when an authorized provider sends a complete validated tool call in three fragments, the agent assembles one call and emits one correlated completion.
