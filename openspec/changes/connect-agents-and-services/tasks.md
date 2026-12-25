# Implementation tasks

## 1. Eligible fallback routes

- [ ] 1.1 Define the gateway contract around `ModelRouter::select(RequestCaps, Budget) -> Route`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/providers/src/transport.rs`.
- [ ] 1.2 Implement the behavior to resolve aliases using required capabilities, policy and remaining budget before transport. Verify with a regression test that when a paid request times out after submission with unknown outcome, the route reports uncertainty and no automatic fallback incurs another charge.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Route only to eligible models and forbid fallback after an uncertain paid call.

## 2. Constrained classification

- [ ] 2.1 Define the classify contract around `Classifier::classify(Input) -> LabelSet`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [ ] 2.2 Implement the behavior to validate labels against the declared set and return explicit abstention when confidence is insufficient. Verify with a regression test that when the model emits an unknown label, no delegate is selected and the caller receives a typed invalid result.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reject labels outside the schema and represent abstention explicitly.

## 3. Bounded handoffs

- [ ] 3.1 Define the delegation contract around `Supervisor::delegate(ScopedTask) -> ChildHandle`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/dispatch.rs`.
- [ ] 3.2 Implement the behavior to intersect child authority and remaining budget with the parent and propagate cancellation through the delegation chain. Verify with a regression test that when the requested child would create a delegation cycle, the supervisor rejects the handoff before allocating work.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Reject cycles and child attempts to widen authority or budget.

## 4. Scoped credential leases

- [ ] 4.1 Define the connection contract around `Connections::lease(Principal, Service, Scopes) -> CredentialRef`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/adapters/src/bootstrap`.
- [ ] 4.2 Implement the behavior to resolve renewable service grants through opaque handles and check revocation at use. Verify with a regression test that when an OAuth grant is revoked after a lease is issued, the adapter refuses the request and no credential enters model context or logs.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Deny revoked grants without putting tokens in model context.

## 5. Independent protocol negotiation

- [ ] 5.1 Define the protocol contract around `ProtocolPeer::discover(Scope) -> RemoteCatalog`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/config.rs`.
- [ ] 5.2 Implement the behavior to discover and authorize MCP tools, ACP sessions and A2A tasks under separately tested protocol versions. Verify with a regression test that when an MCP peer advertises an unnegotiated A2A action, the action stays unavailable even when tool discovery succeeds.
- [ ] 5.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Negotiate MCP, ACP and A2A separately and reject untrusted capabilities.

## 6. Origin-bound channel adapters

- [ ] 6.1 Define the channel contract around `Channel::deliver(Origin, Message, IdempotencyKey) -> Receipt`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/adapters/src/outgoing/slack_web.rs`.
- [ ] 6.2 Implement the behavior to validate ingress authenticity and bind reply receipts to connection, thread and delivery key across retries. Verify with a regression test that when a signed inbound event is retried after a receipt commits, the original receipt is reused without sending another reply.
- [ ] 6.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Verify signed ingress and dedupe a retried reply on the original thread.

## 7. Integrated acceptance

- [ ] 7.1 Run an offline integration fixture and assert that when a verified user requests an authorized delegated action in a thread, the approved result returns once to that thread with a correlated receipt.
