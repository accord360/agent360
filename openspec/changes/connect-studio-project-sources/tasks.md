# Tasks

## 1. Publish the SDK extension point

- [ ] 1.1 Define public versioned provider, grant, repository, ref, object, tree and error types plus host registration and capability discovery. Verify duplicate keys, incompatible versions, optional review extensions and read-only enforcement.
- [ ] 1.2 Ship a provider-author guide, public conformance harness and independent custom Git adapter example. Compile against public SDK exports only. Verify listing, pinned reads, scoped pagination, cancellation, secret redaction, missing refs and revocation without provider-specific Studio or CLI changes.

## 2. Resolve local and hosted repositories

- [ ] 2.1 Implement trusted local checkout discovery. Test a Git repository without a remote, a non-Git folder, detached HEAD, a missing commit, root escapes and a hosted session without a local resolver. Verify no implicit Git initialization or file writes.
- [ ] 2.2 Implement the GitHub adapter using the public interface. Exercise authorized installation discovery, repository lookup, branch changes, bounded tree reads and the shared conformance suite.
- [ ] 2.3 Implement the Atlassian Bitbucket adapter using the same interface. Verify workspace and repository identity, ref resolution, authorization loss and the shared conformance suite.
- [ ] 2.4 Implement the Azure Repos adapter using the same interface. Verify organization, project and repository disambiguation, pinned reads and the shared conformance suite. Record fixture and opt-in live evidence by provider variant separately.

## 3. Connect Studio and CLI

- [ ] 3.1 Build the shared Connect project flow and CLI binding resolver. Expose only authorized installations, repositories and project roots. Verify direct hosted access without a clone, safe handling of missing local capability and unchanged harness-only sign-in.
- [ ] 3.2 Persist scoped binding metadata and enforce expiry, refresh, project switching and disconnect. Test stale responses, mismatched runtime identity, replacement repositories, cross-tenant access, provider outages and denied direct writes.
- [ ] 3.3 Demonstrate equivalent project discovery in the same Studio and CLI across a local checkout, each built-in provider fixture and the independent adapter. Use the GTM and Coding Agents monorepo, verify identical pinned sources and capability-aware actions, and assert zero commits, reviews, builds or deployments from connection alone.

## 4. Check project discovery against the SDK contract

- [ ] 4.1 Exercise GTM and Coding Agents through local, hosted and custom adapters with missing, stale, forged and verified indexes. Compare paths and classifications across clients, verify a changed entry point invalidates a review, and prove discovery runs no project code.
- [ ] 4.2 Add read-only GTM reporting fixtures to the provider suite and assert that discovery exposes only permitted declarations without runtime allocation or row access.
