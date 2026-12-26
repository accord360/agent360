# Connect Studio to local and hosted Git projects

## Why

A developer should be able to open a checkout on their machine or a hosted repository in the same Studio, then select the Agent360 project they intend to manage. Choosing a running harness today does not establish which source repository or revision owns it.

## What Changes

- Add a single Connect project flow with Local folder and Hosted Git choices. Keep source selection independent of the Studio deployment location and the runtime connection.
- Publish a versioned SDK repository-provider interface, host registry and reusable tests. A customer can connect their own Git service through a trusted adapter without changing Studio or the CLI.
- Support a local Git checkout without a remote and direct hosted discovery through GitHub, Atlassian Bitbucket and Azure Repos adapters using the same public contract as customer integrations.
- Resolve an authorized repository, ref, exact commit and project subdirectory into a verified binding. Reuse the same project selection rules in Studio and the CLI.
- Expose read, local-apply and remote-review capabilities separately. Revalidate identity on refresh, reconnect, switch and revocation. Never run repository code, update files or initiate a deployment while connecting.
- Identify the selected project declaration and the provenance of any displayed component inventory. Support browsing before a trusted build exists.
- Expose table, runtime workspace and sandbox declarations through the same safe source discovery flow.

## Capabilities

### New Capabilities

- `studio-project-sources` — Discover, authorize and reconnect a project source across local and hosted Git installations.

### Modified Capabilities

None. Existing harness-only connections remain available.

## Impact

Studio connection UI and gateway, trusted local resolver, hosted provider adapters, scoped connection metadata, CLI selection, documentation and provider contract tests. No repository mutation or release activation is part of this change.

**Depends on** — [Workspace selection and storage](../2026-12-25-scope-workspace-project-storage/proposal.md). The preceding local edit milestone can use a preconfigured checkout. [Remote Git reviews](../2026-12-26-submit-studio-git-reviews/proposal.md) consumes an authorized binding and owns remote writes.
