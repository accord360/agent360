# Tasks

## 1. Navigation

- [x] 1.1 Flatten the shared agent destinations and compact selector. Test order, eligibility, current state, Versions and absence of groups and Source.
- [x] 1.2 Resolve legacy Source links to Settings and keep other routes intact. Test aliases, non-agent Source and history. Document navigation in docs/STUDIO.md.
- [x] 1.3 Isolate navigation styles from dashboard agent rows. Check selectors and confirm the existing dashboard rules are untouched.

## 2. Source review

- [x] 2.1 Add developer review within Settings and route contextual actions there. Test mapped Rust, related owners, prompt-only, restricted and unlinked access. Document both review paths. Keep the developer panel separate from normal settings and reuse the existing file editor mounts.
- [x] 2.2 Preserve Instructions and existing editor guards. Verify mapped prompt rendering, blocked or read-only restrictions and cancelled dirty navigation with fixtures.

## 3. Integration

- [x] 3.1 Run Studio Web tests, typecheck and production build. Verify desktop and narrow keyboard navigation, visible focus on both navigation controls, zoom and both themes in Chromium.
- [x] 3.2 Deploy only Studio Web locally and check live GTM Bot navigation, Versions, Playground and configured versus effective limits. Verify service and volume identities and repeat strict OpenSpec validation.
