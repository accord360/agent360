# Implementation tasks

## 1. Pinned skill activation

- [ ] 1.1 Define the skills contract around `SkillCatalog::activate(SkillRef, Grant) -> ContextDelta`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/sdk/src/authoring.rs`.
- [ ] 1.2 Implement the behavior to bind instructions and resources to content hashes and intersect declared capabilities with grants. Verify with a regression test that when a skill resource changes after review, activation stops until the new revision is authorized.
- [ ] 1.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Pin resource hashes and reject undeclared capabilities.

## 2. Isolated artifact access

- [ ] 2.1 Define the workspace contract around `Workspace::open(ScopedPath, Mode) -> ArtifactHandle`. Compile a minimal accepted example and compare its result with the baseline scope in `apps/studio-web/src/api/source-sync.server.ts`.
- [ ] 2.2 Implement the behavior to restrict artifact handles to authorized namespaces, mount modes and resource lifetimes. Verify with a regression test that when a write resolves outside its mount through a symbolic link, the operation fails before modifying any file.
- [ ] 2.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Test namespace isolation, read-only mounts and path containment.

## 3. Bounded isolated jobs

- [ ] 3.1 Define the sandbox contract around `Sandbox::spawn(Job, ResourceLimits) -> JobHandle`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/tasks.rs`.
- [ ] 3.2 Implement the behavior to enforce CPU, memory, elapsed time, filesystem and outbound network restrictions for isolated jobs. Verify with a regression test that when one job exceeds its deadline while a sibling remains active, only the offending job and its descendants terminate.
- [ ] 3.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Deny undeclared egress and stop a runaway job without affecting siblings.

## 4. Isolated browser actions

- [ ] 4.1 Define the browser contract around `BrowserSession::perform(ApprovedAction) -> Observation`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/application/src/tasks.rs`.
- [ ] 4.2 Implement the behavior to partition cookies and sessions per run and check approval for external effects. Verify with a regression test that when a new run attempts to reuse a previous session and submit a form, no previous cookies are available and submission requires fresh authority.
- [ ] 4.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Isolate cookies by run and require permission for external effects.

## 5. Interruptible audio sessions

- [ ] 5.1 Define the voice contract around `VoiceSession::send(AudioFrame) -> AudioEvents`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/core/src/model.rs`.
- [ ] 5.2 Implement the behavior to require recording permission and bound capture, synthesis and playback queues by session. Verify with a regression test that when permission is revoked during playback and capture, capture stops and buffered session audio is discarded.
- [ ] 5.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Verify interruption, bounded buffers and microphone permission.

## 6. Review-bound code changes

- [ ] 6.1 Define the coding contract around `CodingSession::propose(WorkspaceRef) -> PatchSet`. Compile a minimal accepted example and compare its result with the baseline scope in `packages/sdk/src/authoring.rs`.
- [ ] 6.2 Implement the behavior to present a proposed patch against a pinned workspace revision and require explicit review before writing. Verify with a regression test that when the workspace changes after a reviewer approves the patch, application fails without partial writes and requires a refreshed review.
- [ ] 6.3 Document supported limits and exercise the following acceptance check with synthetic inputs. Require review before writing a generated patch.

## 7. Integrated acceptance

- [ ] 7.1 Run an offline integration fixture and assert that when a reviewer approves the exact patch and its workspace revision remains current, only the approved changes are written and an audit receipt records the result.
