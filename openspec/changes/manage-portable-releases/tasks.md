# Implementation tasks

## 1. Evidence-based migration reports

- [ ] 1.1 Define the migration contract around `Compatibility::check(SourceVersion, TargetVersion) -> Report`. Compile a minimal accepted example and compare its result with the baseline scope in `docs/API-EXPORTS.md`.
- [ ] 1.2 Implement the behavior to classify source and target operations as verified, replaced, unsupported or unknown with version-specific evidence. Verify with a regression test that when a legacy operation has no compiled migration example or verified mapping, the report preserves uncertainty and makes no compatibility claim.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Classify replaced surfaces and compile a migration example before promising compatibility.

## 2. Immutable deployment promotion

- [ ] 2.1 Define the release contract around `ReleaseManager::promote(ArtifactId, Environment) -> Deployment`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/catalog.rs`.
- [ ] 2.2 Implement the behavior to promote immutable artifact identities between environments and route new admissions independently of active work. Verify with a regression test that when a deployment is rolled back during a running workflow, new runs use the restored route and existing runs retain their original definition.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Roll back routing while pinned executions continue on their original release.

## 3. Portable environment recovery

- [ ] 3.1 Define the cloud contract around `ControlPlane::provision(Tenant, Region) -> Environment`. Compile a minimal accepted example and compare its result with the baseline scope in `docs/PRODUCT.md`.
- [ ] 3.2 Implement the behavior to provision isolated environments with scoped backup and restore while preserving independent local execution. Verify with a regression test that when the managed control plane is unavailable during a local run, the local run continues using valid local resources without a remote dependency.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Restore an isolated backup and prove managed outages do not stop local work.

## 4. Federated installation policy

- [ ] 4.1 Define the enterprise contract around `Fleet::apply(PolicyRevision, Installation) -> AuditReceipt`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/identity.rs`.
- [ ] 4.2 Implement the behavior to bind federated subjects to tenant roles and authenticated policy revisions with scoped audit receipts and expiring offline authority. Verify with a regression test that when a disconnected installation reconnects after a grant is revoked, stale authority cannot overwrite the revocation and denied access is audited.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Verify tenant boundaries and revocation across disconnected installation recovery.

## 5. Integrated acceptance

- [ ] 5.1 Run an offline integration fixture and assert that when an operator restores an authorized backup into an isolated target, the restored application can read its pinned definitions and no other tenant can access them.
