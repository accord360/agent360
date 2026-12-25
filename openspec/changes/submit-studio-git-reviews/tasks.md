# Tasks

## 1. Submit a scoped patch

- [ ] 1.1 Implement the optional server-side review extension with scoped credentials and a contract suite for built-in and customer adapters. Verify read-only providers cannot submit changes. Exercise isolated self-hosted and managed bindings using the same project data.
- [ ] 1.2 Write confirmed changes to authorized review branches and open or update reviews. Verify expected-head conflicts, protected-branch denial, grant revocation and retries after a lost response.

## 2. Reconcile integration and retries

- [ ] 2.1 Reconcile authenticated provider events against authoritative review state. Test replay, reordered events, changed review heads and tenant mismatches.
- [ ] 2.2 Show proposed, merged and deployed revisions separately in Studio. Document review and ordinary Git pull in docs/STUDIO.md and test remote changes and developer-originated updates in both modes.
- [ ] 2.3 Compare local, self-hosted and managed project discovery with identical source inputs. Test a customer-operated deployment without hosted dependencies and tenant isolation for separate installations sharing a repository.

## 3. Verify project-aware diffs

- [ ] 3.1 Compare the shared response step, a GTM-only approval change and a supported registration edit on local, hosted and custom fixtures. Test partial grants, stale owners, index-only changes and absence of partial writes.
- [ ] 3.2 Compare table schema and sandbox limit reviews across providers, including migration impact, failed owner checks and zero runtime side effects.
